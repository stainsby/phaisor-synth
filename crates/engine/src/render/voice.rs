//! What the renderer is told about one voice for one block.

use super::{Level, PitchGlide};
use crate::graph::{Algorithm, OPERATORS, Operator};
use crate::lfo::pitch_envelope::PitchEnvelope;
use crate::lfo::{AmpModSensitivity, ControlDepth, Lfo, LfoClock, PreparedLfo};
use crate::op::{
    Envelope, Frequency, FrequencyRatio, LevelScaling, ModulationIndex, Moment, Tuning, Velocity,
    VelocitySensitivity,
};
use crate::wave::{Phase, Waveform};

/// One operator's settings within a voice.
#[derive(Debug, Clone, Copy)]
pub struct VoiceOperator<'a> {
    /// Its prepared waveform.
    pub shape: &'a Waveform,
    /// Whether its frequency follows the key or is fixed.
    pub tuning: Tuning,
    /// Its starting phase.
    pub start: Phase,
    /// Its modulation index, applied to every operator it modulates.
    pub amount: ModulationIndex,
    /// Its feedback amount; zero for an operator without feedback.
    pub feedback: ModulationIndex,
    /// Its output level as a carrier.
    pub level: Level,
    /// Its velocity sensitivity.
    ///
    /// It scales the operator's whole output, so on a modulator it changes the timbre rather than
    /// only the level. At [`VelocitySensitivity::NONE`] the level is the same at every velocity.
    pub velocity: VelocitySensitivity,
    /// Its keyboard level scaling, which like velocity scales the whole output. At
    /// [`LevelScaling::NONE`] the level is the same at every key.
    pub level_scaling: LevelScaling,
    /// Its envelope generator.
    pub envelope: Envelope,
    /// Its amplitude modulation sensitivity: how much LFO amplitude modulation reaches it. At
    /// [`AmpModSensitivity::NONE`] it is unaffected, to the bit.
    pub amp_mod_sensitivity: AmpModSensitivity,
}

impl<'a> VoiceOperator<'a> {
    /// An operator at the note's frequency that is not heard and modulates nothing: zero level,
    /// zero modulation index, and an envelope held at full level while the key is down.
    #[must_use]
    pub const fn silent(shape: &'a Waveform, start: Phase) -> Self {
        Self {
            shape,
            tuning: Tuning::from_ratio(FrequencyRatio::ONE),
            start,
            amount: ModulationIndex::NONE,
            feedback: ModulationIndex::NONE,
            level: Level::SILENT,
            velocity: VelocitySensitivity::NONE,
            level_scaling: LevelScaling::NONE,
            envelope: Envelope::HELD,
            amp_mod_sensitivity: AmpModSensitivity::NONE,
        }
    }
}

/// A voice: six operators routed by an algorithm, the note, and the instrument-wide modulation that
/// reaches it.
#[derive(Debug, Clone, Copy)]
pub struct Voice<'a> {
    /// Which operators modulate which, and which are carriers.
    pub algorithm: Algorithm,
    /// Every operator's settings.
    pub operators: [VoiceOperator<'a>; OPERATORS],
    /// The note's frequency.
    pub pitch: Frequency,
    /// The note-on velocity. It acts only through each operator's velocity sensitivity, never on
    /// the note's level as a whole, which no DX7 does either.
    pub velocity: Velocity,
    /// The key-release time, measured from the note's onset, or `None` while the key is held.
    pub released: Option<Moment>,
    /// The patch's LFO settings. The LFO itself is global, one for the instrument; see
    /// [`crate::lfo`]. At [`Lfo::STILL`] nothing changes by a bit.
    pub lfo: Lfo,
    /// LFO depth from the performance controls, applied at once whatever the patch's LFO delay; the
    /// larger of it and the patch's own depth is used. At [`ControlDepth::NONE`] nothing changes
    /// by a bit.
    pub lfo_control: ControlDepth,
    /// The phase offset, in seconds, that LFO pitch modulation owes every operator for changes of
    /// [`Self::lfo_control`] and [`Self::lfo`] before this block.
    ///
    /// LFO pitch modulation reaches the phase as its integral since the note began, computed at
    /// the depth and rate now in force, so a change of either rescales the whole integral at the
    /// block boundary and the phase jumps. The caller adds [`lfo_phase_offset_change`] here at each
    /// change and carries the sum from block to block, so the phase continues from where it was.
    /// Zero while neither has changed during the note.
    pub lfo_phase_offset: f64,
    /// The pitch envelope the operators share (the DX7's arrangement). It does not move a
    /// fixed-frequency operator, as on the DX7. At [`PitchEnvelope::FLAT`] nothing changes by a
    /// bit. Not read while [`Self::own_pitch_envelopes`] is given.
    pub pitch_envelope: PitchEnvelope,
    /// One pitch envelope per operator, where the patch gives each its own; `None` where they share
    /// [`Self::pitch_envelope`]. An operator's own envelope moves it even at a fixed frequency.
    pub own_pitch_envelopes: Option<[PitchEnvelope; OPERATORS]>,
    /// The note's portamento and the instrument-wide pitch offset. At [`PitchGlide::STILL`] nothing
    /// changes by a bit.
    pub glide: PitchGlide,
}

impl<'a> Voice<'a> {
    /// One carrier alone, the rest silent: the simplest voice, and what an empty algorithm sounds
    /// like.
    ///
    /// Every envelope holds full level while the key is down and stops at once on release, so a
    /// caller with no interest in envelopes gets a plain tone that sounds while the key is down.
    /// The velocity is the highest, at which a patch plays at exactly the levels it sets, and the
    /// LFO, the pitch envelope and portamento are at rest.
    #[must_use]
    pub const fn single(shape: &'a Waveform, pitch: Frequency, start: Phase, level: Level) -> Self {
        let silent = VoiceOperator::silent(shape, start);
        let mut operators = [silent; OPERATORS];
        operators[0] = VoiceOperator { level, ..silent };
        Self {
            algorithm: Algorithm::empty(),
            operators,
            pitch,
            velocity: Velocity::MAX,
            released: None,
            lfo: Lfo::STILL,
            lfo_control: ControlDepth::NONE,
            lfo_phase_offset: 0.0,
            pitch_envelope: PitchEnvelope::FLAT,
            own_pitch_envelopes: None,
            glide: PitchGlide::STILL,
        }
    }

    /// One carrier and one modulator: operator 2 modulating operator 1.
    #[must_use]
    pub fn carrier_and_modulator(
        carrier: &'a Waveform,
        pitch: Frequency,
        start: Phase,
        level: Level,
        modulator: &'a Waveform,
        modulator_ratio: FrequencyRatio,
        amount: ModulationIndex,
    ) -> Self {
        let mut voice = Self::single(carrier, pitch, start, level);
        voice.operators[1] = VoiceOperator {
            tuning: Tuning::from_ratio(modulator_ratio),
            amount,
            ..VoiceOperator::silent(modulator, start)
        };
        let [first, second, ..] = Operator::ALL;
        // One connection between two operators of an otherwise empty algorithm cannot close a
        // loop, so this always connects.
        voice.algorithm = voice
            .algorithm
            .connect(second, first)
            .unwrap_or(voice.algorithm);
        voice
    }
}

/// Everything LFO pitch modulation is computed from for one block: the patch's LFO settings, the
/// controls' depth, and the LFO's clock at the block's first moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoInForce {
    /// The patch's LFO settings.
    pub lfo: Lfo,
    /// The depth the performance controls reach.
    pub controls: ControlDepth,
    /// The LFO's clock at the block's first moment, as [`super::Renderer::render`] is given it.
    pub lfo_from: LfoClock,
}

/// The phase offset, in seconds, that a change of LFO settings owes every operator from this block
/// on: where LFO pitch modulation had brought the phase under the settings before, less where the
/// settings now in force would put it, both at the block's first moment `from`.
///
/// The caller adds this to [`Voice::lfo_phase_offset`] whenever the controls' depth or the patch's
/// LFO settings change, and the phase then continues rather than jumping. Each side carries its own
/// clock, because a change of key sync moves where the LFO's clock starts. Exactly zero where the
/// two are the same.
///
/// implements: CAP.ENGINE.RENDER.BLOCK
/// uses: CAP.ENGINE.LFO.PITCH
#[must_use]
pub fn lfo_phase_offset_change(was: LfoInForce, now: LfoInForce, from: Moment) -> f64 {
    if was == now {
        return 0.0;
    }
    let offset = |side: LfoInForce| {
        PreparedLfo::with_controls(&side.lfo, side.controls)
            .phase_offset_per_hz(from, side.lfo_from.in_note_time(from))
    };
    offset(was) - offset(now)
}
