//! The carrier sum, divided by the carriers' total Level over one carrier at full Level.

use super::{envelope_rate, level};
use crate::graph::{Algorithm, FeedbackState, Operator};
use crate::lfo::LfoClock;
use crate::op::{
    Curve, Envelope, FrequencyRatio, Key, LevelScaling, Rate, RateScaling, ScalingDepth, Tuning,
};
use crate::render::{Level, Quality, Renderer, Voice};
use crate::test_support::{
    count_to_f64, moment, peak_of, pitch, root_mean_square, sample_rate, shapes, unit, zero_phase,
};
use crate::wave::Waveform;

/// Unmodulated carriers from operator 1 upwards, each at a ratio to a 220 Hz note and a Level, all
/// with one envelope. The operators not listed are silent and are not carriers.
fn carriers<'a>(shape: &'a Waveform, each: &[(f64, f64)], envelope: Envelope) -> Voice<'a> {
    let mut voice = Voice::single(shape, pitch(220.0), zero_phase(), level(0.0));
    let mut algorithm = Algorithm::empty();
    for (index, (multiple, written)) in each.iter().enumerate() {
        voice.operators[index].tuning = Tuning::from_ratio(
            FrequencyRatio::new(*multiple).expect("ratios in these tests are positive"),
        );
        voice.operators[index].level = level(*written);
        let which = u8::try_from(index + 1)
            .ok()
            .and_then(Operator::new)
            .expect("operators one to six exist");
        algorithm = algorithm.set_carrier(which, true);
    }
    for operator in &mut voice.operators {
        operator.envelope = envelope;
    }
    voice.algorithm = algorithm;
    voice
}

/// Half a second of a voice at 48 kHz, in blocks of 1,024 samples as the player renders it, at
/// the Raw setting, so the output is the operators' sum, unfiltered.
fn half_a_second_raw(voice: &Voice<'_>) -> Vec<f64> {
    const BLOCK: usize = 1024;
    let mut renderer = Renderer::new(Quality::Raw, BLOCK);
    let mut remembered = FeedbackState::new();
    let mut out = vec![0.0_f64; 24 * BLOCK];
    for (index, block) in out.chunks_mut(BLOCK).enumerate() {
        let from = moment(count_to_f64(index * BLOCK) / 48_000.0);
        renderer.render(
            voice,
            sample_rate(48_000.0),
            from,
            LfoClock::alone(from),
            &mut remembered,
            block,
        );
    }
    out
}

/// Prints a render's peak and RMS level in dBFS, for comparing renders before and after a
/// change.
fn print_levels(what: &str, samples: &[f64]) {
    println!(
        "{what}: peak {:.2} dBFS, RMS {:.2} dBFS",
        20.0 * peak_of(samples).log10(),
        20.0 * root_mean_square(samples).log10()
    );
}

/// A render from its second block on, once a held envelope has reached its level.
///
/// Where operators at different Levels are compared, the attack is left out: the attack's path
/// depends on the operator's Level and ends sooner the lower the Level, so two operators at
/// different Levels arrive at different moments whatever they are divided by. A held envelope
/// arrives within the first block.
fn arrived(samples: &[f64]) -> &[f64] {
    &samples[1024..]
}

/// What `graph::Divisor::of` gives for carriers at these Levels, computed the same way here: their
/// total, lowest operator first, over one carrier at full Level, the top of the Level dial, and
/// never less than one.
fn divided_by(levels: &[f64]) -> f64 {
    (levels.iter().fold(0.0, |total, level| total + level) / Level::LOUDEST.get()).max(1.0)
}

/// A quiet second carrier barely changes a full first one. The carrier sum is divided by the total
/// of the carriers' Levels over one carrier at full Level, the top of the Level dial, never by
/// less than one: a carrier at full Level joined by one at a tenth of it is divided by 1.1, so the
/// full one drops by 0.83 dB and the quiet one adds its tenth. Divided by the number of carriers,
/// the quiet carrier would halve the full one.
#[test]
fn a_quiet_second_carrier_barely_changes_a_full_first_one() {
    let shapes = shapes();
    let held = Envelope::HELD;
    let full = Level::LOUDEST.get();
    let tenth = full * 0.1;
    let alone = half_a_second_raw(&carriers(&shapes[0], &[(1.0, full)], held));
    let quiet = half_a_second_raw(&carriers(&shapes[0], &[(2.0, tenth)], held));
    let both = half_a_second_raw(&carriers(&shapes[0], &[(1.0, full), (2.0, tenth)], held));
    print_levels("one carrier at full Level", &alone);
    print_levels("a full carrier and one at a tenth", &both);
    let change = 20.0 * (root_mean_square(&both) / root_mean_square(&alone)).log10();
    println!("adding the quiet carrier changed the loudness by {change:.2} dB");
    let total = divided_by(&[full, tenth]);
    // Divided by their total, the full carrier is turned down by 1.1, and the quiet one can cancel
    // no more of it than its own size: the sum is no quieter than the full carrier less the quiet
    // one, over 1.1. Divided by the number of carriers it would be half that.
    let least = (root_mean_square(&alone) - root_mean_square(&quiet)) / total;
    assert!(
        root_mean_square(&both) >= least,
        "a carrier at a tenth of full Level turned a full one down by {change:.2} dB, past the \
         {:.2} dB dividing by their total allows",
        20.0 * (least / root_mean_square(&alone)).log10()
    );
    // The output is exactly the two summed and divided by their total.
    for (index, sample) in both.iter().enumerate() {
        assert_eq!(
            sample.to_bits(),
            ((alone[index] + quiet[index]) / total).to_bits(),
            "sample {index}: not the two carriers summed and divided by their total Level"
        );
    }
}

/// Two carriers at full Level are divided by two, bit for bit: when every Level is at the top of
/// the dial, the total of the Levels equals the number of carriers.
#[test]
#[expect(
    clippy::manual_midpoint,
    reason = "the renderer divides the carrier sum by its divisor, here two, and the assertion \
              writes that division as the renderer computes it"
)]
fn two_full_carriers_are_divided_as_before() {
    let shapes = shapes();
    let held = Envelope::HELD;
    let full = Level::LOUDEST.get();
    let first = half_a_second_raw(&carriers(&shapes[0], &[(1.0, full)], held));
    let second = half_a_second_raw(&carriers(&shapes[0], &[(2.0, full)], held));
    let both = half_a_second_raw(&carriers(&shapes[0], &[(1.0, full), (2.0, full)], held));
    print_levels("two carriers at full Level", &both);
    for (index, sample) in both.iter().enumerate() {
        assert_eq!(
            sample.to_bits(),
            ((first[index] + second[index]) / 2.0).to_bits(),
            "sample {index}: two full carriers were not their sum divided by two"
        );
    }
}

/// Two carriers at the DX7's full output are divided by their total over the dial's top, 2 / 1.834,
/// about 1.09, not by two: the pair is 0.75 dB below the plain sum, where division by the number of
/// carriers would put it 6 dB below.
#[test]
fn two_carriers_at_the_dx7s_full_output_are_divided_by_their_total_over_the_dials_top() {
    let shapes = shapes();
    let held = Envelope::HELD;
    let first = half_a_second_raw(&carriers(&shapes[0], &[(1.0, 1.0)], held));
    let second = half_a_second_raw(&carriers(&shapes[0], &[(2.0, 1.0)], held));
    let both = half_a_second_raw(&carriers(&shapes[0], &[(1.0, 1.0), (2.0, 1.0)], held));
    print_levels("two carriers at the DX7's full output", &both);
    let total = divided_by(&[1.0, 1.0]);
    println!("divided by {total:.4}");
    for (index, sample) in both.iter().enumerate() {
        assert_eq!(
            sample.to_bits(),
            ((first[index] + second[index]) / total).to_bits(),
            "sample {index}: two carriers at the DX7's full output were not their sum over {total}"
        );
    }
}

/// One carrier's Level sets its amplitude anywhere on the dial, the top included: half the top
/// Level gives exactly half the amplitude, a quarter a quarter, and the top is above the DX7's full
/// output by exactly the 5.3 dB the dial reads between them. A single carrier never totals more
/// than one at full Level, so it is divided by one.
#[test]
fn one_carriers_level_still_sets_its_loudness() {
    let shapes = shapes();
    let held = Envelope::HELD;
    let top = Level::LOUDEST.get();
    let full = half_a_second_raw(&carriers(&shapes[0], &[(1.0, top)], held));
    assert!(
        peak_of(&full) > 0.01,
        "the full carrier sounded, so this asserts something"
    );
    print_levels("one carrier at the top of the dial", &full);
    // Powers of two, so scaling by them is exact and the comparison is to the bit.
    for share in [0.5, 0.25, 0.125] {
        let quieter = half_a_second_raw(&carriers(&shapes[0], &[(1.0, top * share)], held));
        print_levels(&format!("one carrier at {share} of the top"), &quieter);
        for (index, sample) in arrived(&quieter).iter().enumerate() {
            assert_eq!(
                sample.to_bits(),
                (arrived(&full)[index] * share).to_bits(),
                "sample {index} after the attack: a carrier at {share} of the top was not that \
                 share of it"
            );
        }
    }
    let dx7_full = half_a_second_raw(&carriers(&shapes[0], &[(1.0, 1.0)], held));
    print_levels("one carrier at the DX7's full output", &dx7_full);
    let worst = arrived(&full)
        .iter()
        .zip(arrived(&dx7_full))
        .map(|(a, b)| (a - b * top).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        worst <= 1e-12 * peak_of(&full),
        "the top of the dial was {worst} away from the DX7's full output times {top}: part of the \
         dial is not heard"
    );
}

/// No set of Level settings makes a patch peak above one carrier at full Level, the top of the
/// Level dial, however many carriers there are: six in unison at the top, or two at the top and
/// one at the DX7's full output, render as one carrier at the top, to rounding. The gain keyboard
/// level scaling adds is outside this bound and is not divided
/// (`keyboard_scalings_raise_is_not_divided`); these carriers have none.
#[test]
fn nothing_is_louder_than_one_carrier_at_full_level() {
    let shapes = shapes();
    let held = Envelope::HELD;
    let top = Level::LOUDEST.get();
    let full = half_a_second_raw(&carriers(&shapes[0], &[(1.0, top)], held));
    let six = half_a_second_raw(&carriers(&shapes[0], &[(1.0, top); 6], held));
    let mixed = half_a_second_raw(&carriers(
        &shapes[0],
        &[(1.0, top), (1.0, top), (1.0, 1.0)],
        held,
    ));
    print_levels("one carrier at the top of the dial", &full);
    print_levels("six carriers in unison at the top", &six);
    print_levels(
        "two at the top and one at the DX7's full output, in unison",
        &mixed,
    );
    let ceiling = peak_of(&full);
    for (name, rendering) in [
        ("six at the top", &six),
        ("two at the top and one at 1", &mixed),
    ] {
        assert!(
            peak_of(rendering) <= ceiling * (1.0 + 1e-12),
            "{name} peaked at {}, above one carrier at full Level's {ceiling}",
            peak_of(rendering)
        );
        let worst = arrived(rendering)
            .iter()
            .zip(arrived(&full))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        // Rounding only: dividing a sum by the total it was multiplied up by.
        assert!(
            worst <= 1e-12 * ceiling,
            "{name} was {worst} away from one carrier at full Level"
        );
    }
}

/// The gain keyboard level scaling adds is not divided.
///
/// The divisor is computed from the Level settings, so a carrier that keyboard level scaling raises
/// above its Level at the key played is louder by the whole gain. So the bound above holds only
/// without that gain: two carriers in unison whose Levels total less than one at the dial's top are
/// not divided, and raised by keyboard level scaling they peak above one carrier at full Level,
/// which the second assertion pins. Taking the gain into the divisor would undo keyboard level
/// scaling on every patch whose carriers already total one full carrier, so it is left out, and the
/// first assertion pins that.
///
/// The carriers are in unison because at ratios of 1 and 2 the raised pair peaks below one carrier
/// at full Level, and the second assertion would not show what it is meant to.
#[test]
fn keyboard_scalings_raise_is_not_divided() {
    let shapes = shapes();
    let held = Envelope::HELD;
    let plain = carriers(&shapes[0], &[(1.0, 0.5), (1.0, 0.5)], held);
    let mut raised = plain;
    let scaling = LevelScaling {
        break_point: Key::new(21).expect("within the keys there are"),
        left: ScalingDepth::new(0).expect("at or below 99"),
        right: ScalingDepth::new(99).expect("at or below 99"),
        left_curve: Curve::NegativeLinear,
        right_curve: Curve::PositiveLinear,
        headroom: 8,
    };
    for operator in &mut raised.operators[..2] {
        operator.level_scaling = scaling;
    }
    let gain = scaling.gain_at(Key::nearest_to(pitch(220.0)));
    assert!(
        gain > 1.5,
        "the scaling must raise the carriers well above their Levels for this to say anything; it \
         gives {gain}"
    );
    let quiet = half_a_second_raw(&plain);
    let loud = half_a_second_raw(&raised);
    let worst = arrived(&loud)
        .iter()
        .zip(arrived(&quiet))
        .map(|(raised, plain)| (raised - plain * gain).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        worst <= 1e-9 * peak_of(&loud),
        "the raised carriers are not the plain ones times the raise of {gain}: {worst} apart, so \
         something divided the raise"
    );
    let full = half_a_second_raw(&carriers(&shapes[0], &[(1.0, Level::LOUDEST.get())], held));
    print_levels("one carrier at the top of the dial", arrived(&full));
    print_levels("the raised pair in unison", arrived(&loud));
    assert!(
        peak_of(arrived(&loud)) > peak_of(arrived(&full)),
        "the raised pair peaks at {} and one carrier at full Level at {}: the raise does not take \
         the pair past the bound, so this test does not show what the specifications say it can do",
        peak_of(arrived(&loud)),
        peak_of(arrived(&full))
    );
}

/// The envelope keeps its shape when the carriers' Levels total more than one full carrier. The
/// divisor is computed from the Level settings, not from the level at each moment, which already
/// includes the envelope: dividing by that would raise the quiet parts of a note wherever the total
/// passed one, flattening its attack and decay. Two carriers in unison at three quarters of full,
/// divided by their total of one and a half, equal one such carrier scaled by a constant 4/3, at
/// every moment of a note that rises and falls.
#[test]
fn the_envelope_keeps_its_shape_when_the_carriers_total_more_than_one() {
    let shapes = shapes();
    let rises_and_falls = Envelope {
        levels: [unit(1.0), unit(0.4), unit(0.4), unit(0.0)],
        rates: [
            envelope_rate(55),
            envelope_rate(60),
            Rate::FASTEST,
            envelope_rate(85),
        ],
        scaling: RateScaling::NONE,
    };
    let three_quarters = Level::LOUDEST.get() * 0.75;
    // Both at one Level, so both attacks follow the same path and only the divisor differs.
    let one = half_a_second_raw(&carriers(
        &shapes[0],
        &[(1.0, three_quarters)],
        rises_and_falls,
    ));
    let two = half_a_second_raw(&carriers(
        &shapes[0],
        &[(1.0, three_quarters), (1.0, three_quarters)],
        rises_and_falls,
    ));

    // The note rises and falls, so the comparison below concerns an envelope.
    let frames: Vec<f64> = one.chunks(1024).map(root_mean_square).collect();
    let loudest = frames.iter().copied().fold(0.0_f64, f64::max);
    let in_db = |frame: f64| 20.0 * (frame / loudest).log10();
    println!(
        "one carrier, frame by frame against its loudest: first {:.1} dB, last {:.1} dB",
        in_db(frames[0]),
        in_db(frames[frames.len() - 1])
    );
    assert!(in_db(frames[0]) < -6.0, "the note did not rise: {frames:?}");
    assert!(
        in_db(frames[frames.len() - 1]) < -6.0,
        "the note did not fall: {frames:?}"
    );

    // Each sum of two is divided by one and a half, which gives the one carrier over three
    // quarters.
    let worst = two
        .iter()
        .zip(&one)
        .map(|(a, b)| (a - b / 0.75).abs())
        .fold(0.0_f64, f64::max);
    println!("two carriers in unison against one made four thirds louder: worst {worst:e}");
    assert!(
        worst <= 1e-12 * peak_of(&two),
        "two carriers totalling one and a half were {worst} away from one carrier made a constant \
         four thirds louder, so the note's rise and fall changed shape"
    );
}

/// Scaling every carrier's Level by the same factor changes nothing while their Levels total one
/// full carrier or more: the divisor removes the change. So no Level change at import can bring a
/// patch whose carriers total more than one full carrier back to the DX7's loudness. The balance
/// between the carriers is kept either way.
#[test]
fn every_carrier_turned_down_alike_changes_nothing_while_they_total_one_or_more() {
    let shapes = shapes();
    let held = Envelope::HELD;
    let top = Level::LOUDEST.get();
    let as_written =
        half_a_second_raw(&carriers(&shapes[0], &[(1.0, top), (2.0, 0.8 * top)], held));
    let turned_down = half_a_second_raw(&carriers(
        &shapes[0],
        &[(1.0, 0.75 * top), (2.0, 0.6 * top)],
        held,
    ));
    let worst = arrived(&as_written)
        .iter()
        .zip(arrived(&turned_down))
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    println!("both carriers turned down by a quarter: worst difference {worst:e}");
    assert!(
        worst <= 1e-12 * peak_of(&as_written),
        "turning both carriers down by a quarter moved the sound by {worst}"
    );
}
