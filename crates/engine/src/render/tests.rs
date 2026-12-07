//! Tests of the renderer, against `docs/specifications/CMP.ENGINE.RENDER.md`.
//!
//! Every input is fixed and nothing is random, so a failure reproduces exactly. The tolerances and
//! the helpers the tests share are here; the tests are in one submodule per subject. The
//! specification's three tests that measure which frequencies are present in the output,
//! `folding_stays_below_the_bar_inside_the_clean_range`, `a_cleaner_setting_is_never_worse` and
//! `the_reducer_removes_what_the_rate_cannot_carry`, need spectral analysis and are in
//! `crates/tooling/tests/renderer_cleanliness.rs`.

use super::{Level, Quality, Renderer, Voice};
use crate::graph::FeedbackState;
use crate::lfo::LfoClock;
use crate::op::{FrequencyRatio, Rate};
use crate::test_support::{amount, moment, pitch, sample_rate, zero_phase};
use crate::wave::Waveform;

mod blocks;
mod carriers;
mod envelopes;
mod glissando;
mod lfo_and_pitch;
mod settings;

// The tolerances, in one table. Each records the measurement it was set from and the date. The
// specification states each guarantee and names its test; the number belongs to the test. A bound
// may be tightened at any time; loosening one weakens a test, and is recorded here with the
// measurement that required it.

/// The largest step between consecutive samples at a change of oversampling setting, as a
/// multiple of the largest step within the blocks either side of the change.
///
/// A ratio rather than an absolute size, because the absolute size depends on the pitch and the
/// modulation index, and a bound that moves with the material is not a bound. Measured on
/// 2026-08-09: worst case 0.392 over five settings and three modulation indices, so the step at a
/// change is smaller than the largest ordinary step, not merely comparable to it. The bound is left
/// at 3 rather than tightened to just above the measurement, because a ratio below 1 already shows
/// what matters, and a tighter bound would fail on material with a different step profile without
/// anything being wrong.
const CLICK_RATIO_BOUND: f64 = 3.0;

/// How far the decimation filter may change the amplitude of a frequency well inside the
/// passband.
///
/// Measured on 2026-08-09: worst case 8.710e-6 for a sine at a twentieth of the output sample rate,
/// over the four settings that filter. It is largest at the shortest filter, used at 2×
/// oversampling, and falls only slightly by 16×: 8.710e-6, 8.146e-6, 7.773e-6, 7.597e-6. At 1× the
/// values pass through untouched and the error is exactly zero.
///
/// That is about 101 dB below the signal: the filter does not dull the passband.
const PASSBAND_BOUND: f64 = 1e-4;

/// The largest sample magnitude the renderer may produce: full scale.
///
/// Not a tolerance so much as the definition of not clipping. Measured on 2026-08-09: largest
/// sample 0.278 over five settings, three modulation indices and three waveforms, at Level 1, the
/// DX7's full output.
///
/// The margin is far larger than that measurement suggests, deliberately: the renderer's gain is
/// set from the waveform layer's guarantee that a peak never exceeds its crest bound
/// (`CREST_BOUND`, asserted by `the_output_stays_within_headroom`) times the RMS level, not from
/// what these waveforms happen to reach. A waveform at the present bound of 6 would peak near 0.86
/// at Level 1. Sizing the headroom from three measured waveforms would size it from a sample
/// rather than from the guarantee.
const CLIPPING_CEILING: f64 = 1.0;

/// How far from exact zero the first sample of a note may be at a setting that filters.
///
/// The decimation filter is centred, so output sample zero draws on oversampled values a fraction
/// of a millisecond into the note, where the envelope has already risen a little.
///
/// Raised from 1e-6 to 1e-4 on 2026-08-14, when the envelope became the DX7's. The DX7 jumps a
/// rising envelope to about 50 dB below full before it rises, so a note begins from about 0.003 of
/// full strength rather than from exact silence, about a fifth of the click bound. Measured at that
/// change: worst case 1.09e-5 across the five settings, against 7.14e-8 with the linear attack
/// measured on 2026-08-13. This is a loosening, recorded as one. The guarantee it protects, that a
/// note does not begin with an audible step, is carried by `strength_moves_smoothly` against the
/// click bound, `op::CLICK_BOUND`, which is about 150 times looser than this.
const OPENING_SILENCE_BOUND: f64 = 1e-4;

/// The largest difference, in seconds, between the phase offset a glissando adds over one sample
/// and a numerical integral of the semitones it holds.
///
/// Measured on 2026-12-05: 2.991e-10 s, at 6.9 ms per octave in the filter's look-back before the
/// glide. That is the numerical integral's own resolution, not the renderer's: it places a step to
/// within 1/8,192 of a sample, and a semitone step an octave above the note is 0.119 of the note's
/// frequency, so 0.119 × 2.08e-5 s / 8,192 = 3.0e-10 s. The bound is a little above that
/// resolution; 1e-9 s is 1e-5 of a cycle at 10 kHz. The fault this catches, each step found from
/// the pitch already rounded to the semitone, measured 4.667e-4 s.
const GLISSANDO_PHASE_BOUND: f64 = 1e-9;

/// The largest step between neighbouring samples of a glissando, as a multiple of the same glide's
/// as portamento.
///
/// Measured on 2026-12-05: 1.0278, at 34 ms per octave gliding down. A glissando holds the top
/// semitone for longer than portamento passes through it, so its waveform is sampled near its
/// steepest point more often (reasoned, not measured). The fault this catches, each step found
/// from the pitch already rounded to the semitone, measured 9.669, at 11 ms per octave.
///
/// Tightened from 1.25 on 2026-12-05 to just above the measurement. The renders are deterministic,
/// so the margin is for a later change to the renderer that moves where its samples fall on the
/// waveform, not for noise. A phase jump at every step measured 1.1488 at 3e-6 s, which passed the
/// old bound, 1.0969 at 2e-6 s and 1.0414 at 1e-6 s; this bound fails the first two. Smaller jumps
/// are `GLISSANDO_PHASE_BOUND`'s to catch.
const GLISSANDO_CLICK_RATIO_BOUND: f64 = 1.05;

/// The largest difference, in seconds, between the phase offset a glissando adds from a block's
/// start, where it crosses more semitones than one integration takes pieces, and the semitones it
/// holds by the definition, the last piece holding the semitone at its middle.
///
/// Measured on 2026-12-05: 3.331e-16 s, over 76 semitones crossed in a 512-sample block at 16 kHz.
/// The reference is exact but for rounding in a sum of some 64 terms, so the bound is set far
/// above rounding and far below any fault: a step placed 1e-13 s late adds about 1e-12 s at the
/// highest semitone crossed (reasoned, not measured). Leaving the span past the last whole piece
/// unintegrated measured 8.022e-3 s, and allowing 32 pieces in place of 64, 1.584e-2 s.
const GLISSANDO_PAST_MOST_PIECES_BOUND: f64 = 1e-12;

/// A Level from 0 to the top of the dial.
fn level(fraction: f64) -> Level {
    Level::new(fraction).expect("levels in these tests are within range")
}

/// An envelope rate setting from 0 to 99.
fn envelope_rate(setting: u8) -> Rate {
    Rate::new(setting).expect("a setting at or below 99 is real")
}

/// One carrier at 220 Hz and Level 1, modulated by another operator at 330 Hz with modulation
/// index `index`.
fn voice<'a>(carrier: &'a Waveform, modulator: &'a Waveform, index: f64) -> Voice<'a> {
    Voice::carrier_and_modulator(
        carrier,
        pitch(220.0),
        zero_phase(),
        level(1.0),
        modulator,
        // 330 Hz against a 220 Hz note is a ratio of 1.5.
        FrequencyRatio::new(1.5).expect("a positive ratio"),
        amount(index),
    )
}

/// Renders `out.len()` samples of `voice` at `rate` hertz from `from` seconds into a new note: a
/// renderer built for that block, the LFO's clock started with the note, and an empty feedback
/// state.
fn render_fresh(quality: Quality, voice: &Voice<'_>, rate: f64, from: f64, out: &mut [f64]) {
    let from = moment(from);
    Renderer::new(quality, out.len()).render(
        voice,
        sample_rate(rate),
        from,
        LfoClock::alone(from),
        &mut FeedbackState::new(),
        out,
    );
}
