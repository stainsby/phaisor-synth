//! One voice prepared for one block: everything that does not change within the block, computed
//! once, and the per-moment values the graph needs, filled a chunk at a time.

use core::ops::RangeInclusive;

use super::glide::PreparedGlide;
use super::{FULL_LEVEL, Level, Voice};
use crate::graph::{CHUNK, Divisor, OPERATORS, OperatorLevels, OperatorParams, PreparedAlgorithm};
use crate::lfo::pitch_envelope::{PitchEnvelope, PreparedPitchEnvelope};
use crate::lfo::{self, LfoClock, LfoState, PreparedLfo, Vibrato};
use crate::op::{Key, ModulationIndex, Moment, PreparedEnvelope};

/// One voice, prepared for one block.
///
/// Finding where an envelope or pitch envelope has reached at a moment needs each segment's
/// duration, which depends on the envelope, the key and the key-release time, none of which
/// changes within a block, so it is worked out here once rather than at every value. The same holds
/// for the LFO's settings, for which operators can be heard, and for the glide's pieces.
pub(super) struct PreparedVoice<'v, 'a> {
    voice: &'v Voice<'a>,
    /// The block's first moment.
    from: Moment,
    /// The global LFO's clock in the note's time.
    clock: LfoClock,
    lfo: PreparedLfo,
    /// The LFO's pitch modulation for this note, with the part that depends only on when the note
    /// began worked out for the block.
    ///
    /// Built afresh for every block, so a note with an LFO delay works out the climb's integral
    /// again in every block from the climb on. Measured on 2026-12-05 on an AMD Ryzen 9 5950X,
    /// optimised, at the worst case (the fastest rate, the longest delay, a sine): 20 µs a block,
    /// against 421 µs for a one-carrier voice's 512-sample block at the default setting.
    vibrato: Vibrato,
    /// Each operator's envelope, with the operator's level already in it, as on the DX7: a slow
    /// attack below full level climbs the same path as one at full level and stops sooner.
    envelopes: [PreparedEnvelope; OPERATORS],
    /// Each operator's velocity sensitivity and keyboard level scaling, as one gain on its whole
    /// output. The DX7 adds the two into one level before its envelope reads it; both are
    /// exponentials of its level steps, so here they multiply. Exactly 1 with neither, so such an
    /// operator is unchanged to the bit.
    velocity_gain: [f64; OPERATORS],
    /// Each operator's position on the DX7's level scale, which LFO amplitude modulation needs
    /// because the DX7 subtracts a fraction of an operator's doublings rather than of its
    /// decibels.
    scale_offset: [f64; OPERATORS],
    /// The moment from which each operator is silent for good, where LFO amplitude modulation
    /// cannot lift it; `None` otherwise.
    silent_from: [Option<f64>; OPERATORS],
    /// The operators that can change a sample, or carry feedback state.
    working: [bool; OPERATORS],
    pitch_envelope: PreparedPitchEnvelope,
    /// Where each operator's own pitch row comes from, where the patch gives each operator its own
    /// pitch envelope.
    own_pitch: Option<[OwnPitch; OPERATORS]>,
    /// The glide and the instrument-wide pitch offset, with their pieces walked across the block's
    /// values.
    glide: PreparedGlide,
    /// The algorithm with this block's settings.
    pub(super) algorithm: PreparedAlgorithm<'a>,
}

impl<'v, 'a> PreparedVoice<'v, 'a> {
    /// `voice` prepared for a block starting at `from`, with the global LFO's clock at `lfo_from`,
    /// whose values lie within `reach` seconds of `from`, either side.
    pub(super) fn new(
        voice: &'v Voice<'a>,
        from: Moment,
        lfo_from: LfoClock,
        reach: RangeInclusive<f64>,
    ) -> Self {
        let clock = lfo_from.in_note_time(from);
        // Rate scaling and keyboard level scaling follow the key played, not the frequency an
        // operator sounds at, so a fixed-frequency operator is still scaled by the key, as on the
        // DX7.
        let key = Key::nearest_to(voice.pitch);
        let velocity_gain = voice
            .operators
            .map(|own| own.velocity.gain_at(voice.velocity) * own.level_scaling.gain_at(key));
        let written: [f64; OPERATORS] =
            core::array::from_fn(|which| voice.operators[which].level.get() * velocity_gain[which]);
        let envelopes: [PreparedEnvelope; OPERATORS] = core::array::from_fn(|which| {
            PreparedEnvelope::with_output_level(
                &voice.operators[which].envelope.played_at(key),
                voice.released,
                written[which],
            )
        });
        let lfo = PreparedLfo::with_controls(&voice.lfo, voice.lfo_control);
        // An operator's envelope may say when it goes silent for good. LFO amplitude modulation
        // acts on top of the envelope, so the answer holds only where it is exactly zero for this
        // operator: the LFO at rest, or no amplitude modulation sensitivity.
        let at_the_start = lfo.state_at(from, clock);
        let silent_from: [Option<f64>; OPERATORS] = core::array::from_fn(|which| {
            let attenuation =
                lfo.amp_attenuation(at_the_start, voice.operators[which].amp_mod_sensitivity);
            if attenuation == 0.0 {
                envelopes[which].silent_from()
            } else {
                None
            }
        });
        // An operator at zero level gets no offset rather than an infinite one: a silent operator
        // cannot be made quieter.
        let scale_offset = written.map(|written| {
            if written > 0.0 {
                lfo::SCALE_OFFSET + written.log2()
            } else {
                lfo::SCALE_OFFSET
            }
        });
        let working = working(voice);
        let operators = voice.operators.map(|own| OperatorParams {
            shape: own.shape,
            tuning: own.tuning,
            start: own.start,
            feedback: own.feedback,
        });
        // From the Level settings alone, never from the level at each moment, for the reason
        // `Divisor` gives. `FULL_LEVEL` stays outside it, and full Level is the top of the Level
        // dial, so a single carrier anywhere on the dial is summed undivided.
        let divisor = Divisor::of(
            &voice.algorithm,
            &voice.operators.map(|own| own.level.get()),
            Level::LOUDEST.get(),
        );
        Self {
            voice,
            from,
            clock,
            vibrato: lfo.vibrato(clock),
            lfo,
            envelopes,
            velocity_gain,
            scale_offset,
            silent_from,
            working,
            pitch_envelope: PreparedPitchEnvelope::of(&voice.pitch_envelope, voice.released),
            own_pitch: voice
                .own_pitch_envelopes
                .map(|written| own_pitch(&written, voice.released, working)),
            glide: PreparedGlide::new(voice.glide, *reach.start(), *reach.end()),
            algorithm: PreparedAlgorithm::new(
                &voice.algorithm,
                operators,
                voice.pitch,
                divisor,
                working,
            ),
        }
    }

    /// Whether the voice must be evaluated one moment at a time.
    ///
    /// A long feedback loop reads, in the operator it returns into, what the tapped operator
    /// recorded a grid step earlier, which does not exist yet if the first operator's whole chunk
    /// is computed first. Two of the thirty-two DX7 algorithms have one.
    pub(super) fn needs_one_moment_at_a_time(&self) -> bool {
        self.voice.algorithm.long_loop().is_some()
    }

    /// The LFO's state at each moment: a property of the instrument at a moment, which every
    /// operator reads.
    pub(super) fn lfo_states(&self, moments: &[Moment], states: &mut [LfoState]) {
        for (state, &at) in states.iter_mut().zip(moments) {
            *state = self.lfo.state_at(at, self.clock);
        }
    }

    /// Operator `which`'s levels at each moment of a chunk.
    ///
    /// The envelope scales an operator as a carrier, as a modulator and in its own feedback, so a
    /// note's timbre evolves rather than only its level, and feedback weakens as the note decays.
    /// LFO amplitude modulation acts on the same value, so tremolo on a modulator changes the
    /// timbre too.
    pub(super) fn fill_levels(
        &self,
        which: usize,
        moments: &[Moment],
        lfo_states: &[LfoState],
        levels: &mut OperatorLevels,
    ) {
        let own = &self.voice.operators[which];
        let count = moments.len();
        // Silent for good from the chunk's first moment, and so, since moments increase, across the
        // whole chunk: zero, without consulting the envelope, which lets the graph skip the
        // operator. A chunk in which it falls silent is computed as usual.
        if self.silent_from[which].is_some_and(|silent| moments[0].get() >= silent) {
            levels.level[..count].fill(0.0);
            levels.amount[..count].fill(ModulationIndex::NONE);
            levels.feedback[..count].fill(ModulationIndex::NONE);
            return;
        }
        // Not computed, but its rows are still read: the carrier sum and its modulated operators
        // weight its output, which is zero, by them, and a long loop tapped from it takes its
        // feedback amount from here. Filled with the block's settings, so that each of those reads
        // is what the patch sets rather than what a previous voice left in the rows.
        if !self.working[which] {
            levels.level[..count].fill(own.level.get() * FULL_LEVEL);
            levels.amount[..count].fill(own.amount);
            levels.feedback[..count].fill(own.feedback);
            return;
        }
        for (slot, (&at, &state)) in moments.iter().zip(lfo_states).enumerate() {
            let amp_attenuation = self.lfo.amp_attenuation(state, own.amp_mod_sensitivity);
            let gain = self.envelopes[which].modulated_level_at(
                at,
                self.scale_offset[which],
                amp_attenuation,
            ) * self.velocity_gain[which];
            levels.level[slot] = own.level.get() * FULL_LEVEL * gain;
            // The gain is finite and not negative, so the products are valid indices for every
            // index short of `f64::MAX`; there the setting itself is kept.
            levels.amount[slot] =
                ModulationIndex::new(own.amount.get() * gain).unwrap_or(own.amount);
            levels.feedback[slot] =
                ModulationIndex::new(own.feedback.get() * gain).unwrap_or(own.feedback);
        }
    }

    /// The pitch modulation at each moment of a chunk, as phase offsets per hertz: the shared row
    /// every key-tracking operator receives, and, where the patch gives each operator its own pitch
    /// envelope, each operator's row.
    ///
    /// The LFO, the pitch envelope and portamento each reach the phase as an integral of frequency
    /// ratio, in seconds, so they add; the integral of a frequency changed by both the LFO and the
    /// pitch envelope is their sum only to first order, which their small sizes make exact enough.
    /// Reasoned, not measured. The terms are added in a fixed order, which keeps a patch whose
    /// operators share one pitch envelope bit for bit what it was without per-operator envelopes.
    pub(super) fn fill_pitch(
        &self,
        moments: &[Moment],
        shared: &mut [f64],
        own_rows: &mut [[f64; CHUNK]; OPERATORS],
    ) {
        let voice = self.voice;
        for (offset, &at) in shared.iter_mut().zip(moments) {
            let since = at.get() - self.from.get();
            *offset = if self.own_pitch.is_none() {
                self.vibrato.phase_offset_per_hz(at)
                    + voice.lfo_phase_offset
                    + self.pitch_envelope.phase_offset_per_hz(at)
                    + self.glide.phase_offset_at(since)
            } else {
                self.vibrato.phase_offset_per_hz(at)
                    + voice.lfo_phase_offset
                    + self.glide.phase_offset_at(since)
            };
        }
        let Some(own) = &self.own_pitch else {
            return;
        };
        let count = moments.len();
        for (which, source) in own.iter().enumerate() {
            match source {
                OwnPitch::SameAs(earlier) => {
                    let (before, here) = own_rows.split_at_mut(which);
                    here[0][..count].copy_from_slice(&before[*earlier][..count]);
                }
                OwnPitch::Own(its) => {
                    for (offset, &at) in own_rows[which].iter_mut().zip(moments) {
                        *offset = its.phase_offset_per_hz(at);
                    }
                }
                OwnPitch::Still => own_rows[which][..count].fill(0.0),
            }
        }
    }

    /// Whether the patch gives each operator its own pitch envelope.
    pub(super) const fn has_own_pitch_envelopes(&self) -> bool {
        self.own_pitch.is_some()
    }
}

/// Where an operator's own pitch row comes from in a block.
#[derive(Debug, Clone, Copy)]
enum OwnPitch {
    /// Zero: the operator is not computed, or its own pitch envelope is flat.
    Still,
    /// Its own pitch envelope.
    Own(PreparedPitchEnvelope),
    /// The row of an earlier operator with the same pitch envelope, which is filled first.
    SameAs(usize),
}

/// Where each operator's own pitch row comes from, decided once for the block: an operator with
/// the same envelope as an earlier one copies its row rather than computing it again.
fn own_pitch(
    written: &[PitchEnvelope; OPERATORS],
    released: Option<Moment>,
    working: [bool; OPERATORS],
) -> [OwnPitch; OPERATORS] {
    let prepared = written.map(|envelope| {
        (!envelope.moves_nothing()).then(|| PreparedPitchEnvelope::of(&envelope, released))
    });
    core::array::from_fn(|which| match prepared[which] {
        Some(its) if working[which] => (0..which)
            .find(|&earlier| {
                working[earlier]
                    && prepared[earlier].is_some()
                    && written[earlier] == written[which]
            })
            .map_or(OwnPitch::Own(its), OwnPitch::SameAs),
        _ => OwnPitch::Still,
    })
}

/// Which operators must be computed: those that can change a sample, and those that carry feedback
/// state.
///
/// An operator that is not a carrier and modulates nothing heard cannot alter the output, and every
/// algorithm holds six operators whether a patch uses them or not: computing all six for a patch
/// that uses two cost two and a half times as much, measured on 2026-08-15. What travels decides
/// it, not the routing alone ([`crate::graph::Algorithm::reaching`]).
///
/// An operator with feedback is computed even when it cannot be heard, because its history carries
/// from one moment to the next and connecting it later would find a history that never happened;
/// so are its modulators, since a history computed without them is wrong too. Neither changes a
/// sample: everything kept this way modulates only operators that cannot be heard.
fn working(voice: &Voice<'_>) -> [bool; OPERATORS] {
    let carries = voice.operators.map(|own| own.amount.get() != 0.0);
    let adds = voice.operators.map(|own| own.level.get() > 0.0);
    let has_feedback = voice.operators.map(|own| own.feedback.get() != 0.0);
    let reaching = voice.algorithm.reaching(carries, adds);
    let feeding_a_loop = voice.algorithm.feeding(carries, has_feedback);
    core::array::from_fn(|which| reaching[which] || has_feedback[which] || feeding_a_loop[which])
}
