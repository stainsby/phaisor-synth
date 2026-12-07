//! The patch as the audio thread holds it, and the engine's voice for one note in one block.

use phaisor_engine::graph::{Algorithm, OPERATORS};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{AmpModSensitivity, Lfo, LfoClock};
use phaisor_engine::op::{
    Envelope, Frequency, Key, LevelScaling, ModulationIndex, Moment, Tuning, Velocity,
    VelocitySensitivity,
};
use phaisor_engine::render::{Level, PitchGlide, SampleRate, Voice, VoiceOperator};
use phaisor_engine::wave::{Phase, Waveform, prepare_oriented};

use crate::convert::position_to_f64;
use crate::perform::{Applied, Performance};
use crate::sound::{Sound, SoundOperator};

/// One operator as the audio thread holds it: its waveform prepared, and the rest of its
/// parameters ready to hand to the renderer.
///
/// Preparing a waveform is the expensive part and is done when the patch changes, never per
/// sample. Nothing here allocates: a prepared shape is five numbers and a phase.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PreparedOperator {
    shape: Waveform,
    tuning: Tuning,
    start: Phase,
    amount: ModulationIndex,
    feedback: ModulationIndex,
    level: Level,
    velocity: VelocitySensitivity,
    level_scaling: LevelScaling,
    amp_mod_sensitivity: AmpModSensitivity,
    pub(super) envelope: Envelope,
}

impl PreparedOperator {
    /// Prepares one operator: its waveform built from its shape and the two switches, and every
    /// other setting carried as it is.
    fn of(operator: SoundOperator) -> Self {
        let SoundOperator {
            controls,
            orientation,
            tuning,
            start,
            amount,
            feedback,
            level,
            velocity,
            level_scaling,
            amp_mod_sensitivity,
            envelope,
        } = operator;
        Self {
            shape: prepare_oriented(controls, orientation),
            tuning,
            start,
            amount,
            feedback,
            level,
            velocity,
            level_scaling,
            amp_mod_sensitivity,
            envelope,
        }
    }
}

/// The patch as the audio thread holds it, with the instrument's performance control settings,
/// which are crossfaded with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PreparedSound {
    pub(super) operators: [PreparedOperator; OPERATORS],
    pub(super) algorithm: Algorithm,
    /// The patch's LFO settings. At rest it changes no sample.
    pub(super) lfo: Lfo,
    /// The pitch envelope. Flat, it changes no sample.
    pitch_envelope: PitchEnvelope,
    /// Each operator's own pitch envelope, where the patch gives each its own; `None` where they
    /// share the one above.
    own_pitch_envelopes: Option<[PitchEnvelope; OPERATORS]>,
    /// The transpose multiplier applied to the note before any operator applies its own tuning.
    ///
    /// Computed once per patch rather than once per note, like every other prepared value here, so
    /// a note-on does not call `exp2` for it. 1 means no transpose.
    pitch_factor: f64,
    /// Oscillator key sync: whether every operator restarts at phase zero at each note-on.
    osc_key_sync: bool,
    /// The performance control settings: the instrument's, so the same on both splits
    /// ([`super::Player::change_sounds`]).
    ///
    /// Held here, so a change of them is crossfaded over the same short ramp as a change of
    /// waveform. Less differs between the two halves of that crossfade than the settings suggest.
    /// For an operator that tracks the key, pitch bend and master tuning arrive as the block's
    /// pitch ramp ([`Acting::glide`]), which both halves share, so they render it alike. What
    /// differs is the frequency master tuning gives a fixed-frequency operator, and the LFO depth
    /// the mod wheel reaches. Whether either needs the crossfade has not been measured.
    pub(super) performance: Performance,
}

impl PreparedSound {
    /// Prepares a patch and its performance control settings for the audio thread.
    ///
    /// Preparing six waveforms is the expensive part of a change, and it happens here, once per
    /// change, rather than per sample. It runs on the stack and allocates nothing.
    ///
    /// Both the patch and each operator are taken apart field by field, with no `..`, so that a
    /// setting added to either does not compile until it is either carried here or named as read
    /// elsewhere. A setting copied into nothing would otherwise compile and be silently unheard.
    pub(super) fn of(sound: &Sound) -> Self {
        let Sound {
            operators,
            algorithm,
            lfo,
            pitch_envelope,
            own_pitch_envelopes,
            transpose,
            osc_key_sync,
            performance,
            // The player's own settings, which the player reads when the patch changes
            // (`Player::change_sounds`), not the prepared patch.
            reverb: _,
            volume: _,
            quality: _,
            polyphony: _,
            chorus: _,
            spread: _,
            glide: _,
            split_point: _,
            cutoff: _,
        } = *sound;
        Self {
            operators: operators.map(PreparedOperator::of),
            algorithm,
            lfo,
            pitch_envelope,
            own_pitch_envelopes,
            pitch_factor: (f64::from(transpose.get()) / 12.0).exp2(),
            osc_key_sync,
            performance,
        }
    }

    /// A note's pitch with the patch's transpose applied: the pitch a voice is given, and so the
    /// pitch the renderer recovers the key from for rate scaling.
    ///
    /// Every pitch given here is a key's ([`crate::notes::frequency_of`]), and a [`Transpose`] moves
    /// it at most two octaves either way, so the result is always a valid frequency and the
    /// fallback to the untransposed pitch is never taken. It is there so that a note-on, which is
    /// handled on the audio thread, has no step that can panic.
    ///
    /// [`Transpose`]: phaisor_engine::op::Transpose
    fn shifted(&self, pitch: Frequency) -> Frequency {
        Frequency::new(pitch.get() * self.pitch_factor).unwrap_or(pitch)
    }

    /// The key a note at this pitch sounds at, its transpose applied: the key the renderer
    /// recovers from the voice's pitch and scales the envelopes by.
    pub(super) fn key_sounded(&self, pitch: Frequency) -> Key {
        Key::nearest_to(self.shifted(pitch))
    }

    /// With oscillator key sync off, how long the instrument had been producing sound when a note
    /// began, in seconds; 0 with oscillator key sync on.
    ///
    /// Measured on the same clock the free-running LFO uses, the stream itself, so "free running"
    /// means the same thing for both settings.
    pub(super) fn ran_on_for(&self, began_at: u64, rate: SampleRate) -> f64 {
        if self.osc_key_sync {
            0.0
        } else {
            position_to_f64(began_at) / rate.get()
        }
    }

    /// The global LFO's elapsed times at this stream position, for a note of the phrase whose LFO
    /// restart was at `restarted_at`.
    ///
    /// The LFO belongs to the instrument, not to the note, as on the DX7: every note sounding at
    /// once reads the same LFO phase at the same moment, and a note added to a chord already
    /// sounding joins the LFO where it is.
    ///
    /// Its two clocks start at different points. The LFO delay starts at the first note of the
    /// phrase, whatever the patch sets. The LFO phase restarts there too only with Key sync on;
    /// with it off, the LFO runs freely from when the instrument began producing sound.
    pub(super) fn lfo_clock_at(&self, at: u64, restarted_at: u64, rate: SampleRate) -> LfoClock {
        let seconds = |samples: u64| position_to_f64(samples) / rate.get();
        let waiting = seconds(at.saturating_sub(restarted_at));
        LfoClock {
            delay: waiting,
            phase: if self.lfo.key_sync {
                waiting
            } else {
                seconds(at)
            },
        }
    }

    /// Assembles the voice for one note.
    ///
    /// `released` is the note-off time, measured from the note's start, or `None` while it is
    /// still held. The renderer evaluates each operator's envelope at every sample, so this is all
    /// a released note needs.
    pub(super) fn voice(
        &self,
        pitch: Frequency,
        velocity: Velocity,
        released: Option<Moment>,
        ran_on_for: f64,
        acting: Acting,
    ) -> Voice<'_> {
        // Transpose is applied to the note, once, before any operator is described. That is what
        // makes a fixed-frequency operator ignore it, since a fixed-frequency operator never reads
        // the note, as on the DX7; asserted by
        // `an_operator_at_a_fixed_pitch_does_not_move_with_the_sound`.
        let pitch = self.shifted(pitch);
        // Pitch bend, master tuning and glide are not applied to the pitch here. They reach the
        // engine as a phase offset (`acting.glide`), computed afresh at every sample, because a
        // factor applied to a whole block steps the pitch at the block boundary. An operator that
        // tracks the key is moved by all three. A fixed-frequency operator never reads the note,
        // so pitch bend and glide cannot reach it (`the_wheel_leaves_a_fixed_part_alone`,
        // `ST.PLAY.13`'s sixth criterion); master tuning reaches it anyway, by moving the fixed
        // frequency itself below, because tuning the instrument must move all of it.
        Voice {
            algorithm: self.algorithm,
            velocity,
            operators: std::array::from_fn(|which| {
                let operator = &self.operators[which];
                let tuning = tuned(operator.tuning, acting.applied.fixed_factor);
                VoiceOperator {
                    shape: &operator.shape,
                    tuning,
                    start: started(operator, tuning, pitch, ran_on_for, acting),
                    amount: operator.amount,
                    feedback: operator.feedback,
                    // Velocity acts through the operator's velocity sensitivity, the only route
                    // the DX7 has. An operator with velocity sensitivity 0 sounds the same at any
                    // velocity.
                    level: operator.level,
                    velocity: operator.velocity,
                    level_scaling: operator.level_scaling,
                    amp_mod_sensitivity: operator.amp_mod_sensitivity,
                    // The engine floors every envelope segment itself (`CMP.ENGINE.OP`), so the
                    // release is not floored again here.
                    envelope: operator.envelope,
                }
            }),
            pitch,
            released,
            // The patch's LFO, and the depth the mod wheel opens it to, which applies at once
            // whatever the patch's LFO delay. Where the wheel is at 0, or assigned to neither LFO
            // destination, the wheel's depth is zero and the patch's LFO is unchanged bit for bit.
            lfo: self.lfo,
            lfo_control: acting.applied.lfo_control,
            lfo_phase_offset: acting.carry.lfo,
            pitch_envelope: self.pitch_envelope,
            own_pitch_envelopes: self.own_pitch_envelopes,
            glide: acting.glide,
        }
    }
}

/// Everything acting on one note's pitch for one block: the performance controls, its glide, and
/// the phase corrections owed for having been rendered under factors that have since changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Acting {
    /// The effect of the performance controls on every note in this block.
    pub(super) applied: Applied,
    /// The phase corrections this note is owed.
    pub(super) carry: Carry,
    /// This note's glide offset, and the phase offset it already owes.
    ///
    /// Not a pitch multiplier. A multiplier computed once a block holds the pitch for the whole
    /// block and steps it at the block boundary, and a phase computed as frequency times time then
    /// jumps at that boundary by the step times the note's whole duration, which is audible as
    /// crackling. The glide reaches the engine as a phase offset, computed afresh at every sample.
    pub(super) glide: PitchGlide,
}

/// The phase corrections one note is owed, in seconds, for having been rendered under a pitch
/// factor that has since changed.
///
/// A fixed-frequency operator's pitch is multiplied by master tuning for a whole block, and its
/// phase is its frequency times the note's elapsed time. Multiply the frequency by a new factor and
/// the phase jumps by the difference times the note's whole duration: one second into a note at
/// 440 Hz, a change of a twentieth of a semitone jumps it by a quarter of a cycle, a click. So the
/// correction owed is counted: master tuning's running total of how far it has stretched or
/// compressed time ([`super::Player`]'s tuning clock), against which each note records where it
/// started. The difference, less what the current factor already accounts for, is added to the
/// operator's start phase, which keeps the phase continuous while the frequency changes.
///
/// An operator that tracks the key owes nothing here: pitch bend, master tuning and glide reach it
/// as a phase offset computed at every sample.
///
/// Exactly 0 while nothing is moving: each total grows by the factor minus one, which is exactly
/// 0 there, so no note carries a correction and no bit of any sample changes.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Carry {
    /// For a fixed-frequency operator.
    pub(super) fixed: f64,
    /// For the LFO's pitch modulation, which reaches every operator it modulates alike.
    pub(super) lfo: f64,
}

/// One operator's tuning with master tuning applied.
///
/// Only a fixed-frequency operator is changed here; an operator that tracks the key is tuned
/// through the note. At concert pitch the factor is exactly 1 and this returns its input
/// unchanged.
fn tuned(tuning: Tuning, factor: f64) -> Tuning {
    #[expect(
        clippy::float_cmp,
        reason = "exactly 1 is concert pitch, where the tuning must come back to the bit"
    )]
    if factor == 1.0 {
        return tuning;
    }
    match tuning {
        Tuning::Fixed { at, detune } => {
            Frequency::new(at.get() * factor).map_or(tuning, |at| Tuning::Fixed { at, detune })
        }
        Tuning::Ratio { .. } => tuning,
    }
}

/// One operator's start phase for this note in this block.
///
/// Two corrections, both added to the operator's start phase, and both 0 unless something asks
/// for them:
///
/// - Oscillator key sync off: `ran_on_for` advances the operator by however far it would have run
///   while the instrument was already producing sound. 0 with oscillator key sync on, where every
///   note starts at phase zero, where every prepared waveform is exactly zero, so a note begins
///   without a step. A note played at the instant the stream began is advanced by nothing and is
///   identical to one with key sync on.
///
///   It is advanced at the note's written pitch, never at the pitch pitch bend or glide currently
///   moves it to. The advance belongs to the time before note-on. Computed at the moved pitch, it
///   would change every block, and since it is multiplied by the instrument's running time, a
///   pitch change of a few hertz after a second becomes a phase jump of several whole cycles: a
///   click at every block boundary while the pitch moves.
/// - The correction owed to a fixed-frequency operator for master tuning, the subject of
///   [`Carry`].
///
/// Both use the operator's pitch at rest, its current pitch divided by the factor now applied to
/// it, which is exact: the factor is what multiplied it.
///
/// A pitch that cannot be computed leaves the operator at its written start phase, the answer
/// every unusable value gets on this path.
fn started(
    operator: &PreparedOperator,
    tuning: Tuning,
    note: Frequency,
    ran_on_for: f64,
    acting: Acting,
) -> Phase {
    let (owed, factor) = match tuning {
        Tuning::Fixed { .. } => (acting.carry.fixed, acting.applied.fixed_factor),
        // Nothing multiplies a key-tracking operator's pitch for a whole block, so nothing is
        // owed. What remains is the key sync advance, and the factor is 1.
        Tuning::Ratio { .. } => (0.0, 1.0),
    };
    // Exactly 0 is the case with nothing to add, where the phase must stay to the bit.
    if ran_on_for == 0.0 && owed == 0.0 {
        return operator.start;
    }
    let Some(pitch) = tuning.sounding_at(note) else {
        return operator.start;
    };
    let at_rest = if factor.is_finite() && factor > 0.0 {
        pitch.get() / factor
    } else {
        pitch.get()
    };
    // Two separate products rather than one, so that with nothing moving the pitch the factor is
    // 1, `at_rest` is the sounding pitch itself, and the expression gives the bits it gives
    // without the second term. Factoring the two into one multiplication is the same arithmetic
    // with different rounding.
    let turned = operator.start.get() + at_rest * ran_on_for + at_rest * owed;
    if !turned.is_finite() {
        return operator.start;
    }
    Phase::new(turned.rem_euclid(1.0)).unwrap_or(operator.start)
}
