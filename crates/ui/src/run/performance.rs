//! The Instrument pane's settings of the whole instrument, and the patch-wide transpose and
//! oscillator key sync beside them: Volume, reverb, chorus, spread, the Performance dials, the
//! wheels, polyphony and glide. `CAP.UI.PERFORMANCE.INSTRUMENT` and `CAP.UI.PERFORMANCE.SETTINGS`.
//!
//! A setting of the instrument rather than of the patch survives loading another patch and is not
//! written into a saved one.

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::lfo::PitchSensitivity;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::reverb::ReverbSettings;
use phaisor_io::notes::{GlideMode, GlideTime, Polyphony};
use phaisor_io::perform::{BendStep, ModRange, Performance};
use phaisor_io::sound::Volume;
use phaisor_patch::Transpose;
use serde::Serialize;
use tauri::State;

use super::modulation::{LfoView, PitchEnvelopeView};
use super::said::Refusal;
use super::{Held, Setting, View, change, clamped, on_the_reading};
use crate::decibels::{decibels_of, gain_of};
use crate::instrument::{self, ModDestination, PerformPart};

#[cfg(test)]
mod tests;

/// The Instrument pane, as the screen shows it: the settings of the whole instrument, and the
/// patch-wide settings shown beside them.
#[derive(Serialize)]
pub(super) struct InstrumentView {
    /// The polyphony, as its index in the list of choices.
    ///
    /// A choice from a list, like Oversampling; the Polyphony dial steps through the list rather
    /// than over the voice counts themselves.
    pub(super) polyphony: usize,
    /// The split point, as its index in the constants' list of split points.
    pub(super) split_point: usize,
    /// The glide mode, as its index in the constants' list of modes.
    pub(super) glide: usize,
    /// The glide time, as its index in the constants' list of times.
    pub(super) glide_time: usize,
    /// The chorus setting, as its index in the constants' list of settings.
    pub(super) chorus: usize,
    /// The key-tracked stereo spread, from 0 to the widest.
    pub(super) spread: f64,
    /// The spread as its dial shows it: a percentage of the widest, or `off`.
    pub(super) spread_reads: String,
    /// Whether glide is off, so the page can grey out Glide time and say that it does nothing.
    ///
    /// This is whether glide is off, not whether the setting does nothing. The two differ in one
    /// case, glide on with the time at instant, and there the page must not grey out Glide time
    /// or say that glide is off: that would point the player away from the one control that makes
    /// the instrument glide.
    pub(super) glide_idle: bool,
    /// The polyphony choice the instrument opens at, as an index into the constants' list of
    /// choices, [`note_counts`].
    ///
    /// The Polyphony control is a dial, and a dial has a default: where a double-click returns it
    /// and where its mark is drawn. It is the instrument's own opening setting, not a number the
    /// page chose.
    pub(super) note_counts_open_at: usize,
    /// The master volume, as a position along the control's travel, 0 to 1.
    ///
    /// The travel is not the gain. The gain runs from silence to eight times unity, and a control
    /// that spread that evenly would put every useful setting in its first sixth (see
    /// `volume_travel`). The page reads this fraction and the reading below, and never works either
    /// out itself.
    pub(super) volume: f64,
    /// The master volume as the control's reading shows it.
    pub(super) volume_reads: String,
    /// The volume control's default, as a position along its travel, where a double-click returns
    /// it.
    pub(super) volume_opens_at: f64,
    /// The reverb level, from 0 to full. 0 is off.
    pub(super) reverb: f64,
    /// The reverb level as the Reverb level dial shows it: the wet gain in dB below its maximum, or
    /// `off`. See [`reverb_reads`].
    pub(super) reverb_reads: String,
    /// The room size.
    pub(super) reverb_size: f64,
    /// Whether the reverb currently does nothing, so the page can show that Room size does
    /// nothing.
    pub(super) reverb_idle: bool,
    /// The reverb's stereo width, from mono at 0 to full width at 1.
    pub(super) reverb_width: f64,
    /// The width as its dial shows it: `mono`, or a percentage of full width.
    pub(super) reverb_width_reads: String,
    /// The patch's transpose, in semitones.
    ///
    /// One setting for the patch, not one per operator, as on the DX7. 36.7% of the factory
    /// patches are transposed, and all four factory basses are an octave down.
    pub(super) transpose: i8,
    /// The transpose in a musician's words, worked out here.
    ///
    /// `ST.PATCH.03` criterion 4 asks for the meaning rather than the number, and
    /// `CAP.UI.PERFORMANCE.INSTRUMENT` guarantees this reading. The page shows the transpose in
    /// semitones at present, not this.
    pub(super) transpose_reads: String,
    /// The maximum transpose either way, in semitones.
    pub(super) transpose_furthest: i8,
    /// Whether oscillator key sync is on: every operator restarts its phase at each note.
    ///
    /// On, every note of the patch starts identically; off, the operators run free between notes,
    /// so each note starts them at a different phase.
    pub(super) osc_key_sync: bool,
    /// The LFO's settings.
    pub(super) lfo: LfoView,
    /// The player's controls other than the keys.
    pub(super) perform: PerformView,
    /// The patch's pitch envelope, or the selected operator's own where each has its own.
    pub(super) pitch_envelope: PitchEnvelopeView,
}

/// One glide time on offer.
#[derive(Serialize)]
pub(super) struct GlideTimeView {
    /// Its name on screen, such as "120 ms".
    pub(super) name: String,
    /// The same time in seconds, so that a time typed into the dial is matched against the
    /// choices without the page parsing a name back into a number.
    pub(super) seconds: f64,
}

/// One polyphony choice.
#[derive(Serialize)]
pub(super) struct VoicesView {
    /// Its name on screen, such as "8 voices".
    pub(super) name: String,
    /// How many voices it is, so that a number typed into the dial is matched against the choices
    /// without the page parsing a name back into a number.
    pub(super) voices: usize,
}

/// One chorus setting.
#[derive(Serialize)]
pub(super) struct ChorusView {
    /// Its name, as its button reads.
    pub(super) name: String,
    /// What it does, for its hover text: the delay sweep's depth and rate.
    pub(super) explains: String,
}

/// The player's controls other than the keys, as the Performance group shows them.
///
/// Settings of the instrument, not of the patch: loading another patch does not retune the
/// player's instrument (`ST.PLAY.11`). Every inactive state here is stated by the instrument
/// rather than worked out by the page.
#[derive(Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent fact the page reads by name, not a state machine"
)]
pub(super) struct PerformView {
    /// The four dials, in the order the group shows them ([`PerformPart::ALL`]): Concert tuning in
    /// cents, the pitch bend Range, its Step, and Mod depth.
    pub(super) dials: Vec<PerformDialView>,
    /// What the tuning means, in a player's words: `CAP.UI.PERFORMANCE.SETTINGS` guarantees this
    /// reading. The page shows the tuning in hertz at present, not this.
    pub(super) tune_reads: String,
    /// The concert pitch the instrument is tuned to, in hertz, shown on the dial itself, which is
    /// labelled Concert tuning.
    pub(super) tune_hertz: String,
    /// The mod wheel's three destinations, in the order the pane shows them
    /// ([`ModDestination::ALL`]).
    pub(super) destinations: Vec<DestinationView>,
    /// Whether Pitch bend is switched on.
    pub(super) bend_on: bool,
    /// Whether the Range dial currently does nothing, because the bend is stepped.
    ///
    /// The unexpected case, and the DX7's own behaviour: a stepped bend spans an octave each way
    /// whatever the range. Showing it is better than leaving the player to find that a dial does
    /// nothing.
    pub(super) bend_range_idle: bool,
    /// Whether the Step dial currently does nothing, because Pitch bend is off.
    pub(super) bend_step_idle: bool,
    /// Whether the mod wheel currently does nothing, because it has no destination or its Mod depth
    /// is 0.
    pub(super) mod_idle: bool,
}

/// One of the Performance group's four dials.
///
/// The tuning runs either side of 0 and the other three do not, which is why these are reals
/// rather than integers like the LFO's.
#[derive(Serialize)]
pub(super) struct PerformDialView {
    /// Where the setting stands.
    pub(super) setting: f64,
    /// The least it can be.
    pub(super) lowest: f64,
    /// The most it can be.
    pub(super) highest: f64,
    /// Where a double-click returns it.
    pub(super) opens_at: f64,
}

/// One of the mod wheel's destinations.
#[derive(Serialize)]
pub(super) struct DestinationView {
    /// What it is called.
    pub(super) name: &'static str,
    /// Whether the mod wheel is assigned to it.
    pub(super) pointed_at: bool,
    /// Whether it currently does nothing in the patch the panels show, so the page can grey it
    /// out. A greyed-out destination stays fully settable, because the next patch loaded may use
    /// it. See [`Setting::destination_idle`].
    pub(super) idle: bool,
}

/// Set the master volume, from a position along the control's travel.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_volume(travel: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_volume(travel))
}

/// Set the master volume, from dB typed into the reading.
///
/// The curve and the units both stay here. A player typing `-6.0` is naming a level, not a
/// position along the control, so the page sends what was typed and this works out both the gain
/// and the ring's position. Having the page convert dB to a gain, or invert the travel curve to
/// place the ring, would be a second copy of one rule.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_volume_decibels(decibels: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_volume_decibels(decibels))
}

/// Set the reverb level and room size.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_reverb(amount: f64, size: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_reverb_at(amount, size);
    })
}

/// Set the reverb level from dB typed into its reading.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_reverb_decibels(decibels: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_reverb_decibels(decibels))
}

/// Set the reverb's stereo width, from mono at 0 to full width at 1.
///
/// Its own command rather than a third argument to [`set_reverb`], so that the dial can be removed
/// without touching the other two.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_reverb_width(width: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_reverb_width(width))
}

/// Set the reverb's stereo width as a percentage of full width, as its reading shows it and a
/// player types it.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_reverb_width_percent(
    percent: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| state.set_reverb_width(percent / PERCENT))
}

/// Set the chorus.
///
/// An index into the list rather than a name, as every other list on this screen is chosen, so
/// that the page never carries the settings.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_chorus(which: usize, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_chorus(which))
}

/// Set the key-tracked stereo spread, from 0 to the widest.
///
/// A value that is not a real number is off, and one past either end is held at that end.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_spread(amount: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_spread(amount))
}

/// Set the key-tracked stereo spread as a percentage of the widest, as its reading shows it and a
/// player types it.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_spread_percent(percent: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_spread(percent / PERCENT))
}

/// Set the patch's transpose, in semitones: a setting of the patch, saved with it, unlike the
/// settings of the instrument beside it.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_transpose(value: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_transpose(value);
    })
}

/// Set oscillator key sync, the Retrigger switch: whether every operator restarts its phase at each
/// note.
///
/// A setting of the patch, like the transpose. On, every note starts identically; off, the
/// operators run free between notes, so no two notes start quite the same.
///
/// It sits beside the LFO's Key sync switch and is a different setting: that one restarts the
/// LFO; this one restarts the six operators. The two are labelled so that neither reads as the
/// other.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_osc_key_sync(restarts: bool, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_osc_key_sync(restarts);
    })
}

/// Move one of the four Performance dials: Concert tuning, or one of the three that set what the
/// wheels do.
///
/// implements: CAP.UI.PERFORMANCE.SETTINGS
#[tauri::command]
pub(super) fn set_performance(
    part: usize,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.move_performance(part, value);
    })
}

/// Set Concert tuning to a frequency of A typed in Hz, the unit its reading shows.
///
/// implements: CAP.UI.PERFORMANCE.SETTINGS
#[tauri::command]
pub(super) fn set_tuning_in_hertz(hertz: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.tune_in_hertz(hertz);
    })
}

/// Switch Pitch bend on or off.
///
/// A switch of this instrument's own, not the DX7's. It is not the same as a range of 0: it leaves
/// Range and Step where the player set them, and it stops a stepped bend, which a range of 0 does
/// not.
///
/// implements: CAP.UI.PERFORMANCE.SETTINGS
#[tauri::command]
pub(super) fn switch_the_pitch_wheel(on: bool, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.switch_the_pitch_wheel(on))
}

/// Assign the mod wheel to one of its three destinations, or remove it from that one: the
/// destination at that place in [`ModDestination::ALL`].
///
/// implements: CAP.UI.PERFORMANCE.SETTINGS
#[tauri::command]
pub(super) fn point_the_mod_wheel(
    which: usize,
    on: bool,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| state.point_the_mod_wheel(which, on))
}

/// Set the polyphony.
///
/// An index into the list rather than a number of voices, as Oversampling is chosen, so that the
/// page never carries the list.
///
/// implements: CAP.UI.PERFORMANCE.SETTINGS
#[tauri::command]
pub(super) fn set_polyphony(which: usize, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.choose_polyphony(which);
    })
}

/// Set the glide mode.
///
/// implements: CAP.UI.PERFORMANCE.SETTINGS
#[tauri::command]
pub(super) fn set_glide(which: usize, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_glide(which))
}

/// Set the glide time.
///
/// implements: CAP.UI.PERFORMANCE.SETTINGS
#[tauri::command]
pub(super) fn set_glide_time(which: usize, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_glide_time(which))
}

/// The polyphony choices, in the order they are offered.
///
/// The instrument's list, never the page's, so that there is one copy of it.
pub(super) fn note_counts() -> Vec<VoicesView> {
    Polyphony::CHOICES
        .iter()
        .map(|&voices| VoicesView {
            name: if voices == 1 {
                "1 voice".to_owned()
            } else {
                format!("{voices} voices")
            },
            voices,
        })
        .collect()
}

/// Each glide time on offer, from the shortest.
pub(super) fn glide_times() -> Vec<GlideTimeView> {
    GlideTime::CHOICES
        .iter()
        .map(|&seconds| GlideTimeView {
            name: instrument::glide_time_name(seconds),
            seconds,
        })
        .collect()
}

/// Each chorus setting, in the engine's order, with its hover text.
pub(super) fn choruses() -> Vec<ChorusView> {
    ChorusMode::ALL
        .iter()
        .map(|&setting| ChorusView {
            name: setting.name().to_owned(),
            explains: chorus_explains(setting),
        })
        .collect()
}

impl Setting {
    /// The Instrument pane, drawn from this setting.
    pub(super) fn instrument_view(&self) -> InstrumentView {
        InstrumentView {
            volume: volume_travel(self.volume.get()),
            // Worded here, so the page carries no second copy of the rule.
            volume_reads: volume_reads(self.volume.get()),
            volume_opens_at: volume_travel(Volume::OPENS_AT.get()),
            reverb: self.reverb.amount.get(),
            reverb_reads: reverb_reads(self.reverb.amount.get()),
            reverb_size: self.reverb.size.get(),
            reverb_idle: self.reverb.changes_nothing(),
            reverb_width: self.reverb.width.get(),
            reverb_width_reads: reverb_width_reads(self.reverb.width.get()),
            transpose: self.patch().transpose.get(),
            transpose_reads: instrument::shift_reads(self.patch().transpose.get()),
            transpose_furthest: Transpose::FURTHEST,
            osc_key_sync: self.patch().osc_key_sync,
            lfo: self.lfo_view(),
            perform: self.perform_view(),
            pitch_envelope: self.pitch_envelope_view(),
            polyphony: self.polyphony.place(),
            note_counts_open_at: Polyphony::OPENS_AT.place(),
            split_point: instrument::split_point_place(self.split_point),
            glide: instrument::glide_place(self.glide),
            glide_time: self.glide.time.place(),
            glide_idle: self.glide.mode == GlideMode::Never,
            chorus: usize::from(u8::from(self.chorus)),
            spread: self.spread.get(),
            spread_reads: spread_reads(self.spread),
        }
    }

    /// The player's controls other than the keys, as the Performance group shows them.
    fn perform_view(&self) -> PerformView {
        let performance = &self.performance;
        PerformView {
            dials: PerformPart::ALL
                .iter()
                .map(|part| PerformDialView {
                    setting: part.at(performance),
                    lowest: part.lowest(),
                    highest: part.highest(),
                    opens_at: part.at(&Performance::OPENS_AT),
                })
                .collect(),
            tune_reads: instrument::tuning_reads(performance.tune),
            tune_hertz: instrument::tuning_in_hertz(performance.tune),
            destinations: ModDestination::ALL
                .iter()
                .map(|destination| DestinationView {
                    name: destination.name(),
                    pointed_at: destination.pointed_at(performance),
                    idle: self.destination_idle(*destination),
                })
                .collect(),
            bend_on: performance.bend_on,
            // A stepped bend spans an octave each way whatever the range, the DX7's own
            // arithmetic, which is shown rather than left to be found. Pitch bend off makes both
            // dials inactive, which is the purpose of the switch.
            bend_range_idle: !performance.bend_on || performance.bend_step != BendStep::SMOOTH,
            bend_step_idle: !performance.bend_on,
            mod_idle: performance.mod_assign.points_at_nothing()
                || performance.mod_range == ModRange::NONE,
        }
    }

    /// Whether a mod wheel destination currently does nothing in the patch the panels show.
    ///
    /// Two of the three enable the patch's own modulation rather than adding any. The mod wheel
    /// raises the LFO's pitch and amplitude modulation depths to at least its own amount, so
    /// neither depth decides this. What decides it is the patch's pitch modulation sensitivity,
    /// and whether any operator in use has an amplitude modulation sensitivity above 0. Volume is
    /// direct and is never inactive.
    fn destination_idle(&self, destination: ModDestination) -> bool {
        match destination {
            ModDestination::Pitch => self.patch().lfo.pitch_sensitivity == PitchSensitivity::NONE,
            ModDestination::Amp => !self.any_amp_mod_sensitivity(),
            ModDestination::Volume => false,
        }
    }

    /// The work of the `set_volume` command: the gain at that position along the control's travel.
    pub(super) fn set_volume(&mut self, travel: f64) {
        if let Some(volume) = Volume::new(volume_gain(travel)) {
            self.volume = volume;
        }
    }

    /// The work of the `set_volume_decibels` command.
    pub(super) fn set_volume_decibels(&mut self, decibels: f64) {
        // Held inside the control's range before it is wrapped, so a typed number well past the
        // top gives the maximum rather than being ignored.
        let gain = clamped(gain_of(decibels), 0.0, Volume::LOUDEST);
        if let Some(volume) = Volume::new(gain) {
            self.volume = volume;
        }
    }

    /// The work of the `set_reverb_decibels` command: the reverb level from dB, its room size kept.
    pub(super) fn set_reverb_decibels(&mut self, decibels: f64) {
        let size = self.reverb.size.get();
        self.set_reverb_at(gain_of(decibels), size);
    }

    /// The work of the `set_reverb_width` command.
    pub(super) fn set_reverb_width(&mut self, width: f64) {
        self.reverb = self.reverb.with_width(width);
    }

    /// The work of the `set_chorus` command: the chorus setting at that place in the engine's
    /// list. A place beyond the three changes nothing, which is `CAP.UI.PERFORMANCE.INSTRUMENT`'s
    /// rule for a setting named that does not exist.
    pub(super) fn set_chorus(&mut self, which: usize) {
        if let Some(setting) = ChorusMode::ALL.get(which) {
            self.chorus = *setting;
        }
    }

    /// The work of the `set_spread` command.
    pub(super) fn set_spread(&mut self, amount: f64) {
        self.spread = Spread::nearest(amount);
    }

    /// The work of the `switch_the_pitch_wheel` command.
    pub(super) const fn switch_the_pitch_wheel(&mut self, on: bool) {
        self.performance.bend_on = on;
    }

    /// The work of the `point_the_mod_wheel` command. A place beyond the three changes nothing,
    /// which is `CAP.UI.PERFORMANCE.SETTINGS`' rule for a setting named that does not exist.
    pub(super) fn point_the_mod_wheel(&mut self, which: usize, on: bool) {
        if let Some(destination) = ModDestination::ALL.get(which) {
            self.performance = instrument::point_the_mod_wheel(&self.performance, *destination, on);
        }
    }

    /// The work of the `set_glide` command.
    pub(super) fn set_glide(&mut self, which: usize) {
        self.glide = instrument::set_glide(self.glide, which);
    }

    /// The work of the `set_glide_time` command.
    pub(super) fn set_glide_time(&mut self, which: usize) {
        self.glide = instrument::set_glide_time(self.glide, which);
    }

    /// The work of the two reverb commands.
    ///
    /// The level is held on 0.1 dB, the step its reading shows, so the number read off the dial is
    /// the setting, as `ST.SCREEN.04` criterion 2 asks of every reading.
    fn set_reverb_at(&mut self, amount: f64, size: f64) {
        let level = if amount.is_finite() && amount > 0.0 {
            gain_of(on_the_reading(decibels_of(amount), 10.0))
        } else if amount.is_nan() {
            0.0
        } else {
            amount
        };
        // The width is the reverb's third setting and has its own command, so it is kept.
        self.reverb = ReverbSettings::nearest(level, size).with_width(self.reverb.width.get());
    }

    /// The work of the `set_transpose` command.
    pub(super) fn set_transpose(&mut self, value: f64) {
        self.patch_mut().transpose = Transpose::nearest(value);
    }

    /// The work of the `set_osc_key_sync` command.
    pub(super) fn set_osc_key_sync(&mut self, restarts: bool) {
        self.patch_mut().osc_key_sync = restarts;
    }

    /// The work of the `set_performance` command.
    ///
    /// An index beyond the four leaves everything as it was, which is
    /// `CAP.UI.PERFORMANCE.INSTRUMENT`'s rule for a setting named that does not exist.
    pub(super) fn move_performance(&mut self, part: usize, value: f64) {
        if let Some(named) = instrument::PerformPart::ALL.get(part) {
            self.performance = instrument::set_performance(&self.performance, *named, value);
        }
    }

    /// The work of the `set_tuning_in_hertz` command.
    fn tune_in_hertz(&mut self, hertz: f64) {
        self.performance = instrument::tune_to_hertz(&self.performance, hertz);
    }

    /// The work of the `set_polyphony` command.
    ///
    /// An index beyond the list leaves the setting as it was, which is
    /// `CAP.UI.PERFORMANCE.INSTRUMENT`'s rule for a setting named that does not exist.
    pub(super) fn choose_polyphony(&mut self, which: usize) {
        if let Some(count) = Polyphony::CHOICES.get(which)
            && let Some(chosen) = Polyphony::new(*count)
        {
            self.polyphony = chosen;
        }
    }
}

/// A gain's position along the Volume control's travel, from 0 at silence to 1 at the maximum.
///
/// The travel is not the gain. The gain runs from silence to eight times unity. Spread evenly,
/// every useful setting (the opening setting at unity, which changes nothing, and the 1.24 below
/// which nothing can clip) would sit in the first sixth of the control, and the rest would be
/// settings nobody wants. A square-root travel puts unity at about 0.35 of the travel and gives
/// the quiet end room, which is where a player works.
///
/// It is a curve rather than dB because dB have no place for silence, and silence is a setting
/// this control must reach.
fn volume_travel(gain: f64) -> f64 {
    (gain / Volume::LOUDEST).clamp(0.0, 1.0).sqrt()
}

/// The gain at a position along that travel: the exact inverse of [`volume_travel`].
///
/// Exactly reversible, which a test asserts, because a control whose position does not survive a
/// round trip drifts every time the page redraws.
fn volume_gain(travel: f64) -> f64 {
    let travel = travel.clamp(0.0, 1.0);
    travel * travel * Volume::LOUDEST
}

/// The master volume as the control's reading shows it.
///
/// In dB, as a musician reads it.
///
/// Silence is −∞ dB, and it is a setting this control must reach. It reads `−∞ dB`, as a DAW
/// fader does at the bottom, and typed back it is silence (`Dials.volumeTyped`). This is why the
/// control's travel is a curve rather than dB, as [`volume_travel`] explains: a reading can show
/// −∞ dB as text, but a travel in dB would have no position for silence.
fn volume_reads(gain: f64) -> String {
    if gain <= 0.0 {
        return "−∞ dB".to_owned();
    }
    format!("{:+.1} dB", decibels_of(gain))
}

/// How many hundredths of full width make it: the reverb width and the spread read and are typed
/// as percentages.
const PERCENT: f64 = 100.0;

/// The reverb width as its dial shows it: `mono` at 0, otherwise a percentage of full width.
fn reverb_width_reads(width: f64) -> String {
    if width <= 0.0 {
        return "mono".to_owned();
    }
    format!("{:.0}%", width * PERCENT)
}

/// What a chorus setting does, for its button's hover text: how far and how fast the delay is
/// swept.
fn chorus_explains(setting: ChorusMode) -> String {
    if setting.changes_nothing() {
        return "Chorus off".to_owned();
    }
    let (_, depth) = setting.centre_and_depth();
    format!(
        "Chorus {}: delay swept by ±{:.1} ms at {} Hz",
        setting.name(),
        depth * 1000.0,
        setting.sweep_rate()
    )
}

/// The reverb level as the Reverb level dial shows it.
///
/// The wet gain in dB below its maximum, which is what the setting is: the engine multiplies the
/// reverb's output by it (`CMP.ENGINE.REVERB`). 0 reads `off`, since dB have no number for it.
/// Written in one place, as the volume reading is.
fn reverb_reads(amount: f64) -> String {
    if amount <= 0.0 {
        return "off".to_owned();
    }
    format!("{:.1} dB", decibels_of(amount))
}

/// The spread as its dial shows it: a percentage of the widest, or `off`.
fn spread_reads(spread: Spread) -> String {
    if spread.changes_nothing() {
        return "off".to_owned();
    }
    format!("{:.0}%", spread.get() * PERCENT)
}
