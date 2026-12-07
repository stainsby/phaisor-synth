//! The delay: how the modulation waits and fades in, and how depth from the controls bypasses it.

use super::lfo;
use crate::lfo::prepared::Ramp;
use crate::lfo::{
    AmpModSensitivity, ControlDepth, LfoClock, LfoDelay, LfoDepth, LfoWaveform, PreparedLfo,
};
use crate::test_support::moment;

/// With Delay at 0, the modulation is at full depth from the first sample.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "full depth is a delay fraction of exactly 1"
)]
fn no_delay_means_the_movement_is_there_at_once() {
    let prepared = PreparedLfo::of(&lfo(40, 0, 99, 0, 7, LfoWaveform::Triangle));
    assert_eq!(
        prepared
            .state_at(moment(0.0), LfoClock::AT_THE_BEGINNING)
            .delay_fraction,
        1.0,
        "a sound with no delay must move under the LFO from the first sample"
    );
}

/// At the longest Delay, the modulation is held off, then fades in, and never steps: the delay
/// fraction is 0 at two seconds, part way at three, 1 at five, and only rises, by less than 0.01
/// per millisecond.
///
/// The two segments are the DX7's: it counts to halfway at one rate reporting zero, then to the end
/// at a second rate reporting its progress. The longest setting takes about 3.3 seconds in all.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "held off is a delay fraction of exactly 0 and fully in exactly 1"
)]
fn a_delay_waits_and_then_fades_the_movement_in() {
    let prepared = PreparedLfo::of(&lfo(40, 99, 99, 0, 7, LfoWaveform::Triangle));
    let delay_fraction = |at: f64| {
        prepared
            .state_at(moment(at), LfoClock::AT_THE_BEGINNING)
            .delay_fraction
    };

    assert_eq!(
        delay_fraction(0.0),
        0.0,
        "the movement is not there at the start"
    );
    assert_eq!(delay_fraction(2.0), 0.0, "nor two seconds in");
    let part_way = delay_fraction(3.0);
    assert!(
        part_way > 0.0 && part_way < 1.0,
        "three seconds in the movement is {part_way} of the way in, and should be part way"
    );
    assert_eq!(delay_fraction(5.0), 1.0, "by five seconds it is fully in");

    // It only rises, and never by a step.
    let mut last = 0.0;
    let mut largest_step: f64 = 0.0;
    for n in 0..5000 {
        let here = delay_fraction(f64::from(n) * 0.001);
        assert!(
            here >= last,
            "the movement went backwards at {n} milliseconds"
        );
        largest_step = largest_step.max(here - last);
        last = here;
    }
    assert!(
        largest_step < 0.01,
        "the movement came in with a step of {largest_step}, which is a jump rather than a fade"
    );
}

/// Modulation depth from a performance control applies at once; the patch's own depth still waits
/// for the delay.
///
/// The DX7's arrangement, from `Dx7Note::compute` in `msfa/dx7note.cc`: the patch's depth is
/// multiplied by the delay fraction and the controls' is not, and the larger is used. Checked
/// inside the delay's hold, during the fade-in and after it, for pitch and amplitude modulation;
/// with no control depth, the LFO is the patch's own, bit for bit.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the controls' depth alone is promised to be exactly what a patch without a delay gives"
)]
fn a_control_depth_comes_in_at_once_and_the_sounds_own_still_waits() {
    let sound = lfo(40, 99, 60, 60, 7, LfoWaveform::Triangle);
    let own = PreparedLfo::of(&sound);
    assert!(
        PreparedLfo::with_controls(&sound, ControlDepth::NONE) == own,
        "with no control depth the LFO must be the sound's own, bit for bit"
    );
    let controls = ControlDepth {
        pitch: LfoDepth::new(30).expect("a real depth"),
        amp: LfoDepth::new(30).expect("a real depth"),
    };
    let opened = PreparedLfo::with_controls(&sound, controls);
    // The controls' depth as the patch depth of a patch with no delay: what the controls alone
    // give.
    let no_delay = PreparedLfo::of(&lfo(40, 0, 30, 30, 7, LfoWaveform::Triangle));
    let follows = AmpModSensitivity::new(3).expect("a real sensitivity");

    for millis in (0..6000).step_by(7) {
        let at = moment(f64::from(millis) * 0.001);
        let state = opened.state_at(at, LfoClock::AT_THE_BEGINNING);
        let fixed = no_delay.state_at(at, LfoClock::AT_THE_BEGINNING);
        let delay_fraction = state.delay_fraction;
        if delay_fraction == 0.0 {
            // Inside the hold: the controls' depth alone, exactly as with no delay.
            assert!(
                opened.octaves(state) == no_delay.octaves(fixed)
                    && opened.phase_offset_per_hz(at, LfoClock::AT_THE_BEGINNING)
                        == no_delay.phase_offset_per_hz(at, LfoClock::AT_THE_BEGINNING)
                    && opened.amp_attenuation(state, follows)
                        == no_delay.amp_attenuation(fixed, follows),
                "inside the delay the control depth must be heard in full, at {millis} ms"
            );
            assert!(
                own.octaves(state) == 0.0,
                "and the sound's own must not, at {millis} ms"
            );
        }
        // Throughout: the larger of the two, so a control never reduces the patch's own
        // modulation.
        assert!(
            opened.octaves(state).abs()
                >= own.octaves(state).abs().max(no_delay.octaves(fixed).abs()),
            "the pitch movement must be the larger of the two, at {millis} ms"
        );
        assert!(
            opened.amp_attenuation(state, follows)
                >= own
                    .amp_attenuation(state, follows)
                    .max(no_delay.amp_attenuation(fixed, follows)),
            "the loudness movement must be the larger of the two, at {millis} ms"
        );
    }
    let late = moment(6.0);
    let state = opened.state_at(late, LfoClock::AT_THE_BEGINNING);
    assert!(
        state.delay_fraction == 1.0 && opened.octaves(state) == own.octaves(state),
        "once the delay is over the sound's own depth, the larger here, is what is heard"
    );
}

/// Delay 1, the shortest non-zero setting, takes under 0.1 s in all, and Delay 99 between 3 and
/// 4 s.
///
/// The range from a fraction of a second to seconds is what makes Delay a usable control rather
/// than a switch. The figures come from the DX7's arithmetic, not from a measurement here.
#[test]
fn the_delay_settings_span_from_a_moment_to_seconds() {
    let shortest = Ramp::of(LfoDelay::new(1).expect("a real delay"));
    let longest = Ramp::of(LfoDelay::LONGEST);
    assert!(
        shortest.waits + shortest.climbs < 0.1,
        "the shortest delay takes {} seconds",
        shortest.waits + shortest.climbs
    );
    assert!(
        (3.0..4.0).contains(&(longest.waits + longest.climbs)),
        "the longest delay takes {} seconds",
        longest.waits + longest.climbs
    );
}
