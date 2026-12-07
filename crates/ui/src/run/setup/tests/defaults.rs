//! Defaults: the settings menu put back, and everything else left alone.

use crate::run::Setting;
use crate::run::test_support::semitones;
use phaisor_engine::render::Quality;
use phaisor_io::sound::Volume;

/// Defaults puts every setting in the settings menu back to what a new instrument opens with, and
/// leaves the MIDI input, the audio output and the window size as they were. `ST.PLAY.27` criteria
/// 1 and 2, `CAP.UI.SETUP.DEFAULTS`, driven through the command's own method.
///
/// Every setting is first moved away from its opening value, and the test says so if one was not,
/// so a setting Defaults never touches cannot pass on its opening value. The opening values are
/// read from `Setting::default()`, never written out here.
///
/// Everything outside the menu is left alone too: the master volume, the reverb, the mod wheel
/// settings and the patch being edited. A Defaults implemented as a new instrument with three
/// settings carried across would pass the first half and lose the patch, so everything the
/// instrument remembers is compared, after being written to the settings file and read again, as
/// on closing and opening.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the fixture must move every setting from where it opens, and any difference at all will do"
)]
#[expect(
    clippy::too_many_lines,
    reason = "one fixture moves every setting, and the comparison after Defaults needs all of them together"
)]
fn defaults_puts_the_settings_menu_back_and_leaves_the_rest_alone() {
    use crate::scaling::Scale;
    use crate::settings::Remembered;
    use phaisor_io::perform::{BendRange, Performance, Tune};
    use phaisor_io::sound::{Cutoff, ReleaseCurve};

    let new = Setting::default();
    let mut state = Setting {
        // In the menu, and put back.
        quality: *Quality::ALL
            .iter()
            .find(|setting| **setting != new.quality)
            .expect("there is more than one oversampling setting"),
        computer_keys: !new.computer_keys,
        cutoff: Cutoff {
            on: !new.cutoff.on,
            threshold: new.cutoff.threshold + 10.0,
            mask: !new.cutoff.mask,
            masking_threshold: new.cutoff.masking_threshold + 10.0,
            release: new.cutoff.release + 5.0,
            curve: *ReleaseCurve::ALL
                .iter()
                .find(|curve| **curve != new.cutoff.curve)
                .expect("there is more than one release curve"),
            hold: new.cutoff.hold + 100.0,
        },
        // In the menu, and kept.
        keyboard: Some("the keyboard the player chose".to_owned()),
        output: Some("the output the player chose".to_owned()),
        scale: Scale::read("1.5").expect("1.5 is a size the instrument opens at"),
        // Outside the menu, and kept.
        volume: Volume::new(0.5).expect("half is a volume"),
        ..Setting::default()
    };
    state.choose_polyphony(0);
    state.performance.tune = Tune::nearest(new.performance.tune.get() + 25);
    state.performance.bend_range = BendRange::new(7).expect("seven is a bend range");
    state.patch_mut().transpose = semitones(-7);

    let before = state.remembered();
    let opening = new.remembered();
    for (moved, what) in [
        (before.quality != opening.quality, "the oversampling"),
        (before.polyphony != opening.polyphony, "the polyphony"),
        (
            before.performance.tune != opening.performance.tune,
            "the concert tuning",
        ),
        (
            before.computer_keys != opening.computer_keys,
            "Computer keys",
        ),
        (before.keyboard != opening.keyboard, "the keyboard"),
        (before.output != opening.output, "the output"),
        (before.scale != opening.scale, "the window size"),
        (before.volume != opening.volume, "the volume"),
        (
            before.performance.bend_range != opening.performance.bend_range,
            "the bend range",
        ),
    ] {
        assert!(moved, "{what} was not moved, so this test cannot see it");
    }
    let (was, opens) = (before.cutoff, opening.cutoff);
    assert!(
        was.on != opens.on
            && was.threshold != opens.threshold
            && was.mask != opens.mask
            && was.masking_threshold != opens.masking_threshold
            && was.release != opens.release
            && was.curve != opens.curve
            && was.hold != opens.hold,
        "every one of Note cutoff's seven settings must be moved, and {was:?} leaves one where a new \
         instrument opens it ({opens:?})"
    );

    state.settings_to_defaults();

    let wanted = Remembered {
        quality: opening.quality,
        polyphony: opening.polyphony,
        performance: Performance {
            tune: opening.performance.tune,
            ..before.performance
        },
        computer_keys: opening.computer_keys,
        cutoff: opening.cutoff,
        ..before.clone()
    };
    assert_eq!(
        state.remembered(),
        wanted,
        "Defaults must put the menu's settings back to a new instrument's and change nothing else"
    );
    let sound = state.voice_in_hand();
    assert_eq!(
        (
            sound.quality,
            sound.polyphony,
            sound.performance.tune,
            sound.cutoff
        ),
        (
            opening.quality,
            opening.polyphony,
            opening.performance.tune,
            opening.cutoff
        ),
        "what Defaults put back must reach the sound"
    );

    let directory = phaisor_test_support::Scratch::new("ui-run-defaults");
    crate::settings::tests::save(&state.remembered(), &directory)
        .expect("the settings can be written");
    let (back, _) = crate::settings::tests::load(&directory, &opening);
    let without_the_patches = |mut remembered: Remembered| {
        remembered.splits.lower.patch = None;
        remembered.splits.upper.patch = None;
        remembered
    };
    assert_eq!(
        without_the_patches(back),
        without_the_patches(wanted),
        "what Defaults left must be what the instrument opens with next time"
    );
}
