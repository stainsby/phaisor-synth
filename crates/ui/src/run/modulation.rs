//! The patch's own modulation on the Instrument pane: the LFO and the pitch envelope.
//! `CAP.UI.PERFORMANCE.INSTRUMENT`.

use phaisor_engine::lfo::AmpModSensitivity;
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use serde::Serialize;
use tauri::State;

use super::opening::opening_patch;
use super::said::Refusal;
use super::{GRAPH_HEIGHT, GRAPH_WIDTH, Held, Setting, View, change};
use crate::envelope::Part;
use crate::instrument;
use crate::instrument::{LfoPart, PITCH_ENVELOPE_RESTING, PITCH_ENVELOPE_TOP, pitch_envelope_at};

#[cfg(test)]
mod tests;

/// The LFO, as the Instrument panel shows it.
///
/// Every bound the group needs comes from here or from the constants, which name the waveforms:
/// the page carries no copy of the maxima, the waveform names or their number.
#[derive(Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent fact the page reads by name, not a state machine"
)]
pub(super) struct LfoView {
    /// The five dials, in the order the group shows them ([`LfoPart::ALL`]): Rate, Delay, Pitch
    /// (pitch modulation depth), Pitch sens, Level (amplitude modulation depth).
    pub(super) dials: Vec<LfoDialView>,
    /// Which of the six waveforms it uses, as its index in the engine's list, which the constants
    /// send as `lfo_shapes`.
    pub(super) shape: usize,
    /// Whether Key sync is on.
    pub(super) sync: bool,
    /// Whether the Pitch dial currently does nothing, because Pitch sens is at 0. Stated here so
    /// the rule about what modulates the pitch has one definition; the page greys the dial out.
    pub(super) pitch_idle: bool,
    /// Whether the Pitch sens dial currently does nothing, because Pitch is at 0.
    pub(super) sensitivity_idle: bool,
    /// Whether the LFO's Level is at 0, which makes every operator's LFO depth dial inactive: the
    /// mirror of `amp_idle`.
    pub(super) level_idle: bool,
    /// Whether the LFO's Level currently does nothing, because no operator in the patch has an
    /// amplitude modulation sensitivity above 0. That sensitivity is each operator's LFO depth
    /// dial, not in this group.
    pub(super) amp_idle: bool,
}

/// One of the LFO's five dials.
#[derive(Serialize)]
pub(super) struct LfoDialView {
    /// Where the setting stands.
    pub(super) setting: u8,
    /// The most it can be.
    pub(super) top: u8,
    /// Where a double-click returns it: the opening patch's setting.
    pub(super) opens_at: u8,
}

/// The patch's pitch envelope, as the Pitch envelope group shows it.
#[derive(Serialize)]
pub(super) struct PitchEnvelopeView {
    /// The eight dials, in the DX7's order: the four rates, then the four levels.
    pub(super) dials: Vec<PitchEnvelopeDialView>,
    /// The maximum of any of the eight.
    pub(super) top: u8,
    /// The level at which the pitch is not shifted, which is the middle of a level dial's travel
    /// rather than an end.
    pub(super) resting: u8,
    /// Whether the operators share this one envelope (All Ops on), or each has its own and these
    /// are the selected operator's.
    pub(super) all_ops: bool,
    /// The envelope as a line, drawn here as the operator's envelope and the waveform are, so the
    /// page holds no second definition of the shape.
    pub(super) drawing: String,
}

/// One of the pitch envelope's eight dials.
#[derive(Serialize)]
pub(super) struct PitchEnvelopeDialView {
    /// Where the setting stands.
    pub(super) setting: u8,
    /// Where a double-click returns it: the opening patch's setting, which is the flat envelope.
    pub(super) opens_at: u8,
}

/// Move one of the LFO's five dials.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_lfo(part: usize, value: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.move_lfo(part, value);
    })
}

/// Choose which of the six waveforms the LFO uses.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_lfo_shape(which: usize, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.choose_lfo_shape(which);
    })
}

/// Set the LFO's Key sync: on, the LFO restarts at the first note of a phrase; off, it runs free.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_lfo_sync(restarts: bool, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_lfo_restarts(restarts);
    })
}

/// Move one of the eight pitch envelope settings: the shared envelope's, or the selected
/// operator's own.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_pitch_envelope(
    part: usize,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.move_pitch_envelope(part, value);
    })
}

/// Give every operator its own pitch envelope, or have them share one: the Pitch envelope group's
/// All Ops switch.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[tauri::command]
pub(super) fn set_pitch_envelope_all_ops(on: bool, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_pitch_envelope_all_ops(on);
    })
}

impl Setting {
    /// The pitch envelope the Pitch envelope group shows: the one the operators share, or the
    /// selected operator's own.
    pub(super) fn pitch_envelope_view(&self) -> PitchEnvelopeView {
        let in_hand = self.pitch_envelope_in_hand();
        let opens = opening_patch().pitch_envelope;
        PitchEnvelopeView {
            dials: Part::ALL
                .iter()
                .map(|&part| PitchEnvelopeDialView {
                    setting: pitch_envelope_at(in_hand, part),
                    opens_at: pitch_envelope_at(opens, part),
                })
                .collect(),
            top: PITCH_ENVELOPE_TOP,
            resting: PITCH_ENVELOPE_RESTING,
            all_ops: self.patch().own_pitch_envelopes.is_none(),
            drawing: crate::instrument::draw_pitch_envelope(in_hand, GRAPH_WIDTH, GRAPH_HEIGHT),
        }
    }

    /// The LFO as the Instrument panel shows it.
    ///
    /// Which dials are inactive is worked out here, not on the page: three of the five can be
    /// turned to no effect depending on what else is set, and the rule for each is the engine's.
    pub(super) fn lfo_view(&self) -> LfoView {
        let lfo = self.patch().lfo;
        // Read from the opening patch, not from `Lfo::STILL`: the opening patch carries the pitch
        // modulation sensitivity that lets the Pitch dial do anything.
        let opens = opening_patch().lfo;
        let anything_follows_it = self.any_amp_mod_sensitivity();
        LfoView {
            dials: LfoPart::ALL
                .iter()
                .map(|part| LfoDialView {
                    setting: part.at(lfo),
                    top: part.top(),
                    opens_at: part.at(opens),
                })
                .collect(),
            shape: usize::from(u8::from(lfo.waveform)),
            sync: lfo.key_sync,
            level_idle: LfoPart::AmpDepth.at(lfo) == 0,
            pitch_idle: LfoPart::PitchSensitivity.at(lfo) == 0,
            sensitivity_idle: LfoPart::PitchDepth.at(lfo) == 0,
            amp_idle: !anything_follows_it,
        }
    }

    /// Whether any operator in use has an amplitude modulation sensitivity above 0.
    ///
    /// An operator not present does not count, as nothing it does reaches the output. The LFO's
    /// Level dial and the mod wheel's LFO Level destination are both greyed out by it.
    pub(super) fn any_amp_mod_sensitivity(&self) -> bool {
        self.present().any(|op| {
            self.patch().operators[op.index()].amp_mod_sensitivity != AmpModSensitivity::NONE
        })
    }

    /// The work of the `set_lfo` command.
    pub(super) fn move_lfo(&mut self, part: usize, value: f64) {
        if let Some(part) = LfoPart::ALL.get(part) {
            self.patch_mut().lfo = instrument::set_lfo(self.patch().lfo, *part, value);
        }
    }

    /// The work of the `set_lfo_shape` command.
    pub(super) fn choose_lfo_shape(&mut self, which: usize) {
        self.patch_mut().lfo = instrument::set_shape(self.patch().lfo, which);
    }

    /// The work of the `set_lfo_sync` command.
    pub(super) fn set_lfo_restarts(&mut self, restarts: bool) {
        self.patch_mut().lfo = instrument::set_sync(self.patch().lfo, restarts);
    }

    /// The work of the `set_pitch_envelope` command.
    pub(super) fn move_pitch_envelope(&mut self, part: usize, value: f64) {
        let Some(part) = Part::ALL.get(part) else {
            return;
        };
        let picking = self.picking();
        let hand = self.selected.index();
        match &mut self.patch_mut().own_pitch_envelopes {
            None => {
                self.patch_mut().pitch_envelope =
                    instrument::set_pitch_envelope_part(self.patch().pitch_envelope, *part, value);
            }
            // Each operator has its own: every selected operator takes the edited one's, as the
            // Waveform and Envelope groups share across a selection.
            Some(own) => {
                let moved = instrument::set_pitch_envelope_part(own[hand], *part, value);
                for op in picking {
                    own[op.index()] = moved;
                }
            }
        }
    }

    /// The pitch envelope the Pitch envelope group shows and edits: the one the operators share, or
    /// the selected operator's own.
    fn pitch_envelope_in_hand(&self) -> PitchEnvelope {
        self.patch()
            .own_pitch_envelopes
            .map_or(self.patch().pitch_envelope, |own| {
                own[self.selected.index()]
            })
    }

    /// The work of the `set_pitch_envelope_all_ops` command: the Pitch envelope group's All Ops
    /// switch.
    ///
    /// On, every operator takes the selected operator's envelope, which becomes the shared one.
    /// Off, each operator keeps what it was playing: a ratio operator takes the shared envelope as
    /// its own, and a fixed-frequency operator takes a flat one, because the shared envelope never
    /// moved it and its own would. Nothing sounds different at the moment the switch is turned off.
    pub(super) fn set_pitch_envelope_all_ops(&mut self, on: bool) {
        match (on, self.patch().own_pitch_envelopes) {
            (true, Some(own)) => {
                self.patch_mut().pitch_envelope = own[self.selected.index()];
                self.patch_mut().own_pitch_envelopes = None;
            }
            (false, None) => {
                let shared = self.patch().pitch_envelope;
                self.patch_mut().own_pitch_envelopes = Some(std::array::from_fn(|which| {
                    if self.patch().operators[which].tuning.ratio().is_some() {
                        shared
                    } else {
                        PitchEnvelope::FLAT
                    }
                }));
            }
            _ => {}
        }
    }
}
