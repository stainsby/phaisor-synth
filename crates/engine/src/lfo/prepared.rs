//! The LFO with everything that does not depend on the moment computed once per block, and its
//! state at a moment.

use super::dx7::{
    AMP_MOD_CURVE_DIVISOR, AMP_MOD_CURVE_OFFSET, AMP_MOD_CURVE_SHIFT_UP, AMP_MOD_CURVE_SLOPE,
    AMP_MOD_LEVEL_SHIFT_DOWN, AMP_MOD_SENSITIVITY, DELAY_HALF, DELAY_UNITS_PER_SECOND, LEAD,
    OCTAVES_DIVISOR, OTHERWISE_STARTS_AT, PITCH_SENSITIVITY, RESTARTS_AT,
};
use super::settings::{AmpModSensitivity, ControlDepth, Lfo, LfoDelay, LfoWaveform};
use super::vibrato::Vibrato;
use crate::op::Moment;

/// The delay's two linear segments, computed once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ramp {
    /// How long the delay fraction stays at zero, in seconds.
    pub(super) waits: f64,
    /// How long it then takes to reach 1, in seconds.
    pub(super) climbs: f64,
}

impl Ramp {
    /// No delay: full modulation from the first sample.
    const AT_ONCE: Self = Self {
        waits: 0.0,
        climbs: 0.0,
    };

    /// The two segments for a Delay setting.
    ///
    /// The DX7's arithmetic, in seconds. It counts a 32-bit number up by one increment until the
    /// top bit is set, reporting zero throughout, and then by a second, smaller increment until the
    /// counter overflows, reporting how far it has got. So the modulation waits and then fades in,
    /// and the two increments come from the setting by the bit arithmetic below.
    ///
    /// A setting of 0 is not the end of this range: the DX7 treats it specially as no delay, which
    /// is why it is a separate case.
    pub(super) fn of(delay: LfoDelay) -> Self {
        if delay == LfoDelay::NONE {
            return Self::AT_ONCE;
        }
        let from_the_top = u32::from(LfoDelay::LONGEST.get() - delay.get());
        let first = (16 + (from_the_top & 15)) << (1 + (from_the_top >> 4));
        let second = (first & 0xff80).max(0x80);
        Self {
            waits: DELAY_HALF / (DELAY_UNITS_PER_SECOND * f64::from(first)),
            climbs: DELAY_HALF / (DELAY_UNITS_PER_SECOND * f64::from(second)),
        }
    }

    /// The delay fraction, from 0 to 1, at a time in seconds.
    pub(super) fn at(&self, seconds: f64) -> f64 {
        if seconds <= self.waits {
            // With no delay both segments are zero, so only a time of zero or less lands here, and
            // the inner test reports full modulation for it, which is what no delay means.
            if self.climbs <= 0.0 { 1.0 } else { 0.0 }
        } else if seconds >= self.waits + self.climbs {
            1.0
        } else {
            (seconds - self.waits) / self.climbs
        }
    }
}

/// How long the global LFO's delay and phase have been running, in seconds.
///
/// The LFO belongs to the instrument, not to a voice, as on the DX7: one LFO gives the same value
/// to every sounding voice and restarts only when a key goes down with no other key held. A chord
/// is therefore modulated in step, and a note added to a chord joins the LFO at its current phase
/// instead of restarting it under the held notes.
///
/// This is one value for a whole block, not one per voice, so that a caller cannot give two voices
/// different LFO phases except by doing so explicitly in its own loop over them.
///
/// The delay and the phase restart at different moments, which is why this is two values. The
/// delay restarts at the first note of a phrase whatever the patch's settings. The phase restarts
/// there too only with Key sync on; with it off, the LFO runs freely from when the instrument
/// began producing sound.
///
/// Both fields are finite, and either may be negative. What the LFO reads is each field plus the
/// moment asked about, the time since that clock started, so a caller may express the clock
/// relative to any moment, as the renderer does relative to a block's first moment. The sum is zero
/// or more at every moment of a note the caller has started; the engine assumes no relation
/// between the two fields.
///
/// Both at zero is one note alone with the LFO starting at it. Every render made for comparison
/// with the reference renderer is this case, which is why that comparison cannot check any of
/// the above.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LfoClock {
    /// How long the delay has been running.
    pub delay: f64,
    /// How long the LFO phase has been running.
    pub phase: f64,
}

impl LfoClock {
    /// The start of the delay and of the LFO phase.
    ///
    /// Correct only for a block that starts at the beginning of a note. This gives the LFO's state
    /// when a block starts, so a caller rendering a sequence of blocks must advance it;
    /// [`LfoClock::alone`] does that for the ordinary case and is what almost every caller wants.
    /// Passing this for every block restarts the LFO at each block.
    pub const AT_THE_BEGINNING: Self = Self {
        delay: 0.0,
        phase: 0.0,
    };

    /// One note sounding alone, with the LFO started at its onset, for a block starting at `from`.
    ///
    /// Every render made for comparison with the reference is this case, as is anything rendering
    /// a sequence of blocks for a single note. The LFO and the note share a clock, so the LFO's
    /// state at a block's start is the block's start time.
    #[must_use]
    pub fn alone(from: Moment) -> Self {
        Self {
            delay: from.get(),
            phase: from.get(),
        }
    }

    /// This clock, which holds at the note's moment `from`, expressed in the note's own time: each
    /// field less `from`, so that the clock read at any moment of the note is that field plus the
    /// moment.
    #[must_use]
    pub fn in_note_time(self, from: Moment) -> Self {
        Self {
            delay: self.delay - from.get(),
            phase: self.phase - from.get(),
        }
    }

    /// The same, advanced by a time in seconds.
    pub(super) fn at(self, within: f64) -> Self {
        Self {
            delay: self.delay + within,
            phase: self.phase + within,
        }
    }
}

/// The LFO's state at one moment: its waveform value and the delay fraction.
///
/// Computed once per moment and then used for the pitch modulation and for each operator's
/// amplitude modulation, so that the waveform is not evaluated several times for the same moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoState {
    /// The waveform value, from 0 to 1.
    pub(super) value: f64,
    /// The waveform value amplitude modulation follows: the same, with each discontinuity crossed
    /// by a ramp over [`EDGE`] rather than between two samples. See [`LfoWaveform::crossed`].
    pub(super) amp_value: f64,
    /// The delay fraction, from 0 to 1.
    pub(super) delay_fraction: f64,
}

impl LfoState {
    /// The state of an LFO that modulates nothing.
    pub const STILL: Self = Self {
        value: 0.5,
        amp_value: 0.5,
        delay_fraction: 0.0,
    };
}

/// An LFO with everything independent of the moment already computed.
///
/// The same arrangement as the amplitude envelope's `PreparedEnvelope`, for the same reason: the
/// quantities that depend only on the patch and not on the moment are computed once per block,
/// where the caller computes everything else it can, rather than once per sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreparedLfo {
    /// The LFO frequency, in hertz.
    pub(super) frequency: f64,
    /// The phase when the LFO's clock starts, as a fraction of a cycle: at the first note of a
    /// phrase with Key sync on, at the instrument's start with it off.
    pub(super) starts_at: f64,
    /// The waveform.
    pub(super) waveform: LfoWaveform,
    /// The delay's two segments.
    pub(super) ramp: Ramp,
    /// The patch's pitch modulation depth, in octaves, at full delay fraction.
    pub(super) octaves: f64,
    /// The patch's amplitude modulation depth, on the DX7's internal scale.
    amp_depth: f64,
    /// The pitch modulation depth the controls reach, in octaves, which the delay does not hold
    /// back.
    pub(super) octaves_at_once: f64,
    /// The amplitude modulation depth the controls reach, on the DX7's internal scale, which the
    /// delay does not hold back.
    amp_depth_at_once: f64,
    /// The length of the amplitude ramp across a waveform discontinuity, in cycles: [`EDGE`] at
    /// this rate.
    edge: f64,
    /// Whether it modulates nothing.
    pub(super) still: bool,
}

/// The length of the ramp with which amplitude modulation crosses a discontinuity in the LFO
/// waveform, in seconds.
///
/// Without it, the square, the sawtooths and sample-and-hold step an operator's level between two
/// samples: a click at every discontinuity, heard as crackle at the LFO rate. At the highest
/// sensitivity and the greatest depth ([`PreparedLfo::amp_attenuation`]) the level changes by at
/// most 4.4625 ÷ e, 1.64, times its full value per unit of waveform value, and a discontinuity is
/// at most one unit. Over 3 ms at 44.1 kHz, the lowest sample rate the instrument runs at, that is
/// at most 0.0124 of full level between two samples, inside [`crate::op::CLICK_BOUND`], 0.0156.
/// `a_jumping_lfo_waveform_does_not_click_in_amplitude` asserts it. Pitch modulation is not ramped:
/// a discontinuity in pitch changes the rate at which the phase advances, not any sample value.
pub(crate) const EDGE: f64 = 0.003;

/// The longest a ramp may take, as a fraction of a cycle, so that the square's two ramps can never
/// meet. At the fastest rate [`EDGE`] is 0.153 of a cycle, so this never binds.
const LONGEST_EDGE: f64 = 0.25;

impl PreparedLfo {
    /// An LFO that modulates nothing, for a patch that does not use one.
    pub const STILL: Self = Self {
        frequency: 0.0,
        starts_at: OTHERWISE_STARTS_AT,
        waveform: LfoWaveform::Triangle,
        ramp: Ramp::AT_ONCE,
        octaves: 0.0,
        amp_depth: 0.0,
        octaves_at_once: 0.0,
        amp_depth_at_once: 0.0,
        edge: 0.0,
        still: true,
    };

    /// Compute everything about an LFO that does not depend on the moment.
    #[must_use]
    pub fn of(lfo: &Lfo) -> Self {
        Self::with_controls(lfo, ControlDepth::NONE)
    }

    /// The same, with depth from the performance controls, which applies at once whatever the
    /// patch's delay.
    ///
    /// At [`ControlDepth::NONE`] this is [`PreparedLfo::of`] bit for bit: the larger of the patch's
    /// own depth and zero is the patch's own depth.
    #[must_use]
    pub fn with_controls(lfo: &Lfo, controls: ControlDepth) -> Self {
        let sensitivity = PITCH_SENSITIVITY[usize::from(lfo.pitch_sensitivity.get())];
        let reaching = Lfo {
            pitch_depth: lfo.pitch_depth.max(controls.pitch),
            amp_depth: lfo.amp_depth.max(controls.amp),
            ..*lfo
        };
        if reaching.moves_nothing() {
            return Self::STILL;
        }
        Self {
            frequency: lfo.rate.cycles_per_second(),
            starts_at: if lfo.key_sync {
                RESTARTS_AT
            } else {
                OTHERWISE_STARTS_AT
            },
            waveform: lfo.waveform,
            ramp: Ramp::of(lfo.delay),
            octaves: lfo.pitch_depth.scaled() * sensitivity / OCTAVES_DIVISOR,
            amp_depth: lfo.amp_depth.scaled(),
            octaves_at_once: controls.pitch.scaled() * sensitivity / OCTAVES_DIVISOR,
            amp_depth_at_once: controls.amp.scaled(),
            edge: (EDGE * lfo.rate.cycles_per_second()).min(LONGEST_EDGE),
            still: false,
        }
    }

    /// Whether this modulates nothing, so a caller can skip the work.
    #[must_use]
    pub const fn moves_nothing(&self) -> bool {
        self.still
    }

    /// The pitch modulation depth in octaves at a delay fraction: the larger of the patch's depth
    /// times the fraction and the controls' depth, which the delay does not hold back.
    pub(super) fn pitch_depth_at(&self, delay_fraction: f64) -> f64 {
        (self.octaves * delay_fraction).max(self.octaves_at_once)
    }

    /// The LFO's state at a moment in a note.
    ///
    /// This is the closed form in full: an addition, a multiplication and a waveform evaluation.
    /// Nothing is carried from the last call, and moments may be asked for in any order.
    ///
    /// implements: CAP.ENGINE.LFO.STANDING
    #[must_use]
    pub fn state_at(&self, at: Moment, before: LfoClock) -> LfoState {
        if self.still {
            return LfoState::STILL;
        }
        let elapsed = before.at(at.get());
        let cycles = self.starts_at + self.frequency * (elapsed.phase + LEAD);
        LfoState {
            value: self.waveform.at(cycles),
            amp_value: self.waveform.crossed(cycles, self.edge),
            delay_fraction: self.ramp.at(elapsed.delay + LEAD),
        }
    }

    /// The LFO pitch modulation at a moment, in octaves, for every operator that tracks the key.
    ///
    /// This is the modulation itself, not how it is applied. Applying it to an operator as a
    /// multiplier on its frequency is wrong; [`PreparedLfo::phase_offset_per_hz`] is how it is
    /// applied, and says why.
    ///
    /// implements: CAP.ENGINE.LFO.PITCH
    #[must_use]
    pub fn octaves(&self, state: LfoState) -> f64 {
        if self.still {
            return 0.0;
        }
        // The DX7 measures the LFO value from the middle of its range, so the modulation is as far
        // below as above.
        self.pitch_depth_at(state.delay_fraction) * (2.0 * state.value - 1.0)
    }

    /// The LFO pitch modulation as a phase offset, per hertz of the frequency it modulates, in
    /// seconds.
    ///
    /// An oscillator's phase is its frequency integrated over time, so a frequency multiplied by
    /// the LFO's frequency ratio is a phase offset by the integral of that ratio less one. The
    /// engine already sums phase offsets, which is how one operator modulates another, and LFO
    /// pitch modulation takes the same path; the caller multiplies the result by the modulated
    /// operator's frequency. Applying the modulation as a multiplier on the frequency instead is
    /// wrong: the engine computes phase as frequency times time, which holds only while the
    /// frequency is constant. `docs/specifications/CMP.ENGINE.LFO.md` records how far wrong.
    ///
    /// The ratio is `2^(d·s)` for a depth of `d` octaves and a bipolar LFO value `s`, exact rather
    /// than linearised, so deep pitch modulation runs sharp on average, as it does on the DX7. The
    /// integral runs from the moment the note began, with the depth the delay had reached at each
    /// moment along the way; [`Vibrato`] says how. A caller asking for many moments of one note, as
    /// the renderer does for every sample of a block, makes the [`Vibrato`] once with
    /// [`PreparedLfo::vibrato`] and asks it, which gives the same result without repeating the part
    /// that depends only on when the note began.
    ///
    /// implements: CAP.ENGINE.LFO.PITCH
    #[must_use]
    pub fn phase_offset_per_hz(&self, at: Moment, before: LfoClock) -> f64 {
        self.vibrato(before).phase_offset_per_hz(at)
    }

    /// This LFO's pitch modulation for one note, whose LFO state when it began is `before`.
    #[must_use]
    pub fn vibrato(&self, before: LfoClock) -> Vibrato {
        Vibrato::new(*self, before)
    }

    /// The attenuation amplitude modulation applies to an operator at a moment, as a fraction of
    /// that operator's level on the DX7's level scale.
    ///
    /// This is the DX7's rule, and an unusual one, which is why it is a fraction rather than a
    /// number of decibels. The DX7 holds an operator's level as a count of doublings and subtracts
    /// a fixed fraction of that count, so the same setting attenuates a loud operator by more
    /// decibels than a quiet one. Its source calls the arithmetic untuned. It is reproduced rather
    /// than improved because every DX7 patch was voiced against it, and because the reference is
    /// what this instrument is measured against.
    ///
    /// At a sensitivity of 0 this is exactly zero, so an operator with no amplitude modulation
    /// sensitivity is untouched to the bit.
    ///
    /// implements: CAP.ENGINE.LFO.QUIETEN
    #[must_use]
    pub fn amp_attenuation(&self, state: LfoState, sensitivity: AmpModSensitivity) -> f64 {
        if self.still || sensitivity == AmpModSensitivity::NONE {
            return 0.0;
        }
        // Amplitude modulation runs in antiphase with pitch modulation: the DX7 measures the LFO
        // value from the top of the range rather than the bottom, so the level is lowest where
        // the pitch is highest. It uses the waveform with its discontinuities ramped, so the
        // square does not click.
        let extent = (self.amp_depth * state.delay_fraction).max(self.amp_depth_at_once)
            * (1.0 - state.amp_value)
            / 256.0;
        let reach = extent * AMP_MOD_SENSITIVITY[usize::from(sensitivity.get())];
        // The DX7's curve. The truncation to an integer is the DX7's and is kept: it is why a
        // sensitivity of 1 with the LFO at rest attenuates by a fraction of a decibel rather than
        // by exactly nothing.
        let curve = (reach / AMP_MOD_CURVE_DIVISOR * AMP_MOD_CURVE_SLOPE + AMP_MOD_CURVE_OFFSET)
            .exp()
            .floor();
        curve * AMP_MOD_CURVE_SHIFT_UP / AMP_MOD_LEVEL_SHIFT_DOWN
    }
}
