//! Envelope rates: the DX7's rate steps, and keyboard rate scaling with what the click bound costs
//! it.

use super::{envelope, rate};
use crate::op::envelope::{fall_units_per_block, units_at_setting};
use crate::op::{Envelope, Key, RateScaling, envelope_level, time_to_settle};
use crate::test_support::{moment, unit};

/// The time a note takes to settle, at a key, with rate scaling, when rates 1, 2 and 4 are at one
/// setting.
///
/// Levels 1 to 4 are full, nothing, nothing and nothing, and rate 3 is 99. Segment 3 goes from
/// zero to zero, which the DX7 holds for a time set by its rate; at 99 that time is zero, so the
/// time to settle is the attack and the decay alone.
fn settling_time(setting: u8, scaling: RateScaling, key: Key) -> f64 {
    let shape = Envelope {
        levels: [unit(1.0), unit(0.0), unit(0.0), unit(0.0)],
        rates: [rate(setting), rate(setting), rate(99), rate(setting)],
        scaling,
    }
    .played_at(key);
    time_to_settle(&shape)
}

/// The rate rule the engine uses, `units_at_setting`, reproduces all hundred measured rates
/// exactly.
///
/// A table of a hundred measured rates cannot express keyboard rate scaling, which falls between
/// its entries: the DX7 works in 64 rate steps and spreads the hundred settings across them. The
/// engine works in those steps, and this asserts that doing so gives back all hundred measured
/// figures exactly, not within a tolerance.
///
/// If this fails, the rule read from the DX7 reference's source and the table measured from the
/// running reference disagree, and neither should be trusted until it is known which changed.
#[test]
fn the_speed_steps_reproduce_the_measured_ladder() {
    for setting in 0..=99u8 {
        let from_the_rule = units_at_setting(rate(setting));
        let measured = fall_units_per_block(rate(setting));
        assert_eq!(
            from_the_rule, measured,
            "at setting {setting} the rule gives {from_the_rule} and the measurement says \
             {measured}"
        );
    }
}

/// An envelope with keyboard rate scaling at 0 is exactly the same envelope at every key.
///
/// Rate scaling 0 must mean no rate scaling, exactly rather than nearly, since a note is compared
/// with itself here.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "no rate scaling must change nothing, to the bit"
)]
fn no_speeding_up_leaves_an_envelope_exactly_as_it_was() {
    let shape = envelope([1.0, 0.7, 0.7, 0.0], [80, 50, 99, 60]);
    assert_eq!(shape.scaling, RateScaling::NONE);
    for number in [0u8, 21, 60, 108, 127] {
        let key = Key::new(number).expect("a key number within the hundred and twenty-eight");
        let played = shape.played_at(key);
        for at in [0.0, 0.001, 0.05, 0.2, 0.5, 1.0, 3.0] {
            assert_eq!(
                envelope_level(&shape, moment(at), Some(moment(0.4))),
                envelope_level(&played, moment(at), Some(moment(0.4))),
                "key {number} changed an envelope that says it does not change with the key"
            );
        }
    }
}

/// Keyboard rate scaling speeds an envelope up towards the top of the keyboard, by the DX7's rule.
///
/// At the strongest setting, asserted as the exact rate steps the DX7's rule produces: no change
/// at the bottom of a piano keyboard, seven times faster at middle C, and 112 times at the top of
/// the range, where the scaling stops.
///
/// The stopping point, key 114, is above the top of an 88-key keyboard, four and a half octaves
/// above middle C. That is asserted too: the scaling at key 114 cannot be reached by playing, and
/// the largest a player can reach, at the top of a piano keyboard, is printed.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "where rate scaling adds no steps, the envelope is the same to the bit"
)]
fn an_envelope_speeds_up_towards_the_top_of_the_keyboard() {
    // Measured at the slowest rate, deliberately. The engine will not play an envelope faster
    // than the click bound allows, and rate scaling reaches that bound long before it runs out of
    // steps; that precedence is asserted separately below. Starting from the slowest rate leaves
    // the bound far away, so this measures the rate scaling itself.
    let fall = |scaling: RateScaling, key: Key| settling_time(0, scaling, key);

    let strongest = RateScaling::STRONGEST;
    let bottom = fall(strongest, Key::LOWEST_ON_A_PIANO);
    let plain = fall(RateScaling::NONE, Key::LOWEST_ON_A_PIANO);
    assert_eq!(
        bottom, plain,
        "the bottom of a piano is where the speeding up starts, so it adds nothing there"
    );

    let middle = fall(strongest, Key::MIDDLE_C);
    let ratio = bottom / middle;
    assert!(
        (ratio - 7.0).abs() < 1e-9,
        "middle C at the strongest setting should run exactly seven times faster, and ran {ratio}"
    );

    // Where the scaling stops: the DX7's rule caps at key 114.
    let stops_at = Key::new(114).expect("a key number within the hundred and twenty-eight");
    let highest = Key::new(127).expect("a key number within the hundred and twenty-eight");
    assert_eq!(
        fall(strongest, stops_at),
        fall(strongest, highest),
        "past the stopping point every key should behave alike"
    );
    let capped = bottom / fall(strongest, stops_at);
    assert!(
        (capped - 112.0).abs() < 1e-9,
        "the fastest the speeding up reaches should be a hundred and twelve times, and was {capped}"
    );
    assert!(
        stops_at > Key::HIGHEST_ON_A_PIANO,
        "the stopping point is above the top of an eighty-eight key piano, which is why the \
         hundred and twelve times above is not reachable by playing"
    );
    let on_a_piano = bottom / fall(strongest, Key::HIGHEST_ON_A_PIANO);
    println!(
        "the most a player can reach on an eighty-eight key piano is {on_a_piano:.0} times faster"
    );

    // The click bound takes precedence over rate scaling. From a fast rate, rate scaling asks for
    // steps the bound will not allow, and the engine plays the bound instead, so the decay stops
    // getting faster well short of what the DX7 would do. This is the cost of that precedence,
    // measured.
    let fast = |key: Key| settling_time(90, strongest, key);
    let asked_for = bottom / fall(strongest, Key::HIGHEST_ON_A_PIANO);
    let allowed = fast(Key::LOWEST_ON_A_PIANO) / fast(Key::HIGHEST_ON_A_PIANO);
    assert!(
        allowed < asked_for,
        "from a fast setting the bound should hold the speeding up back, and it did not"
    );
    println!(
        "at a fast setting the top of a piano runs {allowed:.1} times faster rather than the \
         {asked_for:.0} the reference instrument would give, the click bound holding the rest back"
    );

    // Every rate, printed, because the specification requires the difference the bound makes to
    // be reported rather than merely accepted. The right-hand figure is what a player hears.
    let at_setting = |setting: u8, key: Key| settling_time(setting, strongest, key);
    println!("setting | the reference speeds up by | this instrument does");
    let mut lost_entirely = 0usize;
    for setting in 0..=99u8 {
        let got = at_setting(setting, Key::LOWEST_ON_A_PIANO)
            / at_setting(setting, Key::HIGHEST_ON_A_PIANO);
        if got < 1.01 {
            lost_entirely += 1;
        }
        if setting % 10 == 0 || setting == 99 {
            println!("{setting:>7} | {asked_for:>26.0} | {got:>20.1}");
        }
    }
    println!(
        "{lost_entirely} of the hundred settings get no speeding up at all once the click bound \
         has had its say"
    );

    // At the top of a piano keyboard, each rate scaling setting from 0 to 7 is at least as fast
    // as the one below it, and the strongest is faster than no scaling.
    let mut last = bottom;
    for setting in 0..=7u8 {
        let scaling =
            RateScaling::new(setting).expect("nought to seven are the settings there are");
        let here = fall(scaling, Key::HIGHEST_ON_A_PIANO);
        assert!(
            here <= last + 1e-12,
            "setting {setting} was slower than the setting below it"
        );
        last = here;
    }
    assert!(
        last < bottom,
        "no setting sped anything up, so this test is asserting nothing"
    );
}

/// Applying keyboard rate scaling for a key twice gives the same envelope as applying it once.
///
/// The key is chosen once when a note begins; applying it again must give the same envelope back,
/// or a note re-scaled every block, as the audio thread does, would drift.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "applying a key again must change nothing, to the bit"
)]
fn applying_a_key_twice_is_the_same_as_applying_it_once() {
    let shape = Envelope {
        levels: [unit(1.0), unit(0.6), unit(0.6), unit(0.0)],
        rates: [rate(70), rate(45), rate(99), rate(55)],
        scaling: RateScaling::STRONGEST,
    };
    let key = Key::new(84).expect("a key number within the hundred and twenty-eight");
    let once = shape.played_at(key);
    let twice = once.played_at(key);
    for at in [0.0, 0.002, 0.03, 0.4, 2.0] {
        assert_eq!(
            envelope_level(&once, moment(at), Some(moment(0.25))),
            envelope_level(&twice, moment(at), Some(moment(0.25))),
        );
    }
    assert_eq!(once, twice);
}

/// What the click bound costs keyboard rate scaling: a measured figure, not an open question.
///
/// The click bound takes precedence over reproducing the DX7's fastest envelope segments exactly.
/// The cost is not a softening but the loss of rate scaling: at rates fast
/// enough to meet the bound, the bound removes keyboard rate scaling entirely, so the same patch
/// settles in the same time at a key five octaves up as at the bottom. At slower rates the rate
/// scaling applies in full, up to nineteen times at the strongest setting. The crossover is
/// printed below.
///
/// Three properties are asserted, so that a change to the bound or to the scaling cannot move this
/// unnoticed: with no rate scaling every key takes the same time; at a rate well clear of the
/// bound the rate scaling applies in full; and at the fastest rate it is gone. The third is
/// asserted as the present cost rather than as correct: if it stops being true, the cost has
/// changed and is to be reported, rather than the test being broken.
#[test]
fn what_the_click_bound_costs_the_speeding_up_towards_the_top() {
    // Segment 3 goes from 0.7 to 0.7, a hold; its rate is 99 so that it holds for zero time and the
    // time to settle is the attack and decay alone.
    let envelope_at = |setting: u8, scaling: u8| Envelope {
        levels: [unit(1.0), unit(0.7), unit(0.7), unit(0.0)],
        rates: [rate(setting), rate(setting), rate(99), rate(setting)],
        scaling: RateScaling::new(scaling).expect("nought to seven"),
    };
    let low = Key::new(36).expect("a key on the keyboard");
    let high = Key::new(96).expect("a key on the keyboard");
    let speeded = |setting: u8, scaling: u8| -> (f64, f64, f64) {
        let envelope = envelope_at(setting, scaling);
        let at_low = time_to_settle(&envelope.played_at(low));
        let at_high = time_to_settle(&envelope.played_at(high));
        (at_low, at_high, at_low / at_high.max(f64::MIN_POSITIVE))
    };

    println!(
        "How long a note takes to settle, in milliseconds, at two keys five octaves apart.\n\
         The last column is how much faster the high note is, which is what rate scaling asks for.\n\
         speed  scaling   low key   high key   speeded up by"
    );
    for setting in [40u8, 60, 70, 74, 76, 80, 90, 99] {
        for scaling in [0u8, 3, 7] {
            let (at_low, at_high, factor) = speeded(setting, scaling);
            println!(
                "{setting:>5}  {scaling:>7}   {:>7.2}   {:>8.2}   {factor:>12.2}x",
                at_low * 1000.0,
                at_high * 1000.0
            );
        }
    }

    // The crossover, found rather than stated, so that the figure cannot go stale unnoticed.
    let strongest = 7;
    let full = speeded(40, strongest).2;
    let crossover = (0u8..=99)
        .find(|setting| speeded(*setting, strongest).2 < 1.01)
        .expect("the bound removes the speeding-up somewhere below the fastest setting");
    println!(
        "\nAt the strongest scaling the speeding-up is {full:.1}x at setting 40 and is gone \
         from setting {crossover} upwards. The reference instrument's own sounds use settings above \
         that; what they lose is not softness but the whole of the running-faster-up-the-keyboard."
    );

    // 1. With no rate scaling, every key takes the same time.
    for setting in [40u8, 76, 99] {
        let (_, _, factor) = speeded(setting, 0);
        assert!(
            (factor - 1.0).abs() < 1e-9,
            "at no scaling a note must take the same time at every key, and at setting {setting} \
             it was {factor:.4} times"
        );
    }
    // 2. Well clear of the bound, rate scaling applies in full. Four times at setting 3 and
    //    nineteen at setting 7 are the DX7's rule, not chosen here.
    let (_, _, gentle_three) = speeded(40, 3);
    let (_, _, gentle_seven) = speeded(40, 7);
    assert!(
        gentle_three > 3.5 && gentle_seven > 15.0,
        "at a setting clear of the bound the speeding-up must arrive in full, and it was \
         {gentle_three:.2}x at scaling 3 and {gentle_seven:.2}x at scaling 7"
    );
    // 3. At the fastest rate it is gone entirely. This is the cost of putting the click bound
    //    first, asserted so that it cannot change unnoticed.
    let (_, _, fastest) = speeded(99, 7);
    assert!(
        (fastest - 1.0).abs() < 0.01,
        "at the fastest setting the click bound is expected to have removed the speeding-up \
         entirely, and it was {fastest:.4} times; if this has changed, so has the cost of the \
         click bound"
    );
}
