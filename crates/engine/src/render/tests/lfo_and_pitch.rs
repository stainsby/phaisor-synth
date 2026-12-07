//! The LFO, the pitch envelopes and portamento, as the rendered note hears them.

use super::{level, render_fresh, voice};
use crate::graph::{FeedbackState, OPERATORS};
use crate::lfo::pitch_envelope::PitchEnvelope;
use crate::lfo::{
    AmpModSensitivity, Lfo, LfoClock, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity,
};
use crate::op::{CLICK_BOUND, Tuning};
use crate::render::{PitchGlide, Quality, Renderer, Voice};
use crate::test_support::{
    count_to_f64, largest_step, moment, peak_of, pitch, root_mean_square, sample_rate, shape_of,
    shapes, zero_phase,
};
use crate::wave::Phase;

/// A pitch envelope with a large, fast pitch change, so that its effect cannot be missed.
fn bending_pitch_envelope() -> PitchEnvelope {
    PitchEnvelope::new([99, 60, 60, 60], [99, 50, 50, 0]).expect("settings within 0 to 99")
}

/// The first 4,096 samples of a note at 44.1 kHz, at the default setting.
fn render_from_the_start(voice: &Voice<'_>) -> Vec<f64> {
    let mut out = vec![0.0_f64; 4096];
    render_fresh(Quality::default(), voice, 44_100.0, 0.0, &mut out);
    out
}

/// A patch with no LFO modulation renders exactly as it would without the LFO.
///
/// `ST.TONE.07` criterion 1, the regression case for every existing patch. Two halves, because
/// either alone would let the guarantee be broken:
///
/// 1. The LFO's clock cannot reach the output. The same voice is rendered at four widely different
///    positions of the LFO's clock, which every sounding voice shares, and the samples must agree
///    bit for bit. A patch with no LFO modulation that changed with that clock would drift with how
///    long the instrument had been running.
/// 2. An LFO with a rate, waveform and delay set but no depth or sensitivity is the same as no
///    LFO: it must render exactly what `Lfo::STILL` renders.
///
/// Bit for bit, not within a tolerance: identity is what is promised.
#[test]
fn a_sound_with_no_lfo_renders_exactly_as_it_did() {
    let carrier = shape_of(0.5, 0.2, 0.3, 0.7);
    let modulator = shape_of(0.4, 0.6, 0.2, 0.5);

    let render_it = |lfo: Lfo, clock: f64| -> Vec<f64> {
        let mut voice = voice(&carrier, &modulator, 1.0);
        voice.lfo = lfo;
        let mut renderer = Renderer::new(Quality::DEFAULT, 512);
        let mut remembered = FeedbackState::new();
        let mut out = vec![0.0; 512];
        renderer.render(
            &voice,
            sample_rate(48_000.0),
            moment(0.0),
            LfoClock {
                delay: clock,
                phase: clock,
            },
            &mut remembered,
            &mut out,
        );
        out
    };

    let at_rest = render_it(Lfo::STILL, 0.0);
    for clock in [0.013, 1.7, 60.0, 3_600.0] {
        assert_eq!(
            at_rest,
            render_it(Lfo::STILL, clock),
            "a sound with the LFO at rest moved when the instrument had been running {clock}s"
        );
    }

    // Rate, waveform and delay set, with no pitch or amplitude modulation depth and no pitch
    // modulation sensitivity.
    let reaching_nothing = Lfo {
        rate: LfoRate::new(40).expect("a setting within range"),
        delay: LfoDelay::new(30).expect("a setting within range"),
        pitch_depth: LfoDepth::NONE,
        amp_depth: LfoDepth::NONE,
        pitch_sensitivity: PitchSensitivity::NONE,
        waveform: LfoWaveform::Triangle,
        key_sync: true,
    };
    assert_eq!(
        at_rest,
        render_it(reaching_nothing, 0.0),
        "an LFO set up but reaching nothing rendered something different from no LFO at all"
    );

    // The test must be able to fail: an LFO with pitch modulation must change the output.
    let reaching_something = Lfo {
        pitch_depth: LfoDepth::LARGEST,
        pitch_sensitivity: PitchSensitivity::STRONGEST,
        delay: LfoDelay::NONE,
        ..reaching_nothing
    };
    assert_ne!(
        at_rest,
        render_it(reaching_something, 0.0),
        "an LFO at full depth changed nothing, so this test could not detect a fault"
    );
}

/// Amplitude modulation from an LFO waveform with discontinuities does not click.
///
/// One carrier at the highest amplitude modulation sensitivity, with the greatest amplitude
/// modulation depth and the fastest LFO rate, so the discontinuities are as deep and as frequent
/// as any patch can make them, at 44.1 kHz, the lowest sample rate the instrument runs at. The
/// carrier's frequency is so low that it stays near its peak for the whole render, so what changes
/// between samples is its level alone: the largest step may exceed the same carrier's with no LFO
/// by no more than the click bound times its peak. Each waveform with a discontinuity is checked,
/// and the triangle, which has none.
///
/// Without the ramp across each discontinuity, a square LFO steps the level from full to silence
/// between two samples, heard as crackle at the LFO rate.
#[test]
fn a_jumping_lfo_waveform_does_not_click_in_amplitude() {
    let shape = shape_of(0.5, 0.5, 0.5, 0.5);
    // The phase at which the waveform's magnitude is greatest.
    let peak_at = (0..1000)
        .map(|n| f64::from(n) / 1000.0)
        .max_by(|a, b| {
            let at = |x: f64| shape.evaluate(Phase::new(x).expect("in the cycle")).abs();
            at(*a).total_cmp(&at(*b))
        })
        .and_then(Phase::new)
        .expect("a place in the cycle");
    let render_it = |lfo: Lfo| -> Vec<f64> {
        // 0.02 Hz, starting at the waveform's peak.
        let mut voice = Voice::single(&shape, pitch(0.02), peak_at, level(1.0));
        voice.operators[0].amp_mod_sensitivity = AmpModSensitivity::STRONGEST;
        voice.lfo = lfo;
        let block = 4096;
        let mut renderer = Renderer::new(Quality::default(), block);
        let mut remembered = FeedbackState::new();
        let mut all = Vec::new();
        for index in 0..11_u32 {
            let from = moment(f64::from(index) * count_to_f64(block) / 44_100.0);
            let mut out = vec![0.0; block];
            renderer.render(
                &voice,
                sample_rate(44_100.0),
                from,
                LfoClock::alone(from),
                &mut remembered,
                &mut out,
            );
            all.extend_from_slice(&out);
        }
        all.split_off(4096)
    };
    let at_rest = render_it(Lfo::STILL);
    let lowest = at_rest
        .iter()
        .fold(f64::INFINITY, |least, s| least.min(s.abs()));
    assert!(
        lowest > 0.9 * peak_of(&at_rest),
        "the carrier moved from {lowest} to {} at rest, so a step in its strength would not be \
         seen at its full size",
        peak_of(&at_rest)
    );
    let allowed = largest_step(&at_rest) + CLICK_BOUND * peak_of(&at_rest);
    for waveform in [
        LfoWaveform::Square,
        LfoWaveform::SawtoothUp,
        LfoWaveform::SawtoothDown,
        LfoWaveform::Random,
        LfoWaveform::Triangle,
    ] {
        let moving = render_it(Lfo {
            rate: LfoRate::FASTEST,
            amp_depth: LfoDepth::LARGEST,
            waveform,
            ..Lfo::STILL
        });
        let jump = largest_step(&moving);
        println!(
            "{}: largest step {jump:.5}, allowed {allowed:.5}",
            waveform.name()
        );
        assert!(
            jump <= allowed,
            "the {} LFO stepped {jump:.5} between two samples where {allowed:.5} is allowed",
            waveform.name()
        );
        assert!(
            peak_of(&moving) < 0.9 * peak_of(&at_rest)
                || root_mean_square(&moving) < 0.9 * root_mean_square(&at_rest),
            "the {} LFO took nothing away, so this test could not see a click",
            waveform.name()
        );
    }
}

/// A portamento glide's phase offset stops changing once the glide arrives, and does not jump at
/// the arrival.
///
/// The phase offset is an integral of the frequency ratio. Once the glide reaches the note's own
/// pitch, the integral must stop growing and never change again.
///
/// The integral of two raised to a linear function is computed in closed form, as a difference of
/// two powers divided by the line's slope. After the arrival the line has zero slope, so numerator
/// and denominator both vanish, and a careless closed form returns a value about a thousand times
/// too large; the output then holds for the rest of the block and steps at the next, heard as a pop
/// at the end of the glide.
///
/// The check is that the offset is constant after the arrival, to within floating-point
/// precision.
#[test]
fn a_travel_owes_nothing_more_once_it_has_arrived() {
    let rate = 48_000.0_f64;
    // A glide with 384 samples left to run when the block begins, so that it arrives partway
    // through the block, which is the case at risk.
    let each_sample = (8.0 / 12.0) / 9_600.0;
    let glide = PitchGlide {
        remaining: each_sample * 384.0,
        per_second: each_sample * rate,
        phase_offset: 0.0,
        offset_from: 0.0,
        offset_to: 0.0,
        ramp_duration: 512.0 / rate,
        glissando: false,
    };
    let arrives = glide.remaining / glide.per_second;
    let settled = glide.phase_offset_at(arrives);
    let mut worst = 0.0f64;
    for step in 1..=200 {
        let after = arrives + f64::from(step) * 0.0001;
        worst = worst.max((glide.phase_offset_at(after) - settled).abs());
    }
    println!(
        "the glide arrives {arrives:.6} s into the block owing {settled:.9} s, and over the two \
         hundredths of a second after that the figure moves by at most {worst:.12}"
    );
    assert!(
        worst < 1e-12,
        "what a glide owes must not move once it has arrived, and it moved by {worst} against a \
         settled figure of {settled}"
    );
    // Nor does it jump at the arrival itself, approached from either side.
    let just_before = glide.phase_offset_at(arrives - 1.0 / rate);
    let just_after = glide.phase_offset_at(arrives + 1.0 / rate);
    assert!(
        (just_after - just_before).abs() < 1e-9,
        "what a glide owes jumped across the moment it arrived: {just_before} before and \
         {just_after} after"
    );
}

/// An operator's own pitch envelope modulates that operator and no other. With one carrier, a
/// moving envelope given to a second, silent operator leaves the carrier bit for bit unchanged;
/// given to the carrier itself, it modulates the carrier, as the same envelope shared does.
#[test]
fn an_operators_own_pitch_envelope_moves_that_operator_alone() {
    let shapes = shapes();
    let base = Voice::single(&shapes[0], pitch(220.0), zero_phase(), level(1.0));
    let still = render_from_the_start(&base);

    let mut others_move = base;
    let mut own = [PitchEnvelope::FLAT; OPERATORS];
    own[1] = bending_pitch_envelope();
    others_move.own_pitch_envelopes = Some(own);
    let unmoved = render_from_the_start(&others_move);
    for (index, sample) in still.iter().enumerate() {
        assert_eq!(
            sample.to_bits(),
            unmoved[index].to_bits(),
            "sample {index}: another operator's own envelope moved the heard one"
        );
    }

    let mut this_moves = base;
    let mut own = [PitchEnvelope::FLAT; OPERATORS];
    own[0] = bending_pitch_envelope();
    this_moves.own_pitch_envelopes = Some(own);
    let moved = render_from_the_start(&this_moves);
    let mut shared = base;
    shared.pitch_envelope = bending_pitch_envelope();
    let as_shared = render_from_the_start(&shared);
    let differs = still.iter().zip(&moved).any(|(a, b)| (a - b).abs() > 1e-6);
    assert!(differs, "the heard operator's own envelope did not move it");
    // One operator with its own envelope renders as it does with that envelope shared.
    let worst = moved
        .iter()
        .zip(&as_shared)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        worst < 1e-9,
        "an operator's own envelope sounded {worst} away from the same envelope shared"
    );
}

/// A fixed-frequency operator is modulated by its own pitch envelope but not by a shared one. The
/// shared envelope follows the DX7's rule; an operator's own envelope is what gives a
/// fixed-frequency drum operator its own pitch drop.
#[test]
fn an_own_pitch_envelope_moves_a_fixed_operator_and_a_shared_one_does_not() {
    let shapes = shapes();
    let mut base = Voice::single(&shapes[0], pitch(220.0), zero_phase(), level(1.0));
    base.operators[0].tuning = Tuning::fixed(pitch(300.0));
    let still = render_from_the_start(&base);

    let mut shared = base;
    shared.pitch_envelope = bending_pitch_envelope();
    let under_shared = render_from_the_start(&shared);
    for (index, sample) in still.iter().enumerate() {
        assert_eq!(
            sample.to_bits(),
            under_shared[index].to_bits(),
            "sample {index}: a shared envelope moved a fixed operator"
        );
    }

    let mut own = base;
    let mut envelopes = [PitchEnvelope::FLAT; OPERATORS];
    envelopes[0] = bending_pitch_envelope();
    own.own_pitch_envelopes = Some(envelopes);
    let under_own = render_from_the_start(&own);
    assert!(
        still
            .iter()
            .zip(&under_own)
            .any(|(a, b)| (a - b).abs() > 1e-6),
        "an own envelope did not move a fixed operator"
    );
}
