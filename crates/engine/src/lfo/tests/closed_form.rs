//! Every LFO value is a closed-form function of the moment: answerable in any order, with no drift.

use super::lfo;
use crate::lfo::{LfoClock, LfoRate, LfoState, LfoWaveform, PreparedLfo};
use crate::test_support::moment;

/// For every waveform, the LFO state at each moment is identical whether moments are queried
/// forwards, backwards or out of order.
///
/// The DX7 computes the LFO phase, the delay and the sample-and-hold counter by stepping once per
/// block, so a direct port would carry state and give the engine a second exception, besides
/// feedback, to its closed-form property.
#[test]
fn any_moment_is_answerable_directly_and_in_any_order() {
    for shape in LfoWaveform::ALL {
        let prepared = PreparedLfo::of(&lfo(40, 30, 60, 70, 5, shape));
        let moments: Vec<f64> = (0..400).map(|n| f64::from(n) * 0.017).collect();

        // Forwards, backwards and out of order: the same answers each time.
        let forwards: Vec<LfoState> = moments
            .iter()
            .map(|&at| prepared.state_at(moment(at), LfoClock::AT_THE_BEGINNING))
            .collect();
        let backwards: Vec<LfoState> = moments
            .iter()
            .rev()
            .map(|&at| prepared.state_at(moment(at), LfoClock::AT_THE_BEGINNING))
            .collect();
        let scattered: Vec<LfoState> = (0..400)
            .map(|n| {
                prepared.state_at(moment(moments[(n * 137) % 400]), LfoClock::AT_THE_BEGINNING)
            })
            .collect();

        for (index, &state) in forwards.iter().enumerate() {
            assert_eq!(
                state,
                backwards[399 - index],
                "the {} shape gave a different answer when asked backwards",
                shape.name()
            );
            assert_eq!(
                forwards[(index * 137) % 400],
                scattered[index],
                "the {} shape gave a different answer when asked out of order",
                shape.name()
            );
        }
    }
}

/// The LFO phase does not drift over an hour: a whole number of cycles later, the waveform value
/// is where it began, to within 1e-9.
///
/// The guarantee `position_does_not_drift_over_an_hour` makes for an operator, and it holds for
/// the same reason: the phase is computed from the moment rather than accumulated, so no
/// per-sample rounding error builds up.
#[test]
fn the_position_does_not_drift_over_an_hour() {
    let prepared = PreparedLfo::of(&lfo(50, 0, 99, 0, 7, LfoWaveform::Sine));
    let frequency = LfoRate::new(50).expect("a real rate").cycles_per_second();
    // The last whole number of cycles within an hour.
    let cycles = (3600.0 * frequency).floor();
    // Both moments include the same `LEAD`, so they are a whole number of cycles apart wherever it
    // puts them.
    let start = prepared.state_at(moment(0.0), LfoClock::AT_THE_BEGINNING);
    let after = prepared.state_at(moment(cycles / frequency), LfoClock::AT_THE_BEGINNING);
    assert!(
        (after.value - start.value).abs() < 1e-9,
        "after an hour and a whole number of cycles the position is {} where it began at {}",
        after.value,
        start.value
    );
}

/// On a held note, the LFO runs at the rate the Rate table gives for the setting, counted from the
/// LFO's output rather than read from `cycles_per_second`.
///
/// `ST.TONE.07` criterion 2. Rate is shown on the DX7's 0 to 99 scale, not in hertz, so the
/// criterion checks the rate against the table; at Rate 12 the LFO runs at 1.94 Hz.
///
/// The test counts upward crossings of the waveform's midpoint over ten seconds and compares the
/// count with the table. Comparing the table with itself would pass whatever the engine did with
/// it.
#[test]
fn a_held_note_moves_at_the_frequency_its_rate_setting_stands_for() {
    // Three settings across the range, each held long enough that a miscount of one cycle would
    // show. The slowest of the three completes about nineteen cycles in the window.
    for setting in [12u8, 40, 70] {
        let rate = LfoRate::new(setting).expect("a real rate");
        let promised = rate.cycles_per_second();
        let prepared = PreparedLfo::of(&lfo(setting, 0, 99, 0, 7, LfoWaveform::Sine));

        // Ten seconds, sampled far finer than the fastest of these rates.
        let seconds = 10.0;
        let steps = 200_000;
        let mut crossings = 0;
        let mut previous = prepared
            .state_at(moment(0.0), LfoClock::AT_THE_BEGINNING)
            .value;
        for step in 1..=steps {
            let at = seconds * f64::from(step) / f64::from(steps);
            let now = prepared
                .state_at(moment(at), LfoClock::AT_THE_BEGINNING)
                .value;
            // Upward crossings of the waveform's midpoint: one per cycle, whatever the starting
            // phase.
            if previous < 0.5 && now >= 0.5 {
                crossings += 1;
            }
            previous = now;
        }

        let counted = f64::from(crossings) / seconds;
        println!(
            "setting {setting}: counted {counted:.4} cycles a second, table says {promised:.4}"
        );
        // Within one cycle in ten seconds: the resolution of counting whole cycles in a fixed
        // window, and far tighter than any audible difference.
        assert!(
            (counted - promised).abs() < 0.1,
            "at setting {setting} the movement ran at {counted} cycles a second over {seconds} \
             seconds, where the rate table promises {promised}"
        );
    }
}
