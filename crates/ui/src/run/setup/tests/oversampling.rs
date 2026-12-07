//! The oversampling setting: what the audio thread is given, the factor shown, and each button's
//! hover text.

use crate::rates::purpose;
use crate::run::Setting;
use crate::run::constants::constants;
use phaisor_engine::render::Quality;

/// Changing the oversampling setting changes what the audio thread is given.
///
/// This is the interface's half: the drop-down reaches the setting, and the setting reaches the
/// patch the audio thread is given. Whether the output samples then differ is the audio path's
/// half, asserted by `oversampling_changes_the_samples_that_come_out` in `CMP.IO`.
#[test]
fn the_oversampling_choice_reaches_the_sound() {
    let mut state = Setting::default();
    let mut seen = Vec::new();
    for (which, quality) in Quality::ALL.iter().enumerate() {
        state.quality = *quality;
        assert_eq!(
            state.voice_in_hand().quality,
            *quality,
            "the sound handed to the audio thread did not carry the {} setting",
            quality.name()
        );
        // The screen shows the setting in force.
        assert_eq!(
            state.view(None).setup.quality,
            which,
            "the screen shows a different oversampling setting from the one in force"
        );
        seen.push(state.voice_in_hand().quality);
    }
    assert_eq!(seen.len(), Quality::ALL.len());
}

/// The oversampling factor shown matches the setting in force, for every setting the engine
/// offers, and no oversampling reads as a factor of 1. Read as the page reads it: the factor at the
/// place of the setting in force, which its Oversampling buttons show.
#[test]
fn the_multiplier_shown_matches_the_setting() {
    let factors = constants().quality_factors;
    for (which, quality) in Quality::ALL.into_iter().enumerate() {
        let mut state = Setting::default();
        state.set_quality(which);
        let shown = state.setup_view();
        assert_eq!(
            factors[shown.quality],
            quality.factor(),
            "the {} setting is {} times oversampled and the screen shows a factor of {}",
            quality.name(),
            quality.factor(),
            factors[shown.quality]
        );
    }
    let mut state = Setting::default();
    state.set_quality(
        Quality::ALL
            .iter()
            .position(|quality| *quality == Quality::Raw)
            .expect("the engine offers no oversampling"),
    );
    let shown = state.setup_view();
    assert_eq!(
        factors[shown.quality], 1,
        "no oversampling should read as a factor of 1"
    );
}

/// The hover text the instrument sends for each oversampling setting names the setting as
/// `ST.SCREEN.05` criterion 4 does, then says what the setting is for, as `ST.TONE.02` criterion 1
/// asks. Read as the page reads it: the hover text at each button's place in the run. The fault it
/// catches is the hover text stopping at the name, "2× oversampling", with the setting's purpose
/// sent nowhere the page shows. That the page puts these words on the buttons is read off the
/// running screen by `each_oversampling_buttons_hover_text_says_what_it_is_for`.
#[test]
fn each_oversampling_setting_is_sent_with_hover_text_saying_what_it_is_for() {
    let hovers = constants().quality_explains;
    assert_eq!(
        hovers.len(),
        Quality::ALL.len(),
        "there should be one hover text for each oversampling setting"
    );
    for (which, quality) in Quality::ALL.into_iter().enumerate() {
        let name = match quality.factor() {
            1 => "Oversampling off".to_owned(),
            factor => format!("{factor}× oversampling"),
        };
        assert_eq!(
            hovers[which],
            format!("{name}: {}", purpose(quality)),
            "the ×{} button's hover text should name the setting and say what it is for",
            quality.factor()
        );
    }
}
