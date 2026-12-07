//! Tests for `CAP.TOOLING.ANALYSIS.REPRODUCE`.

use phaisor_engine::render::Quality;

use super::{Asked, SampleFormat, compare, designed_harmonics, designs, play, shape_of};
use crate::convert::count_to_f64;

/// How far a harmonic may be from its designed level and still count as reproduced.
///
/// Measured on 2026-08-10, not chosen: with the modulator off, the worst harmonic across all six
/// designs is 1.9 dB from its designed level into a 16-bit integer device, and 0.0 dB into a
/// floating-point device. The bound is 3 dB, which allows for 16-bit quantisation without allowing
/// for a real fault.
const REPRODUCED_WITHIN: f64 = 3.0;

/// What the instrument is asked for when testing whether it reproduces a waveform: the carrier
/// alone, because that is what the interface draws, into a 16-bit device.
fn carrier_alone() -> Asked {
    Asked {
        modulated: false,
        format: SampleFormat::I16,
        quality: Quality::DEFAULT,
        ..Asked::default()
    }
}

/// The instrument's own signal path outputs the waveform that was designed, every harmonic within
/// [`REPRODUCED_WITHIN`] of its designed level.
///
/// This is the end-to-end check. The engine's own tests check its arithmetic and the aliasing
/// table checks aliasing, and both can pass while the instrument outputs something unrelated to
/// the waveform drawn on screen.
#[test]
fn the_sound_path_reproduces_the_designed_waveform() {
    for design in designs() {
        let result = compare(&design, carrier_alone());
        assert!(
            result.reproduces_within(REPRODUCED_WITHIN),
            "the design {:?} came out with a harmonic {:.1} dB from where it was designed, past \
             the bound of {REPRODUCED_WITHIN:.1} dB. What a person designs is not what they \
             hear.",
            design.name,
            result.worst_difference()
        );
    }
}

/// Almost no energy arrives at frequencies other than the harmonics.
///
/// A waveform repeating once per cycle puts energy at harmonics of the note's pitch and nowhere
/// else. Anything elsewhere was added by the instrument, mostly aliasing, and this bounds how much.
#[test]
fn almost_nothing_arrives_off_the_harmonics() {
    // Measured on 2026-08-11. Five of the six designs measure -76 dB, the 16-bit device's
    // own noise floor, which is not a fault. "almost the note alone" measures -47.9 dB, and that
    // is real aliasing rather than noise: its interior control is at the very end of its range, so
    // one of the cycle's two segments is a thousandth of the cycle wide, narrower than a sample at
    // this pitch, and a feature the sample rate cannot carry aliases. That is the engine's known
    // behaviour at an extreme setting, measured by the aliasing table, and not a fault in the
    // signal path this test is about. The bound is the measurement with a few decibels of margin.
    const BOUND: f64 = -44.0;
    for design in designs() {
        let result = compare(&design, carrier_alone());
        assert!(
            result.unrelated_decibels < BOUND,
            "the design {:?} produced {:.1} dB of energy at frequencies it cannot make, past the \
             bound of {BOUND:.1} dB",
            design.name,
            result.unrelated_decibels
        );
    }
}

/// The note's pitch lands exactly on a bin, and the adjusted sample rate is within 1 % of 48 kHz.
///
/// The method relies on the pitch landing exactly on a bin, so that every harmonic does too.
/// Otherwise every figure this module produces would be smeared by leakage of unknown size and
/// none of the bounds above would mean anything.
#[test]
fn the_pitch_lands_exactly_on_a_measured_frequency() {
    for design in designs() {
        let heard = play(&design, carrier_alone());
        let spacing = heard.rate / count_to_f64(super::WINDOW);
        let exact = heard.pitch / spacing;
        assert!(
            (exact - exact.round()).abs() < 1e-9,
            "the pitch {:.4} sits at measured frequency {exact:.6}, which is not a whole number, \
             so every harmonic is smeared",
            heard.pitch
        );
        assert!(
            (heard.rate - super::NEAR_RATE).abs() / super::NEAR_RATE < 0.01,
            "the rate {:.1} is more than a percent from {:.0}, which is no longer an ordinary \
             rate for a device to grant",
            heard.rate,
            super::NEAR_RATE
        );
    }
}

/// The loudest frequency off the harmonics is named, and it is off them: more than one bin from
/// every multiple of the note's pitch, below the Nyquist frequency, and no louder than the
/// strongest harmonic.
///
/// Modulated, so that there is aliasing to name. Without the frequency, a level off the harmonics
/// cannot be told from a fault in the waveform.
#[test]
fn the_loudest_frequency_off_the_harmonics_is_named() {
    let modulated = Asked {
        modulated: true,
        ..carrier_alone()
    };
    let mut named = 0;
    for design in designs() {
        let result = compare(&design, modulated);
        let Some(off) = result.loudest_unrelated else {
            assert!(
                result.unrelated_decibels.is_infinite() && result.unrelated_decibels < 0.0,
                "the design {:?} names no frequency off the harmonics, yet measures {:.1} dB there",
                design.name,
                result.unrelated_decibels
            );
            continue;
        };
        named += 1;
        let spacing = result.rate / count_to_f64(super::WINDOW);
        let from_harmonic = (off.frequency / result.pitch).fract();
        let bins_away = from_harmonic.min(1.0 - from_harmonic) * result.pitch / spacing;
        assert!(
            bins_away > 1.0 + 1e-9,
            "the design {:?} names {:.1} Hz, {bins_away:.2} bins from a harmonic of {:.2} Hz",
            design.name,
            off.frequency,
            result.pitch
        );
        assert!(off.frequency > 0.0 && off.frequency < result.rate / 2.0);
        assert!(
            off.decibels <= 0.0,
            "the design {:?} names a frequency {:.1} dB above its strongest harmonic",
            design.name,
            off.decibels
        );
    }
    assert!(
        named > 0,
        "no design, modulated, names a frequency off the harmonics, so this test checked nothing"
    );
}

/// Every design's waveform has more than half of its harmonic energy in its first eight harmonics.
///
/// A weak check on its own, which exists to catch the arithmetic being wired backwards: these are
/// smooth waveforms, not noise.
#[test]
fn a_designed_shape_puts_its_energy_in_its_lowest_harmonics() {
    for design in designs() {
        let harmonics = designed_harmonics(&shape_of(&design));
        let lowest: f64 = harmonics.iter().skip(1).take(8).sum();
        let all: f64 = harmonics.iter().skip(1).sum();
        assert!(
            lowest / all > 0.5,
            "the design {:?} has only {:.0}% of its energy in its first eight harmonics, which \
             is not a smooth shape",
            design.name,
            lowest / all * 100.0
        );
    }
}

/// Into a floating-point device the worst harmonic is no further from its designed level than
/// into a 16-bit device.
///
/// With the figures measured for [`REPRODUCED_WITHIN`] (0.0 dB and 1.9 dB), this is what makes the
/// comparison above a measurement of the instrument rather than of the device it passes through.
/// The test itself asserts only the ordering.
#[test]
fn the_device_conversion_is_what_limits_the_agreement() {
    let design = designs()[0];
    let into_numbers = compare(
        &design,
        Asked {
            format: SampleFormat::F32,
            ..carrier_alone()
        },
    );
    let into_integers = compare(&design, carrier_alone());
    assert!(
        into_numbers.worst_difference() <= into_integers.worst_difference(),
        "a device taking numbers disagreed more than one taking integers, which cannot be right: \
         {:.2} dB against {:.2} dB",
        into_numbers.worst_difference(),
        into_integers.worst_difference()
    );
}
