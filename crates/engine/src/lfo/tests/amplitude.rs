//! Amplitude modulation: its phase against the pitch, its sensitivity, and the ramps that keep the
//! waveform's discontinuities from clicking.

use super::lfo;
use crate::lfo::{AmpModSensitivity, LfoClock, LfoRate, LfoWaveform, PreparedLfo};
use crate::test_support::moment;

/// The attenuation from amplitude modulation runs in antiphase with pitch modulation, as on the
/// DX7: it is smaller where the pitch is highest than where the pitch is lowest.
///
/// The DX7 measures the LFO value from the top of its range for amplitude modulation and from the
/// middle for pitch modulation, so a patch with both is attenuated least at the top of its pitch
/// modulation.
#[test]
fn amplitude_modulation_moves_against_the_pitch() {
    let prepared = PreparedLfo::of(&lfo(30, 0, 99, 99, 7, LfoWaveform::Triangle));
    let sensitivity = AmpModSensitivity::STRONGEST;
    let frequency = LfoRate::new(30).expect("a real rate").cycles_per_second();
    let mut at_highest_pitch = 0.0;
    let mut at_lowest_pitch = 0.0;
    let mut highest = f64::NEG_INFINITY;
    let mut lowest = f64::INFINITY;
    for n in 0..2000 {
        let at = f64::from(n) / 2000.0 / frequency;
        let state = prepared.state_at(moment(at), LfoClock::AT_THE_BEGINNING);
        let octaves = prepared.octaves(state);
        if octaves > highest {
            highest = octaves;
            at_highest_pitch = prepared.amp_attenuation(state, sensitivity);
        }
        if octaves < lowest {
            lowest = octaves;
            at_lowest_pitch = prepared.amp_attenuation(state, sensitivity);
        }
    }
    assert!(
        at_highest_pitch < at_lowest_pitch,
        "the sound is quietened by {at_highest_pitch} where the pitch is highest and \
         {at_lowest_pitch} where it is lowest, and the two should run against each other"
    );
}

/// An operator with amplitude modulation sensitivity 0 gets no attenuation from the LFO.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "untouched means an attenuation of exactly zero"
)]
fn an_operator_that_does_not_ask_is_untouched() {
    let prepared = PreparedLfo::of(&lfo(40, 0, 0, 99, 0, LfoWaveform::Triangle));
    for at in [0.0, 0.02, 0.5, 3.0] {
        let state = prepared.state_at(moment(at), LfoClock::AT_THE_BEGINNING);
        assert_eq!(
            prepared.amp_attenuation(state, AmpModSensitivity::NONE),
            0.0,
            "an operator at sensitivity nought was quietened at {at}"
        );
    }
}

/// A higher amplitude modulation sensitivity attenuates at least as much as a lower one, at every
/// moment sampled.
#[test]
fn a_higher_amp_mod_sensitivity_takes_more_away() {
    let prepared = PreparedLfo::of(&lfo(40, 0, 0, 99, 0, LfoWaveform::Sine));
    for n in 0..200 {
        let state = prepared.state_at(moment(f64::from(n) * 0.005), LfoClock::AT_THE_BEGINNING);
        let mut last = -1.0;
        for setting in 0..=3u8 {
            let here =
                prepared.amp_attenuation(state, AmpModSensitivity::new(setting).expect("real"));
            assert!(
                here >= last,
                "setting {setting} takes away {here} where the one below takes {last}"
            );
            last = here;
        }
    }
}

/// The waveform amplitude modulation follows, `LfoWaveform::crossed`, crosses each discontinuity
/// with a linear ramp that meets the waveform at both ends. Stepping finely through three cycles,
/// no two neighbouring values differ by more than the ramp's slope allows; outside the ramps it
/// equals the waveform; and with a ramp length of zero it is the waveform, bit for bit.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "outside its ramps the crossed waveform is promised to be the waveform exactly"
)]
fn each_jump_is_crossed_and_joins_the_shape_on_both_sides() {
    let edge = 0.05;
    let step = 1e-4;
    for shape in LfoWaveform::ALL {
        let mut last = shape.crossed(0.0, edge);
        for n in 1..30_000 {
            let cycles = f64::from(n) * step;
            let here = shape.crossed(cycles, edge);
            assert!(
                (here - last).abs() <= step * (1.0 / edge + 2.0) + 1e-12,
                "the {} shape jumped by {} at {cycles} cycles",
                shape.name(),
                here - last
            );
            let along = cycles - cycles.floor();
            let in_a_crossing = along < edge || (0.5..0.5 + edge).contains(&along);
            if !in_a_crossing {
                assert_eq!(
                    here,
                    shape.at(cycles),
                    "the {} shape moved away from its crossings",
                    shape.name()
                );
            }
            assert_eq!(
                shape.crossed(cycles, 0.0).to_bits(),
                shape.at(cycles).to_bits()
            );
            last = here;
        }
    }
    // The check can fail: the unramped square steps by more than 0.5.
    assert!((LfoWaveform::Square.at(0.5 - step) - LfoWaveform::Square.at(0.5)).abs() > 0.5);
}
