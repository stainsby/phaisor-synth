/*
 * Written for this project. Not part of Dexed, and not part of this project's own build.
 *
 * A small command that drives the reference instrument's engine — the Apache-licensed core
 * inside Dexed — so that this project can measure how far its own engine is from it, in
 * numbers rather than by belief.
 *
 * It has two modes.
 *
 *   render <bank.syx> <voice> <note> <velocity> <held> <total> <out.wav>
 *       Render one sound from a bank file to a 32-bit floating point sound file. This is the
 *       original mode, unchanged, and the one docs/reference/dx7-comparison.md was measured
 *       with. It takes no mode word, so every command already written still works.
 *
 *   render envelope <r1,r2,r3,r4> <l1,l2,l3,l4> <output level> <held> <total>
 *       Print the reference instrument's envelope directly, block by block, without going
 *       through sound at all. It exists because measuring the envelope through the sound it
 *       produces has a floor of about two milliseconds and the instrument's fastest rates are
 *       quicker than that.
 *
 * Why the envelope mode is the better measurement, stated so a later reader does not have to
 * work it out: the engine recomputes its envelope once every 64 samples, not once per sample,
 * so 64 samples is the finest the envelope itself can move. Reading it here reports exactly
 * that, in the engine's own integers, with nothing between the number and the file.
 *
 * The sound files are 32-bit floating point, which is deliberate and not a detail: a single
 * carrier at full output level runs past what a 16-bit file holds, and the first version of
 * this program clipped it into a square wave without saying so.
 */

#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <string>
#include <vector>

#include "aligned_buf.h"
#include "controllers.h"
#include "dx7note.h"
#include "env.h"
#include "exp2.h"
#include "fm_core.h"
#include "freqlut.h"
#include "lfo.h"
#include "pitchenv.h"
#include "porta.h"
#include "sin.h"
#include "synth.h"
#include "tuning.h"

namespace {

const double kSampleRate = 44100.0;

// A bulk dump of thirty-two sounds: six header bytes, thirty-two sounds of 128 packed bytes,
// a checksum and an end byte.
const size_t kBankBytes = 4104;
const size_t kPacked = 128;
const int kVoices = 32;

// One block of the engine's own arithmetic. The engine's N is 64.
const int kBlock = N;

void die(const std::string &why) {
    fprintf(stderr, "render: %s\n", why.c_str());
    exit(1);
}

std::vector<uint8_t> read_file(const std::string &path) {
    FILE *f = fopen(path.c_str(), "rb");
    if (!f) die("cannot open " + path);
    std::vector<uint8_t> bytes;
    uint8_t chunk[4096];
    size_t got;
    while ((got = fread(chunk, 1, sizeof(chunk), f)) > 0) {
        bytes.insert(bytes.end(), chunk, chunk + got);
    }
    fclose(f);
    return bytes;
}

// Read four whole numbers written with commas between them, as in "99,99,99,0".
void read_four(const char *text, int out[4], const char *what) {
    if (sscanf(text, "%d,%d,%d,%d", &out[0], &out[1], &out[2], &out[3]) != 4) {
        die(std::string("the ") + what + " must be four numbers with commas between them");
    }
}

/*
 * Turn one sound of a bank from its packed 128-byte form into the 155-byte form the engine
 * reads. The layout is the DX7's own and every offset below is checked against the engine's
 * Dx7Note::init, which is the only authority worth trusting here — the arrangement byte and
 * the feedback byte are one apart, and reading them one place out is silent rather than loud.
 */
void unpack(const uint8_t *packed, uint8_t out[156]) {
    memset(out, 0, 156);
    for (int op = 0; op < 6; op++) {
        const uint8_t *p = packed + op * 17;
        uint8_t *o = out + op * 21;
        for (int i = 0; i < 4; i++) {
            o[i] = p[i] & 0x7f;          // envelope rates 1 to 4
            o[4 + i] = p[4 + i] & 0x7f;  // envelope levels 1 to 4
        }
        o[8] = p[8] & 0x7f;              // break point
        o[9] = p[9] & 0x7f;              // left depth
        o[10] = p[10] & 0x7f;            // right depth
        o[11] = p[11] & 0x03;            // left curve
        o[12] = (p[11] >> 2) & 0x03;     // right curve
        o[13] = p[12] & 0x07;            // rate scaling
        o[14] = p[13] & 0x03;            // amplitude modulation sensitivity
        o[15] = (p[13] >> 2) & 0x07;     // key velocity sensitivity
        o[16] = p[14] & 0x7f;            // output level
        o[17] = p[15] & 0x01;            // pitch mode: 0 follows the note, 1 is fixed
        o[18] = (p[15] >> 1) & 0x1f;     // coarse multiple
        o[19] = p[16] & 0x7f;            // fine multiple
        o[20] = (p[12] >> 3) & 0x0f;     // detune
    }
    for (int i = 0; i < 4; i++) {
        out[126 + i] = packed[102 + i] & 0x7f;  // pitch envelope rates
        out[130 + i] = packed[106 + i] & 0x7f;  // pitch envelope levels
    }
    out[134] = packed[110] & 0x1f;        // the arrangement, counted from zero
    out[135] = packed[111] & 0x07;        // feedback -- one byte along from the arrangement
    out[136] = (packed[111] >> 3) & 0x01; // oscillator key sync
    out[137] = packed[112] & 0x7f;        // slow wobble: speed
    out[138] = packed[113] & 0x7f;        // slow wobble: delay
    out[139] = packed[114] & 0x7f;        // slow wobble: depth of pitch movement
    out[140] = packed[115] & 0x7f;        // slow wobble: depth of loudness movement
    out[141] = packed[116] & 0x01;        // slow wobble: sync
    out[142] = (packed[116] >> 1) & 0x07; // slow wobble: shape
    out[143] = (packed[116] >> 4) & 0x07; // how far the pitch follows the wobble
    out[144] = packed[117] & 0x7f;        // transpose
    for (int i = 0; i < 10; i++) {
        out[145 + i] = packed[118 + i];   // the name
    }
}

void start_engine() {
    Exp2::init();
    Tanh::init();
    Sin::init();
    Freqlut::init(kSampleRate);
    Lfo::init(kSampleRate);
    PitchEnv::init(kSampleRate);
    Env::init_sr(kSampleRate);
    Porta::init_sr(kSampleRate);
}

/*
 * A controller object the engine is happy with. It cannot be cleared with a bulk memory wipe:
 * that nulls the pointer to the core and the first note ends the program. Every field is set
 * one at a time, which is why this looks longer than it needs to.
 */
void prepare_controllers(Controllers &c, FmCore *core) {
    for (int i = 0; i < 132; i++) c.values_[i] = 0;
    c.values_[kControllerPitch] = 0x2000;      // the bend wheel at rest
    c.values_[kControllerPitchRangeUp] = 2;
    c.values_[kControllerPitchRangeDn] = 2;
    c.values_[kControllerPitchStep] = 0;
    strcpy(c.opSwitch, "111111");
    c.amp_mod = 0;
    c.pitch_mod = 0;
    c.eg_mod = 0;
    c.aftertouch_cc = 0;
    c.breath_cc = 0;
    c.foot_cc = 0;
    c.modwheel_cc = 0;
    c.portamento_enable_cc = false;
    c.portamento_cc = 0;
    c.portamento_gliss_cc = false;
    c.masterTune = 0;
    c.transpose12AsScale = true;
    c.mpeEnabled = false;
    c.mpePitchBendRange = 24;
    c.core = core;
    c.refresh();
}

void write_wav(const std::string &path, const std::vector<float> &samples) {
    FILE *f = fopen(path.c_str(), "wb");
    if (!f) die("cannot write " + path);

    const uint32_t data_bytes = (uint32_t)(samples.size() * 4);
    const uint32_t rate = (uint32_t)kSampleRate;

    auto u32 = [&](uint32_t v) { fwrite(&v, 4, 1, f); };
    auto u16 = [&](uint16_t v) { fwrite(&v, 2, 1, f); };

    fwrite("RIFF", 1, 4, f);
    u32(36 + data_bytes);
    fwrite("WAVE", 1, 4, f);
    fwrite("fmt ", 1, 4, f);
    u32(16);
    u16(3);            // 3 means floating point samples
    u16(1);            // one channel
    u32(rate);
    u32(rate * 4);     // bytes a second
    u16(4);            // bytes per frame
    u16(32);           // bits per sample
    fwrite("data", 1, 4, f);
    u32(data_bytes);
    fwrite(samples.data(), 4, samples.size(), f);
    fclose(f);
}

int run_wave(char **a) {
    const std::string bank_path = a[0];
    const int voice = atoi(a[1]);
    const int note = atoi(a[2]);
    const int velocity = atoi(a[3]);
    const double held = atof(a[4]);
    const double total = atof(a[5]);
    const std::string out_path = a[6];

    std::vector<uint8_t> bank = read_file(bank_path);
    if (bank.size() != kBankBytes) die("that is not a bank of thirty-two sounds");
    if (voice < 1 || voice > kVoices) die("there is no such sound in a bank");

    uint8_t patch[156];
    unpack(bank.data() + 6 + (voice - 1) * kPacked, patch);

    start_engine();

    FmCore core;
    Controllers controllers;
    prepare_controllers(controllers, &core);

    auto tuning = createStandardTuning();
    MTSClient mts;
    Dx7Note dx7note(tuning, &mts);
    // **Transpose is applied here and not by the engine.** The engine files this command is
    // built from take the note they are given. Dexed shifts the note before handing it over,
    // in its plugin layer, which is licensed differently and is not built here; with standard
    // tuning that shift is exactly `data[144] - 24`, from `tuningTranspositionShift` in
    // `PluginProcessor.cpp`. Without this line the reference would ignore transpose, which 43.5%
    // of the patches in the collection of 41 DX7 banks (1,312 patches) set, and every comparison
    // of such a patch would measure two engines both wrong in the same direction.
    dx7note.init(patch, note + patch[144] - 24, velocity, 1, &controllers);

    // **The braces and the keydown are both load-bearing.** `Lfo` has no constructor and `reset`
    // sets only the five settings a sound carries: it never touches the running phase, the delay's
    // own counter, or the state the random shape steps through. Written as `Lfo lfo;` those three
    // are whatever was on the stack, so the reference's LFO would start from an undefined position,
    // its delay would begin part-way through, and its random shape would run a different sequence
    // from one build to the next. The empty braces zero all three. `keydown` is what Dexed's own
    // layer calls at each note and what puts the phase where a sound asking for sync expects it;
    // without it the sync setting would be read and then acted on by nothing. It is the same kind
    // of fault as the uninitialised feedback buffer described in
    // `docs/reference/dx7-reference-renderer.md`.
    Lfo lfo{};
    uint8_t lfo_params[6] = {patch[137], patch[138], patch[139],
                             patch[140], patch[141], patch[142]};
    lfo.reset(lfo_params);
    lfo.keydown();

    const long total_samples = (long)(total * kSampleRate);
    const long release_at = (long)(held * kSampleRate);
    std::vector<float> out;
    out.reserve(total_samples);

    bool released = false;
    AlignedBuf<int32_t, N> buf;
    for (long at = 0; at < total_samples; at += kBlock) {
        if (!released && at >= release_at) {
            dx7note.keyup();
            released = true;
        }
        for (int i = 0; i < kBlock; i++) buf.get()[i] = 0;
        int32_t lfo_value = lfo.getsample();
        int32_t lfo_delay = lfo.getdelay();
        dx7note.compute(buf.get(), lfo_value, lfo_delay, &controllers);
        for (int i = 0; i < kBlock && at + i < total_samples; i++) {
            // The engine's output is a fixed-point number with 24 bits below the point.
            out.push_back((float)(buf.get()[i] / 16777216.0));
        }
    }

    write_wav(out_path, out);
    return 0;
}

/*
 * The envelope mode. Drives one envelope on its own, with no sound and no other operator, and
 * prints what it does block by block.
 *
 * The level printed is the engine's own: a number in which 2^24 is one doubling of amplitude,
 * so a straight line in this column is a straight line in decibels and a curve in amplitude.
 * That is the single fact this mode exists to settle.
 */
int run_envelope(char **a) {
    int rates[4], levels[4];
    read_four(a[0], rates, "rates");
    read_four(a[1], levels, "levels");
    const int outlevel_99 = atoi(a[2]);
    const double held = atof(a[3]);
    const double total = atof(a[4]);

    start_engine();

    // The engine scales the output level the same way in every voice: through its own table,
    // then up by five bits into the microstep units the envelope counts in. Repeating that
    // here rather than inventing a scaling keeps this measurement on the engine's own terms.
    // Keyboard scaling and velocity are deliberately left out: they add to this number in a
    // real note, and leaving them out is what makes this a measurement of the envelope alone.
    int outlevel = Env::scaleoutlevel(outlevel_99);
    outlevel = min(127, outlevel);
    outlevel = outlevel << 5;

    Env env;
    env.init(rates, levels, outlevel, 0);
    env.keydown(true);

    const long total_samples = (long)(total * kSampleRate);
    const long release_at = (long)(held * kSampleRate);

    printf("block\tseconds\tlevel\tdecibels\n");
    bool released = false;
    for (long at = 0; at < total_samples; at += kBlock) {
        if (!released && at >= release_at) {
            env.keydown(false);
            released = true;
        }
        int32_t level = env.getsample();
        // 2^24 in this number is one doubling of amplitude, and one doubling is 6.0206 dB.
        double decibels = (double)level / 16777216.0 * 6.020599913279624;
        printf("%ld\t%.6f\t%d\t%.4f\n", at / kBlock, (double)at / kSampleRate, level, decibels);
    }
    return 0;
}

void usage() {
    fprintf(stderr,
            "usage: render <bank.syx> <voice 1-32> <note> <velocity> <held s> <total s> <out.wav>\n"
            "       render envelope <r1,r2,r3,r4> <l1,l2,l3,l4> <output level 0-99> "
            "<held s> <total s>\n");
}

}  // namespace

int main(int argc, char **argv) {
    if (argc >= 2 && std::string(argv[1]) == "envelope") {
        if (argc != 7) {
            usage();
            return 1;
        }
        return run_envelope(argv + 2);
    }
    // The original form, kept exactly as it was so that commands already written still work.
    if (argc == 8) {
        return run_wave(argv + 1);
    }
    usage();
    return 1;
}
