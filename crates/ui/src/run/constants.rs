//! What never changes while the instrument runs: the ranges, steps and names the operator panels'
//! dials and Note cutoff's dials are built from, and the lists of choices the Instrument panel and
//! the settings menu offer.
//! The page asks for them once, as it opens, through [`constants`], rather than receiving them with
//! every view. Each panel's module gives its own part, and this gathers them into the one answer.

use phaisor_engine::lfo::AmpModSensitivity;
use phaisor_engine::op::{Detune, RateScaling, ScalingDepth, VelocitySensitivity};
use phaisor_io::sound::Cutoff;
use serde::Serialize;

use super::operator::{self, AmountRange};
use super::performance::{self, ChorusView, GlideTimeView, VoicesView};
use super::setup;
use super::tuning::{BandView, PitchView, bands_view, pitch_view};
use crate::controls::{HOW_MANY, Panel};
use crate::keyboard;

/// The ranges, steps and names by which the page builds and works the operator panels' dials and
/// Note cutoff's dials, and the lists of choices the rest of the screen offers.
#[derive(Serialize)]
pub(super) struct Constants {
    /// The numbers the page needs to turn a gesture into a movement.
    pub(super) gestures: GesturesView,
    /// The three ratio bands' shapes, in the order coarse, fine, detune, then the fixed band's.
    pub(super) bands: Vec<BandView>,
    /// What those bands span.
    pub(super) pitch: PitchView,
    /// The Modulation dial's range, opening value and reading.
    pub(super) modulation: AmountRange,
    /// The Feedback dial's range, opening value and reading.
    pub(super) feedback: AmountRange,
    /// The maximum amplitude modulation sensitivity (LFO depth).
    pub(super) amp_mod_sensitivity_top: u8,
    /// The maximum rate scaling: the DX7's 7.
    pub(super) rate_scaling_top: u8,
    /// The names of the four keyboard level scaling curves, in the engine's order, so the page
    /// carries no copy of a list the engine owns.
    pub(super) keyboard_shapes: Vec<String>,
    /// The maximum scaling depth, and the lowest and highest break point.
    pub(super) keyboard_depth_top: u8,
    pub(super) keyboard_lowest: u8,
    pub(super) keyboard_highest: u8,
    /// The name of each key from the lowest MIDI note, 0, to the highest, 127, so that a note name
    /// typed into the Break reading or a computer key's note is named by the instrument's rule
    /// rather than a copy of it.
    pub(super) key_names: Vec<String>,
    /// The maximum DX7 detune either way: the DX7's 7.
    pub(super) detune_furthest: i8,
    /// The maximum velocity sensitivity: also 7, but a different DX7 parameter that happens to
    /// share the detune's range, so it has its own field.
    pub(super) velocity_top: u8,
    /// The four waveform controls of the most sine-like waveform, which the instrument opens on
    /// and a double-click returns to.
    ///
    /// They are readings measured from a sine (a Departure of 0 and two direction rings at the
    /// middle of their travel), not the raw numbers of `MOST_LIKE_A_SINE`, and are taken from
    /// `Panel::default`, so there is one definition of them.
    pub(super) opens_at: [f64; HOW_MANY],
    /// How many whole units each waveform control's reading divides its travel into: hundredths
    /// for the Knot, degrees for the three angles. See `controls::READING_STEPS`.
    pub(super) shape_steps: [f64; HOW_MANY],
    /// Where each waveform control's travel ends, in the same units: Departure stops a quarter
    /// turn from the sine. See `controls::TOPS`.
    pub(super) shape_tops: [f64; HOW_MANY],
    /// The name of each split point, from the lowest.
    pub(super) split_points: Vec<String>,
    /// The name of each glide mode.
    pub(super) glide_modes: Vec<String>,
    /// Each glide time on offer, from the shortest.
    pub(super) glide_times: Vec<GlideTimeView>,
    /// Each chorus setting, with its hover text.
    pub(super) choruses: Vec<ChorusView>,
    /// The polyphony choices, in the order they are offered.
    pub(super) note_counts: Vec<VoicesView>,
    /// The engine's name for each of the LFO's six waveforms.
    pub(super) lfo_shapes: Vec<String>,
    /// Each oversampling setting's name on screen.
    pub(super) qualities: Vec<String>,
    /// Each oversampling setting's factor, which its button shows.
    pub(super) quality_factors: Vec<usize>,
    /// Each oversampling setting's hover text: its name and what it is for.
    pub(super) quality_explains: Vec<String>,
    /// The name of each curve Note cutoff's ramp to silence can follow.
    pub(super) cutoff_curves: Vec<String>,
    /// The least and most Threshold and Masking level, in dB.
    pub(super) cutoff_least_threshold: f64,
    pub(super) cutoff_most_threshold: f64,
    /// The shortest and longest ramp to silence, in milliseconds.
    pub(super) cutoff_least_release: f64,
    pub(super) cutoff_most_release: f64,
    /// The shortest and longest hold time, in milliseconds.
    pub(super) cutoff_least_hold: f64,
    pub(super) cutoff_most_hold: f64,
    /// How far the level Note cutoff reads may fall over one hold time, in dB, which the Hold
    /// dial's hover text states.
    pub(super) cutoff_fall_per_hold: f64,
}

/// The constants the page needs so that no number describing a gesture is written twice.
#[derive(Serialize)]
pub(super) struct GesturesView {
    /// How far the mouse moves to take a band from one end to the other, in pixels.
    pub(super) sweep: f64,
    /// How much finer every gesture becomes while Shift is held.
    pub(super) finer_with_shift: f64,
    /// The fraction of a continuous band one wheel notch covers.
    pub(super) wheel_fraction: f64,
}

/// The highest MIDI note number.
const MIDI_HIGHEST: u8 = 127;

/// The ranges, steps and names the page builds the operator panels' dials and Note cutoff's dials
/// from, and the lists of choices the Instrument panel and the settings menu offer, asked for once
/// as it opens.
///
/// implements: CAP.UI.OPERATOR.SHOW
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
/// implements: CAP.UI.PERFORMANCE.SETTINGS
/// implements: CAP.UI.SETUP.RATES
/// implements: CAP.UI.SETUP.CUTOFF
#[tauri::command]
pub(super) fn constants() -> Constants {
    Constants {
        gestures: GesturesView {
            sweep: crate::band::SWEEP,
            finer_with_shift: crate::band::FINER_WITH_SHIFT,
            wheel_fraction: crate::band::WHEEL_FRACTION,
        },
        bands: bands_view(),
        pitch: pitch_view(),
        modulation: operator::modulation_range(),
        feedback: operator::feedback_range(),
        amp_mod_sensitivity_top: AmpModSensitivity::STRONGEST.get(),
        rate_scaling_top: RateScaling::STRONGEST.get(),
        velocity_top: VelocitySensitivity::STRONGEST.get(),
        keyboard_shapes: keyboard::shape_names(),
        keyboard_depth_top: ScalingDepth::STEEPEST.get(),
        keyboard_lowest: keyboard::LOWEST,
        keyboard_highest: keyboard::HIGHEST,
        key_names: (0..=MIDI_HIGHEST).map(keyboard::key_reads).collect(),
        detune_furthest: Detune::FURTHEST,
        opens_at: Panel::default().values(),
        shape_steps: crate::controls::READING_STEPS,
        shape_tops: crate::controls::TOPS,
        split_points: crate::instrument::split_point_names(),
        glide_modes: crate::instrument::glide_names(),
        glide_times: performance::glide_times(),
        choruses: performance::choruses(),
        note_counts: performance::note_counts(),
        lfo_shapes: crate::instrument::lfo_shape_names(),
        qualities: setup::qualities(),
        quality_factors: setup::quality_factors(),
        quality_explains: setup::quality_explains(),
        cutoff_curves: setup::cutoff_curves(),
        cutoff_least_threshold: *Cutoff::THRESHOLDS.start(),
        cutoff_most_threshold: *Cutoff::THRESHOLDS.end(),
        cutoff_least_release: *Cutoff::RELEASES.start(),
        cutoff_most_release: *Cutoff::RELEASES.end(),
        cutoff_least_hold: *Cutoff::HOLDS.start(),
        cutoff_most_hold: *Cutoff::HOLDS.end(),
        cutoff_fall_per_hold: Cutoff::FALL_PER_HOLD,
    }
}
