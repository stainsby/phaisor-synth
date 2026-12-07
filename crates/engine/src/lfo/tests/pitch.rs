//! LFO pitch modulation: its depth, how it reaches the signal as a phase offset, and that it never
//! bends a note further than its depth allows, however long the instrument has been running.

use super::{allowed_by_the_depth, first_note_after, lfo, pitch_ratio_at};
use crate::lfo::dx7::LEAD;
use crate::lfo::prepared::Ramp;
use crate::lfo::{
    AmpModSensitivity, ControlDepth, Lfo, LfoClock, LfoDelay, LfoDepth, LfoRate, LfoWaveform,
    PreparedLfo, Vibrato,
};
use crate::test_support::moment;

/// An LFO with no modulation reports `moves_nothing` and gives exactly zero pitch modulation, both
/// the pitch at a moment and the phase offset the renderer applies, on a fresh instrument and one
/// that has run, and zero attenuation at every amplitude modulation sensitivity.
///
/// `ST.TONE.07` criterion 1: a patch with no LFO modulation is sample-identical to the same patch
/// without the LFO. It is asserted as exact equality rather than a tolerance, because identity is
/// what is promised.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "an LFO at rest is promised to move nothing at all"
)]
fn an_lfo_at_rest_moves_nothing() {
    let prepared = PreparedLfo::of(&Lfo::STILL);
    assert!(prepared.moves_nothing());
    for at in [0.0, 0.001, 0.1, 1.0, 10.0, 600.0] {
        let state = prepared.state_at(moment(at), LfoClock::AT_THE_BEGINNING);
        assert_eq!(prepared.octaves(state), 0.0, "the pitch moved at {at}");
        for before in [LfoClock::AT_THE_BEGINNING, first_note_after(300.0)] {
            assert_eq!(
                prepared.phase_offset_per_hz(moment(at), before),
                0.0,
                "the phase offset moved at {at}"
            );
        }
        for setting in 0..=3u8 {
            let sensitivity = AmpModSensitivity::new(setting).expect("a real setting");
            assert_eq!(
                prepared.amp_attenuation(state, sensitivity),
                0.0,
                "the loudness moved at {at} at sensitivity {setting}"
            );
        }
    }
}

/// LFO pitch modulation needs both a pitch modulation depth and a pitch modulation sensitivity:
/// with either at zero there is none.
///
/// The DX7 multiplies one by the other. A patch setting only one of them is common, and a player
/// might reasonably expect it to modulate.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "none means a pitch modulation of exactly zero"
)]
fn the_pitch_needs_both_a_depth_and_a_sensitivity() {
    let depth_only = PreparedLfo::of(&lfo(40, 0, 99, 0, 0, LfoWaveform::Triangle));
    let sensitivity_only = PreparedLfo::of(&lfo(40, 0, 0, 0, 7, LfoWaveform::Triangle));
    for at in [0.0, 0.05, 0.31, 2.0] {
        assert_eq!(
            depth_only.octaves(depth_only.state_at(moment(at), LfoClock::AT_THE_BEGINNING)),
            0.0,
            "a depth with no sensitivity moved the pitch at {at}"
        );
        assert_eq!(
            sensitivity_only
                .octaves(sensitivity_only.state_at(moment(at), LfoClock::AT_THE_BEGINNING)),
            0.0,
            "a sensitivity with no depth moved the pitch at {at}"
        );
    }
}

/// At the largest pitch modulation depth and sensitivity, the pitch modulation reaches 0.9922
/// octaves either side, as the DX7's arithmetic gives.
///
/// The control is not a subtle vibrato control at the top of its range: the DX7's largest settings
/// reach nearly two octaves peak to peak.
#[test]
fn the_largest_pitch_movement_is_just_under_an_octave_either_way() {
    // This asserts the depth in octaves, from `PreparedLfo::octaves`. How it reaches the signal, as
    // a phase offset, is asserted by the tests on `phase_offset_per_hz` below.
    let prepared = PreparedLfo::of(&lfo(30, 0, 99, 0, 7, LfoWaveform::Triangle));
    let frequency = LfoRate::new(30).expect("a real rate").cycles_per_second();
    let mut highest: f64 = 0.0;
    let mut lowest: f64 = 0.0;
    for n in 0..2000 {
        let at = f64::from(n) / 2000.0 / frequency;
        let octaves = prepared.octaves(prepared.state_at(moment(at), LfoClock::AT_THE_BEGINNING));
        highest = highest.max(octaves);
        lowest = lowest.min(octaves);
    }
    assert!(
        (highest - 0.9922).abs() < 0.005,
        "the highest the pitch reaches is {highest} octaves"
    );
    assert!(
        (lowest + 0.9922).abs() < 0.005,
        "the lowest is {lowest} octaves"
    );
}

/// LFO pitch modulation reaches the signal as a phase offset, zero for an LFO with no modulation;
/// for a shallow sine, the offset's swing matches the small-depth identity to within 2%.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "an LFO at rest is promised to move nothing at all"
)]
fn the_pitch_movement_arrives_as_a_position_disturbance() {
    let still = PreparedLfo::of(&Lfo::STILL);
    for at in [0.0, 0.01, 0.5, 4.0] {
        assert_eq!(
            still.phase_offset_per_hz(moment(at), LfoClock::AT_THE_BEGINNING),
            0.0,
            "an oscillator at rest disturbed a position at {at}"
        );
    }

    // The identity: for a smooth waveform whose pitch swings `d` octaves either side, at LFO
    // frequency `f`, the phase offset per hertz swings `2·d·ln 2 / (2π·f)` peak to trough. It is
    // the first-order term of the exact response, so it is checked at a shallow depth, which is
    // also where the median of the collection of 1,312 DX7 patches described in
    // `docs/reference/dx7-parameter-coverage.md` sits. At the largest depth the engine's exact
    // `2^(d·s)` and this first-order term differ by about a fifth.
    let prepared = PreparedLfo::of(&lfo(30, 0, 99, 0, 1, LfoWaveform::Sine));
    let frequency = LfoRate::new(30).expect("a real rate").cycles_per_second();

    // The linear drift is removed before the swing is measured, over exactly one cycle. LFO pitch
    // modulation runs sharp on average, so the phase offset rises as well as oscillating, and the
    // peak to trough of the raw offset would count the rise as swing. The oscillating part is
    // periodic, so its two ends are equal, and subtracting the chord between them removes only
    // the rise.
    let span = 1.0 / frequency;
    let starts = prepared.phase_offset_per_hz(moment(0.0), LfoClock::AT_THE_BEGINNING);
    let ends = prepared.phase_offset_per_hz(moment(span), LfoClock::AT_THE_BEGINNING);
    let mut highest = f64::NEG_INFINITY;
    let mut lowest = f64::INFINITY;
    let mut deepest: f64 = 0.0;
    for n in 0..4000 {
        let along = f64::from(n) / 4000.0;
        let at = moment(along * span);
        let here = prepared.phase_offset_per_hz(at, LfoClock::AT_THE_BEGINNING)
            - (starts + along * (ends - starts));
        highest = highest.max(here);
        lowest = lowest.min(here);
        deepest = deepest.max(
            prepared
                .octaves(prepared.state_at(at, LfoClock::AT_THE_BEGINNING))
                .abs(),
        );
    }
    // Compared peak to trough rather than from zero. The phase offset is one-sided: it starts at
    // zero and rises, because a constant phase offset is inaudible and nothing removes it, so its
    // largest value is the whole swing, not half of it.
    let swing = highest - lowest;
    let expected = 2.0 * deepest * std::f64::consts::LN_2 / std::f64::consts::TAU / frequency;
    assert!(
        (swing - expected).abs() < expected * 0.02,
        "the disturbance swings {swing} turns per cycle a second where the identity says \
         {expected}"
    );
}

/// At the largest depth, the pitch modulation spans what the DX7 gives, top to bottom: a frequency
/// ratio of `2^d` at the top and `2^-d` at the bottom, a swing of twice the depth in octaves.
///
/// The phase offset is the integral of `2^(d·s) - 1`, so its rate of change is that quantity, and
/// its extremes over a cycle must be `2^d - 1` and `2^-d - 1`. Differentiating the engine's output
/// numerically and comparing it with two figures derived only from the depth is an independent
/// check: the closed forms and the series play no part in what it expects.
#[test]
fn the_deepest_lfo_swings_by_what_the_reference_asks_for() {
    let prepared = PreparedLfo::of(&lfo(30, 0, 99, 0, 7, LfoWaveform::Triangle));
    let frequency = LfoRate::new(30).expect("a real rate").cycles_per_second();

    // A step far shorter than a cycle, so the difference quotient is the rate of change. The phase
    // offset per hertz is in seconds, as time is, so its rate of change is the frequency ratio
    // minus one.
    let step = 1e-6;
    let mut fastest = f64::NEG_INFINITY;
    let mut slowest = f64::INFINITY;
    let mut depth: f64 = 0.0;
    for n in 0..2000 {
        let at = f64::from(n) / 2000.0 / frequency;
        let before = prepared.phase_offset_per_hz(moment(at), LfoClock::AT_THE_BEGINNING);
        let after = prepared.phase_offset_per_hz(moment(at + step), LfoClock::AT_THE_BEGINNING);
        fastest = fastest.max((after - before) / step);
        slowest = slowest.min((after - before) / step);
        depth = depth.max(
            prepared
                .octaves(prepared.state_at(moment(at), LfoClock::AT_THE_BEGINNING))
                .abs(),
        );
    }

    let top = depth.exp2() - 1.0;
    let bottom = (-depth).exp2() - 1.0;
    assert!(
        (fastest - top).abs() < 0.01 && (slowest - bottom).abs() < 0.01,
        "the pitch runs from {slowest} to {fastest} where a depth of {depth} octaves asks for \
         {bottom} to {top}"
    );

    // The whole swing in octaves is twice the depth: one depth above and one below.
    let swing = (1.0 + fastest).log2() - (1.0 + slowest).log2();
    assert!(
        (swing - 2.0 * depth).abs() < 0.02,
        "the pitch swings {swing} octaves where the depth asks for {}",
        2.0 * depth
    );
}

/// The patches the pitch-sweep tests play: `Pan Pipe 8`, and others with a delay and pitch
/// modulation chosen so that between them they reach every way the delay's climb can go wrong.
///
/// The greatest depth; a middling depth on the waveform most patches use; the square, which steps
/// rather than slides, with a long delay; the slowest rate, where the climb is a small part of one
/// cycle; sample-and-hold at a middling and a slow rate, whose area does not return to zero over a
/// cycle; the fastest rate, where the climb holds the most cycles; the shortest delay; and the mod
/// wheel part way up, which moves where the climb begins.
///
/// `Pan Pipe 8`'s settings are from `SynprezFM_09.syx`, a bank in the collection of 41 DX7 banks
/// (1,312 patches): Rate 33, Delay 42, pitch modulation depth 21, amplitude modulation depth 86,
/// sine, pitch modulation sensitivity 1, Key sync off. Its pitch envelope is flat, so only the LFO
/// modulates its pitch.
fn sweep_patches() -> [(&'static str, PreparedLfo); 10] {
    let wheel = ControlDepth {
        pitch: LfoDepth::new(45).expect("a depth at or below 99"),
        amp: LfoDepth::NONE,
    };
    [
        (
            "Pan Pipe 8",
            PreparedLfo::of(&lfo(33, 42, 21, 86, 1, LfoWaveform::Sine)),
        ),
        (
            "the deepest move under the LFO there is",
            PreparedLfo::of(&lfo(30, 70, 99, 0, 7, LfoWaveform::Triangle)),
        ),
        (
            "a middling one",
            PreparedLfo::of(&lfo(45, 55, 50, 0, 4, LfoWaveform::Triangle)),
        ),
        (
            "one that steps",
            PreparedLfo::of(&lfo(20, 90, 75, 0, 6, LfoWaveform::Square)),
        ),
        (
            "the slowest rate",
            PreparedLfo::of(&lfo(0, 90, 75, 0, 6, LfoWaveform::Square)),
        ),
        (
            "sample-and-hold",
            PreparedLfo::of(&lfo(20, 90, 99, 0, 7, LfoWaveform::Random)),
        ),
        (
            "a slow sample-and-hold",
            PreparedLfo::of(&lfo(3, 99, 99, 0, 7, LfoWaveform::Random)),
        ),
        (
            "the fastest rate",
            PreparedLfo::of(&lfo(99, 99, 99, 0, 7, LfoWaveform::Sine)),
        ),
        (
            "the shortest delay",
            PreparedLfo::of(&lfo(60, 1, 99, 0, 7, LfoWaveform::SawtoothUp)),
        ),
        (
            "the mod wheel part way up",
            PreparedLfo::with_controls(&lfo(25, 80, 90, 0, 7, LfoWaveform::SawtoothDown), wheel),
        ),
    ]
}

/// The largest deviation of the frequency ratio from 1 in a note's first `seconds`, and when into
/// the note it came, read every tenth of a millisecond, each reading the mean over ten microseconds
/// either side.
fn worst_pitch_run(vibrato: &Vibrato, seconds: f64) -> (f64, f64) {
    let mut worst: f64 = 0.0;
    let mut worst_at = 0.0;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a few seconds in tenths of a millisecond"
    )]
    let points = (seconds * 10_000.0) as u32;
    for n in 0..points {
        let at = f64::from(n) / 10_000.0;
        let running = pitch_ratio_at(vibrato, at, 1e-5);
        if running.abs() > worst {
            worst = running.abs();
            worst_at = at;
        }
    }
    (worst, worst_at)
}

/// Whether a reading of the pitch is within what the depth allows, by no more than rounding: 1e-6
/// of the frequency, under a five-hundredth of a cent.
///
/// The rounding is in the phase offsets the reading is taken from. On an instrument open an hour
/// the closed form's area runs to thousands of cycles at the slower rates, and the difference of
/// two such values carries an error near 1e-13 of a second, which the difference over twenty
/// microseconds turns into up to about 1e-8 of the frequency. Measured worst, at an hour: 1.5e-8.
fn within_the_depth(worst: f64, allowed: f64) -> bool {
    worst <= allowed + 1e-6
}

/// How long the instrument has been producing sound before the key goes down. Zero is the case of
/// every comparison render; the rest are ordinary playing.
const AGES: [f64; 5] = [0.0, 10.0, 60.0, 300.0, 3600.0];

/// With Key sync off, the first note of a phrase is bent no further than its LFO depth allows,
/// however long the instrument has been producing sound. Over the note's first four seconds, which
/// take in the longest delay's whole climb, and at instrument ages from zero to an hour, the pitch
/// deviates from the key by no more than the depth allows, to rounding.
///
/// The fault guarded against: while the delay ramps the depth up, a phase offset integrated from
/// the start of the LFO's clock rather than from the note's onset is scaled by a rising depth,
/// which is a pitch sweep growing with the instrument's age. On `Pan Pipe 8` after an hour it
/// reaches three and a half semitones, on a patch with 10 cents of LFO pitch modulation. It needs
/// Key sync off, and affects only the first note of a phrase, the only note whose delay is still
/// ramping. A second form of it, holding the depth at its value now over the whole note, ran the
/// square at Delay 90 to 888 cents against 541 at age zero, and further at slow rates and on
/// sample-and-hold the older the instrument was; the slow and sample-and-hold patches are in the
/// list for that reason.
///
/// The assertion is on the outcome, not the arithmetic, with the depth read from the engine rather
/// than computed here. `ST.TONE.07` asks for LFO modulation, not a pitch sweep. Every failure is
/// reported together, so that one patch cannot hide another.
///
/// The comparison against the reference renderer cannot detect this fault: every render made for it
/// starts with the instrument, so the instrument's age is always zero, the one value at which the
/// first form does not appear. A comparison of the collection of 1,312 DX7 patches described in
/// `docs/reference/dx7-parameter-coverage.md` with the reference renderer passes with or without
/// it.
#[test]
fn a_note_is_not_shifted_in_pitch_by_how_long_the_instrument_has_been_open() {
    let mut failures = Vec::new();
    for (name, prepared) in sweep_patches() {
        let allowed = allowed_by_the_depth(&prepared);
        for age in AGES {
            let (worst, worst_at) = worst_pitch_run(&prepared.vibrato(first_note_after(age)), 4.0);
            if !within_the_depth(worst, allowed) {
                failures.push(format!(
                    "on {name}, on an instrument open {age} seconds, the pitch ran {} cents from \
                     the key at {worst_at} seconds into the note, where the depth allows {} cents",
                    1200.0 * (1.0 + worst).log2(),
                    1200.0 * (1.0 + allowed).log2()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// While the delay ramps the LFO's depth up, the pitch deviates from the key by no more than the
/// depth allows, to rounding, over the note's first four seconds: for a first note with Key sync
/// on, for a note struck partway up the climb, and for a later note of a phrase struck while the
/// delay still waits, whose LFO has been running longer than its delay.
///
/// The fault guarded against: holding the depth at its value at the moment queried over the whole
/// note adds the depth's rate of change times the area gathered since the key, which grows with
/// every LFO cycle, so the later the climb, the larger the overshoot. Measured on 2026-12-01 with
/// that fault in place, the square at Delay 90 ran to 888 cents where its depth allows 541, at
/// 2.3 s into the note.
#[test]
fn while_a_long_delay_ramps_the_pitch_stays_within_the_lfo_depth() {
    let mut failures = Vec::new();
    for (name, prepared) in sweep_patches() {
        let allowed = allowed_by_the_depth(&prepared);
        let partway = prepared.ramp.waits + prepared.ramp.climbs * 0.4;
        let notes = [
            ("struck with Key sync on", LfoClock::AT_THE_BEGINNING),
            (
                "struck partway up the climb",
                LfoClock {
                    delay: partway,
                    phase: partway,
                },
            ),
            (
                "struck later in a phrase while the delay waits",
                LfoClock {
                    delay: prepared.ramp.waits * 0.5,
                    phase: 100.3,
                },
            ),
        ];
        for (how, before) in notes {
            let (worst, worst_at) = worst_pitch_run(&prepared.vibrato(before), 4.0);
            println!(
                "{name}, {how}: {:.1} cents at {worst_at} s, where the depth allows {:.1}",
                1200.0 * (1.0 + worst).log2(),
                1200.0 * (1.0 + allowed).log2()
            );
            if !within_the_depth(worst, allowed) {
                failures.push(format!(
                    "on {name}, {how}, the pitch ran {} cents from the key at {worst_at} seconds \
                     into the note, where the depth allows {} cents",
                    1200.0 * (1.0 + worst).log2(),
                    1200.0 * (1.0 + allowed).log2()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Where the depth does not change during a note, the pitch offset is the closed form, bit for
/// bit: with no delay, for a note struck after the delay has finished ramping, for one struck less
/// than `LEAD` before that (the delay reports its depth `LEAD` ahead, so its depth is already
/// full), with Key sync on, and with the mod wheel at or above the patch's own depth. The climb's
/// arithmetic must reach only notes whose delay is still ramping.
#[test]
fn a_note_with_no_ramp_in_it_is_what_it_was() {
    let closed = |prepared: &PreparedLfo, at: f64, before: LfoClock| {
        let elapsed = before.at(at);
        let k = prepared.pitch_depth_at(prepared.ramp.at(elapsed.delay + LEAD))
            * std::f64::consts::LN_2;
        let now = prepared.starts_at + prepared.frequency * (elapsed.phase + LEAD);
        let began = prepared.starts_at + prepared.frequency * (before.phase + LEAD);
        (prepared.waveform.exact_area(now, k) - prepared.waveform.exact_area(began, k))
            / prepared.frequency
    };
    let wheel = |depth: u8| ControlDepth {
        pitch: LfoDepth::new(depth).expect("a depth at or below 99"),
        amp: LfoDepth::NONE,
    };
    let full_at_90 = {
        let ramp = Ramp::of(LfoDelay::new(90).expect("a delay at or below 99"));
        ramp.waits + ramp.climbs
    };
    for shape in LfoWaveform::ALL {
        for (delay, sync, controls, before) in [
            (0, false, ControlDepth::NONE, first_note_after(30.0)),
            (0, true, ControlDepth::NONE, LfoClock::AT_THE_BEGINNING),
            (
                90,
                false,
                ControlDepth::NONE,
                LfoClock {
                    delay: 10.0,
                    phase: 40.0,
                },
            ),
            (
                90,
                false,
                ControlDepth::NONE,
                LfoClock {
                    delay: full_at_90 - LEAD / 2.0,
                    phase: 40.0,
                },
            ),
            (90, true, wheel(80), LfoClock::AT_THE_BEGINNING),
            (90, false, wheel(99), first_note_after(300.0)),
        ] {
            let prepared = PreparedLfo::with_controls(
                &Lfo {
                    key_sync: sync,
                    ..lfo(40, delay, 80, 0, 6, shape)
                },
                controls,
            );
            for n in 0..2_000 {
                let at = f64::from(n) / 500.0;
                assert_eq!(
                    prepared.phase_offset_per_hz(moment(at), before).to_bits(),
                    closed(&prepared, at, before).to_bits(),
                    "{shape:?} at Delay {delay}, Key sync {sync}, wheel {}, {at} s into the note",
                    controls.pitch.get()
                );
            }
        }
    }
}
