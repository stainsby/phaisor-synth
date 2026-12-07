//! The patch and the instrument settings, as the player takes them.
//!
//! A [`Sound`] is everything the audio thread needs to render: six operators and their algorithm,
//! the patch-wide settings, and the settings that belong to the instrument rather than to a patch
//! (volume, the effects, the performance controls, polyphony, glide, the split and note cutoff).
//! It is `Copy` and holds no pointer, so it crosses to the audio thread whole.
//!
//! [`Sound::of`] makes one from a patch and the [`InstrumentSettings`]. It is the only conversion
//! from a patch to what the player renders: the interface plays each split through it, and the
//! measuring tools measure what it gives.

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{AmpModSensitivity, Lfo};
use phaisor_engine::op::{
    Envelope, FrequencyRatio, Key, LevelScaling, ModulationIndex, Rate, RateScaling, Transpose,
    Tuning, Velocity, VelocitySensitivity,
};
use phaisor_engine::render::spread::Spread;
use phaisor_engine::render::{Level, Quality};
use phaisor_engine::reverb::ReverbSettings;
use phaisor_engine::wave::{Controls, MOST_LIKE_A_SINE, Orientation, Phase, Unit};
use phaisor_patch::{OperatorSetting, Patch};

use crate::notes::{Glide, Polyphony};
use crate::perform::Performance;

/// One operator's parameters, before its waveform is prepared.
///
/// The same parameters as [`OperatorSetting`], the operator a patch holds, which `From` converts
/// into this with each passed on as it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundOperator {
    /// The four waveform controls.
    pub controls: Controls,
    /// Whether the waveform is inverted, reversed, or both. Both off plays the waveform the four
    /// controls describe.
    pub orientation: Orientation,
    /// Its frequency: a ratio to the note (1 is the note itself, 2 an octave above), or fixed.
    pub tuning: Tuning,
    /// Its start phase.
    pub start: Phase,
    /// Its modulation output: how much of it reaches the phase of each operator it modulates.
    pub amount: ModulationIndex,
    /// Feedback: how much of its own output modulates its own phase. Zero for an operator without
    /// feedback.
    pub feedback: ModulationIndex,
    /// Its output level at maximum velocity.
    pub level: Level,
    /// Velocity sensitivity, from 0 to 7.
    ///
    /// At 0 the operator sounds the same at any velocity. This is the only route velocity takes:
    /// there is no velocity-to-level rule for the whole note.
    pub velocity: VelocitySensitivity,
    /// Keyboard level scaling. At [`LevelScaling::NONE`] the level is the same across the keyboard.
    pub level_scaling: LevelScaling,
    /// Amplitude modulation sensitivity. At [`AmpModSensitivity::NONE`] the LFO does not touch this
    /// operator, to the bit.
    pub amp_mod_sensitivity: AmpModSensitivity,
    /// Its envelope generator.
    pub envelope: Envelope,
}

impl SoundOperator {
    /// An operator with these controls and this envelope that contributes nothing: level 0, ratio
    /// 1, no modulation output, no feedback, and no response to velocity, the keyboard or the LFO.
    #[must_use]
    pub const fn silent(controls: Controls, envelope: Envelope) -> Self {
        Self {
            controls,
            orientation: Orientation::AS_IS,
            tuning: Tuning::from_ratio(FrequencyRatio::ONE),
            start: Phase::ZERO,
            amount: ModulationIndex::NONE,
            feedback: ModulationIndex::NONE,
            level: Level::SILENT,
            velocity: VelocitySensitivity::NONE,
            level_scaling: LevelScaling::NONE,
            amp_mod_sensitivity: AmpModSensitivity::NONE,
            envelope,
        }
    }
}

/// An operator as a patch holds it, as the player takes it.
///
/// Taken apart field by field, with no `..`, so that a setting added to [`OperatorSetting`] does
/// not compile here until it is passed on.
impl From<OperatorSetting> for SoundOperator {
    fn from(setting: OperatorSetting) -> Self {
        let OperatorSetting {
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
        } = setting;
        Self {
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
            // Played as drawn, with nothing adjusted on the way: the engine floors a segment set
            // faster than it can honour (`CMP.ENGINE.OP`), so the panel and the engine read the
            // same settings.
            envelope,
        }
    }
}

phaisor_engine::bounded! {
    /// The master volume, independent of the patch, as a gain relative to unity.
    pub struct Volume(f64) where |gain| (0.0..=Self::LOUDEST).contains(&gain);
}

impl Volume {
    /// Unity gain, the one setting that changes no sample.
    ///
    /// At unity the instrument is 24.9 dB quieter than the DX7, exactly the two headroom factors
    /// multiplied together. The engine gives a carrier at full level one seventh of full scale, so
    /// that a waveform whose peak may reach six times its nominal level cannot clip; and the player
    /// then applies 0.4 of that ([`crate::play`]'s headroom), so that sixteen notes at once cannot
    /// clip either. One seventh of 0.4 is 0.057, which is 24.9 dB down.
    ///
    /// Measured against the DX7 reference renderer on 2026-08-15 across twenty-four patches from
    /// four DX7 banks: its renderings peak between 0.60 and 7.75, and this instrument's between
    /// 0.076 and 0.254, a gap of 20 to 35 dB, median about 26.
    pub const UNITY: Self = Self(1.0);

    /// The maximum of this control.
    ///
    /// Eight is a choice. Above the opening value, six keys at maximum velocity exceed full scale
    /// on some of the patches in HOME, the instrument's read-only bank of presets, and the output
    /// peak limiter holds them at it; the range goes well past that because a single note, which is
    /// most playing, has headroom to spare.
    pub const LOUDEST: f64 = 8.0;

    /// The opening value, and the mark on the dial: unity, 0.0 dB.
    ///
    /// The mark is a safe line: six keys at maximum velocity stay within full scale on every one of
    /// HOME's patches, measured over nine six-key chords on each, the loudest at 0.91 of full scale
    /// (Bass, a spread chord from middle C), and asserted by
    /// `six_keys_at_the_opening_volume_stay_inside_the_range` in `CMP.TOOLING`'s tests. A player
    /// who wants it louder turns it up past the mark.
    pub const OPENS_AT: Self = Self::UNITY;
}

impl Default for Volume {
    fn default() -> Self {
        Self::OPENS_AT
    }
}

/// The curve of a note cutoff ramp.
///
/// The raised cosine is the one curve of the three with no corner at either end, which suits a
/// step-free cutoff. The default is linear, chosen by measurement; the figure it set is in this
/// component's tolerance table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReleaseCurve {
    /// Linear: the gain falls by the same amount every sample.
    ///
    /// It has a corner at both ends, but the corners are in the slope rather than in the signal,
    /// which is far smaller than a step.
    ///
    /// The default. Across the collection of 41 DX7 banks (1,312 patches) it and the raised cosine
    /// cannot be told apart (0.000021 of a note's own peak against 0.000029, and their order
    /// reversed between two runs of the same measurement), while the quarter circle is forty times
    /// worse than either, though still within the click bound. The tie-break is cost, and this is
    /// the cheapest: 1.6 µs per note cutoff against 4.8 µs.
    #[default]
    Straight,
    /// A quarter circle, falling steeply at first and arriving at zero with zero slope.
    ///
    /// This orientation and not the other. The same quarter circle the other way round starts flat
    /// and arrives at zero vertically, which puts a step of several percent of the note's level in
    /// the last sample. Both orientations step by the same amount; the difference is where. A step
    /// at the start of a ramp happens while the note is still sounding, and a step at its end
    /// happens into silence, which is harder to mask. That is why this component's cutoff bound is
    /// smaller than its click bound, and why this orientation is the one offered.
    ///
    /// Either way this curve needs a longer ramp than the other two, and it is given one rather
    /// than being allowed to click; see [`ReleaseCurve::steepest_step_over`].
    QuarterCircle,
    /// A raised cosine: zero slope at both ends, steepest in the middle.
    RaisedCosine,
}

impl ReleaseCurve {
    /// Every curve, in the order the screen offers them.
    pub const ALL: [Self; 3] = [Self::Straight, Self::QuarterCircle, Self::RaisedCosine];

    /// The curve at this index in the list, or the default for an index outside it.
    #[must_use]
    pub fn at(which: usize) -> Self {
        Self::ALL.get(which).copied().unwrap_or_default()
    }

    /// This curve's index in the list.
    #[must_use]
    pub const fn place(self) -> usize {
        match self {
            Self::Straight => 0,
            Self::QuarterCircle => 1,
            Self::RaisedCosine => 2,
        }
    }

    /// This curve's name on screen.
    ///
    /// The names a fade editor uses, not descriptions of the arithmetic. A curve that falls fast
    /// and arrives flat is what a fade editor calls logarithmic, and this one is a quarter circle;
    /// a curve flat at both ends and steepest in the middle is an S-curve, and this one is a raised
    /// cosine.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Straight => "Linear",
            Self::QuarterCircle => "Logarithmic",
            Self::RaisedCosine => "S-curve",
        }
    }

    /// The largest step this curve takes between consecutive samples, over a ramp of this many
    /// samples, as a fraction of the level the ramp started at.
    ///
    /// In closed form rather than searched for, because it is evaluated on the audio thread.
    /// `each_curves_steepest_step_is_the_one_it_actually_takes` asserts each against the curve
    /// itself:
    ///
    /// - Linear falls by the same amount every sample, so it is one over the sample count.
    /// - A raised cosine is steepest halfway, where its slope is `pi/2` times linear's.
    /// - A quarter circle is vertical at one end, and its step there is a square root of a small
    ///   number: over `n` samples the first is `sqrt(2/n - 1/n^2)`, which for a hundred samples is
    ///   a seventh of the level rather than a hundredth. That is why this curve is given a much
    ///   longer ramp than the other two when the threshold is set low.
    #[must_use]
    pub fn steepest_step_over(self, samples: f64) -> f64 {
        let samples = samples.max(1.0);
        match self {
            Self::Straight => 1.0 / samples,
            Self::RaisedCosine => std::f64::consts::FRAC_PI_2 / samples,
            Self::QuarterCircle => (2.0 / samples - 1.0 / (samples * samples)).max(0.0).sqrt(),
        }
    }

    /// The shortest ramp, in samples, over which this curve can take a level this far below the
    /// note's own peak to zero without a step larger than `bound`.
    ///
    /// The inverse of [`ReleaseCurve::steepest_step_over`]. Note endings are a constraint of this
    /// component rather than a setting: the player may choose the ramp length, and may not choose
    /// one that clicks.
    #[must_use]
    pub fn shortest_ramp_for(self, level: f64, bound: f64) -> f64 {
        if level <= 0.0 || bound <= 0.0 {
            return 1.0;
        }
        let ratio = level / bound;
        match self {
            Self::Straight => ratio,
            Self::RaisedCosine => std::f64::consts::FRAC_PI_2 * ratio,
            // From `sqrt(2/n) <= 1/ratio`, dropping the `1/n^2` term, which only makes this
            // slightly cautious.
            Self::QuarterCircle => 2.0 * ratio * ratio,
        }
    }

    /// The gain at this fraction of the ramp: 1 at the start, 0 at the end.
    ///
    /// Exactly 1 and exactly 0 at the two ends, for every curve, so that a ramp always begins at
    /// the note's current level and always arrives at silence rather than near it.
    #[must_use]
    pub fn gain_at(self, through: f64) -> f64 {
        let through = through.clamp(0.0, 1.0);
        match self {
            Self::Straight => 1.0 - through,
            // The circle through (0,1) and (1,0) centred on (1,1): steep at the start, flat at
            // the end. `through * (2 - through)` under the root is 0 at 0 and 1 at 1, so this is
            // exactly 1 and exactly 0 at the two ends.
            Self::QuarterCircle => 1.0 - (through * (2.0 - through)).max(0.0).sqrt(),
            Self::RaisedCosine => 0.5 * (1.0 + (std::f64::consts::PI * through).cos()),
        }
    }
}

/// Note cutoff: how a released note that has fallen inaudibly quiet is ended.
///
/// Two triggers, the threshold below the note's own peak and masking, which decide the same thing,
/// when to start a short ramp to zero, and differ only in what they measure the note against.
///
/// Two defaults apply in different places. This crate's default, [`Cutoff::OFF`] (`Default` and
/// [`Sound::default`]), has note cutoff off, so a [`Sound`] built here ends every note through its
/// own release. The interface opens a new instrument at [`Cutoff::OPENS_AT`]: on at 25 dB, with
/// masking on at 20 dB. See `CAP.IO.CUTOFF` in `CMP.IO`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cutoff {
    /// Whether a note ends once it has fallen [`Cutoff::threshold`] below its own peak.
    pub on: bool,
    /// The threshold below the note's own peak at which it is ended, in decibels.
    pub threshold: f64,
    /// Masking: whether a note also ends once it has fallen [`Cutoff::masking_threshold`] below
    /// the instrument's total output.
    ///
    /// A second trigger, never a replacement. The note ends at whichever threshold is reached
    /// first, because a rule against the total alone never ends a sustained note that dominates
    /// that total, the case the first trigger exists for.
    ///
    /// It does nothing unless [`Cutoff::on`] is on too. On its own this rule cannot end a note that
    /// is the only thing sounding, because such a note is the total it is judged against, so alone
    /// it does nothing through most playing, and a switch that can be turned on and does nothing
    /// misleads. The useful question is whether adding it to the first trigger helps, and that is
    /// still one press.
    pub mask: bool,
    /// The threshold below the instrument's total output at which a note is ended, in decibels.
    pub masking_threshold: f64,
    /// The ramp's length, in milliseconds.
    pub release: f64,
    /// The ramp's curve.
    pub curve: ReleaseCurve,
    /// The hold time, in milliseconds: how fast note cutoff's reading of a note's level may fall.
    ///
    /// The reading rises with the note at once and falls by no more than 60 dB per hold time. A
    /// note decaying more slowly than that is followed exactly. A note decaying faster is read as
    /// falling at that rate, and so is cut off later than its level alone would give; a dip is read
    /// the same way, so a brief one does not cut the note off.
    ///
    /// A note's level does not only fall. A patch with LFO amplitude modulation dips towards zero
    /// once every LFO cycle, and without a hold a note is ended in the first such dip: measured on
    /// the DX7 patch `CROSSING`, cut 0.27 s into a note that sounds for 3.2 s.
    ///
    /// A rate rather than a fixed wait, because a rate delays only a note falling faster than it:
    /// on `STRINGS 8` every setting up to half a second leaves the saving exactly as it was, where
    /// a fixed wait of the same length would take that saving from 0.284 s to 0.029 s. Both rules
    /// were built and measured against each other.
    ///
    /// 0 means the reading follows the note's level exactly, the rule without a hold, kept
    /// reachable so the two can be compared.
    pub hold: f64,
}

impl Default for Cutoff {
    fn default() -> Self {
        Self::OFF
    }
}

impl Cutoff {
    /// The threshold range, in decibels.
    ///
    /// Wider than any figure measured: 40 dB saves twelve times what 72 dB saves, so the useful
    /// settings are inside it, and the ends are there to hear where it stops being acceptable.
    ///
    /// At 10 dB, the bottom, a note is ended at about a third of its own peak, a note plainly cut
    /// short rather than a tail quietly removed, which is the purpose of the end of the range. At
    /// 30 dB it is ended at a thirtieth of its peak, quiet enough that the end of the range would
    /// sound like its middle.
    ///
    /// It is still not a click, and that is measured.
    /// `note_cutoff_adds_no_step_at_any_threshold_or_curve` sweeps from this bottom under every
    /// curve and at both ends of the ramp's range: the steepest case the player can set is a third
    /// of the note's peak taken to zero over 2 ms, a slope well within the click bound. What the
    /// player hears at this setting is the note stopping early, not the stop itself.
    pub const THRESHOLDS: std::ops::RangeInclusive<f64> = 10.0..=90.0;

    /// The hold time range, in milliseconds.
    ///
    /// 0 at the bottom so that the rule without a hold can still be selected and measured
    /// against; 2 s at the top because there the reading falls at most 30 dB per second, more
    /// slowly than almost any DX7 patch decays: at that setting nearly every cutoff is already set
    /// by the hold rather than by the note, and a longer hold would only delay them further.
    pub const HOLDS: std::ops::RangeInclusive<f64> = 0.0..=2000.0;

    /// How far note cutoff's reading of a note's level may fall over one hold time, in decibels.
    ///
    /// A reference rather than a bound. The hold time means "this rule accepts a fall of 60 dB no
    /// sooner than this", which turns one setting into a rate. 60 because decay times are
    /// conventionally given as the time to fall 60 dB. Public so that the Hold control's
    /// description states the figure the rule uses.
    pub const FALL_PER_HOLD: f64 = 60.0;

    /// The ramp length range, in milliseconds.
    ///
    /// 2 ms at the bottom because that is under the guard ramp every note ending already has, so
    /// nothing shorter could be heard as distinct; 50 ms at the top because a longer ramp gives
    /// back most of what note cutoff saves.
    pub const RELEASES: std::ops::RangeInclusive<f64> = 2.0..=50.0;

    /// Note cutoff off: this crate's default. Every note then ends through its own release.
    pub const OFF: Self = Self {
        on: false,
        threshold: 60.0,
        mask: false,
        masking_threshold: 60.0,
        release: 10.0,
        curve: ReleaseCurve::Straight,
        // Half a second, measured across the collection's 1,312 patches. At this setting
        // `STRINGS 8` keeps its whole saving (every setting up to here leaves a note decaying that
        // fast undelayed), and across 5,248 cases the number of endings that removed something
        // more than 20 dB above their own threshold falls from 108 to one, with 86% of the saving
        // retained. A residual remains: 7.8% of endings still remove something marginally above
        // their threshold, almost all on heavily modulated patches at the most aggressive
        // threshold.
        hold: 500.0,
    };

    /// The settings the interface opens a new instrument with: note cutoff on, threshold 25 dB,
    /// masking on at 20 dB. Hold, release and curve keep [`Cutoff::OFF`]'s values, at which they
    /// were measured.
    ///
    /// An instrument at these settings ends notes earlier than their own releases would; note
    /// cutoff switched off ends none early, which
    /// `turning_note_cutoff_on_changes_no_sample_before_it_fires` asserts.
    ///
    /// On `STRINGS 8` a released note is rendered for 0.186 s, against 0.546 s at 60 dB and
    /// 0.830 s with note cutoff off, and a rapid trill of it goes from nine notes sounding at once
    /// to three.
    pub const OPENS_AT: Self = Self {
        on: true,
        threshold: 25.0,
        mask: true,
        masking_threshold: 20.0,
        ..Self::OFF
    };

    /// Whether this leaves every note untouched.
    ///
    /// Where it does, none of the bookkeeping note cutoff needs is done either, so an instrument
    /// with it off pays nothing for it. Masking alone does nothing, for the reason given at
    /// [`Cutoff::mask`].
    #[must_use]
    pub const fn changes_nothing(self) -> bool {
        !self.on
    }

    /// Whether a note is also judged against the instrument's total output: both switches, not
    /// just the masking switch. See [`Cutoff::mask`].
    #[must_use]
    pub const fn masks(self) -> bool {
        self.on && self.mask
    }

    /// The same settings with each number clamped to its range.
    ///
    /// A non-finite value becomes the [`Cutoff::OFF`] value, the one answer that cannot carry a
    /// fault into the output.
    #[must_use]
    pub fn held_in_range(self) -> Self {
        let held = |value: f64, range: &std::ops::RangeInclusive<f64>, fallback: f64| {
            if value.is_finite() {
                value.clamp(*range.start(), *range.end())
            } else {
                fallback
            }
        };
        Self {
            threshold: held(self.threshold, &Self::THRESHOLDS, Self::OFF.threshold),
            masking_threshold: held(
                self.masking_threshold,
                &Self::THRESHOLDS,
                Self::OFF.masking_threshold,
            ),
            release: held(self.release, &Self::RELEASES, Self::OFF.release),
            hold: held(self.hold, &Self::HOLDS, Self::OFF.hold),
            ..self
        }
    }

    /// The threshold trigger's threshold as a linear gain relative to the note's own peak.
    #[must_use]
    pub fn below_its_own_peak(self) -> f64 {
        decibels_below(self.threshold)
    }

    /// The masking threshold as a linear gain relative to the instrument's total output.
    #[must_use]
    pub fn below_everything_sounding(self) -> f64 {
        decibels_below(self.masking_threshold)
    }
}

/// An attenuation in decibels as a linear gain: 20 dB down is 0.1.
fn decibels_below(decibels: f64) -> f64 {
    10.0_f64.powf(-decibels / 20.0)
}

/// The patch and the instrument settings: six operators and their algorithm, each operator with
/// its own envelope generator.
///
/// `CAP.IO.RUN` takes in "the engine settings the renderer needs", and the renderer needs a whole
/// algorithm.
///
/// The fields from [`Sound::reverb`] on belong to the instrument rather than to a patch: they
/// describe where and how the player is playing, so loading another patch leaves them as set, and
/// they are not written into a saved patch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sound {
    /// Each operator's parameters.
    pub operators: [SoundOperator; OPERATORS],
    /// The algorithm: which operators modulate which, and which are carriers.
    pub algorithm: Algorithm,
    /// The LFO settings: pitch and amplitude modulation for the whole patch. At [`Lfo::STILL`] it
    /// changes no sample.
    pub lfo: Lfo,
    /// The pitch envelope.
    ///
    /// One envelope for the patch, not one per operator, and a fixed-frequency operator is not
    /// affected by it, both as on the DX7. At [`PitchEnvelope::FLAT`] it changes no sample.
    pub pitch_envelope: PitchEnvelope,
    /// Each operator's own pitch envelope, where the patch gives each its own (All Ops off), or
    /// `None` where the operators share [`Self::pitch_envelope`].
    pub own_pitch_envelopes: Option<[PitchEnvelope; OPERATORS]>,
    /// Transpose.
    ///
    /// It shifts the note before any operator applies its own tuning, so a fixed-frequency operator
    /// is unaffected by it, as on the DX7.
    pub transpose: Transpose,
    /// Oscillator key sync (the screen label is Retrigger): whether every operator restarts at
    /// phase zero at each note-on.
    ///
    /// On makes every note of this patch identical; off lets the operators run freely between
    /// notes, so each note-on catches them at a different phase and no two notes are quite the
    /// same.
    pub osc_key_sync: bool,
    /// The reverb. An instrument setting; it opens off.
    pub reverb: ReverbSettings,
    /// The master volume. An instrument setting: loading another patch does not change it.
    pub volume: Volume,
    /// The oversampling setting. An instrument setting.
    pub quality: Quality,
    /// The performance control settings.
    ///
    /// Instrument settings: loading another patch must not retune the instrument (`ST.PLAY.11`'s
    /// fifth criterion). At [`Performance::OPENS_AT`], with every control at rest, no sample
    /// changes by a bit.
    pub performance: Performance,
    /// Polyphony. An instrument setting: how many notes a machine can render is a property of the
    /// machine, not of what is played (`ST.PLAY.12`).
    pub polyphony: Polyphony,
    /// The chorus. An instrument setting. Off, it changes no sample and the output is mono.
    pub chorus: ChorusMode,
    /// Keyboard spread: how far notes are panned across the stereo field by key. An instrument
    /// setting. Off, every note is centred and no right channel is made for it.
    pub spread: Spread,
    /// Glide. An instrument setting. At [`Glide::OFF`] every note starts at its own pitch.
    pub glide: Glide,
    /// The split point, or `None` where the keyboard is not split.
    ///
    /// Every key below it plays one patch and every key at or above it plays another. With no
    /// split the whole keyboard plays one patch, which is the opening state. `ST.PLAY.15`.
    pub split_point: Option<Key>,
    /// Note cutoff: how a released note that has fallen inaudibly quiet is ended early.
    ///
    /// An instrument setting: how much of a note's tail a machine can afford to render is a
    /// property of the machine. This crate's default, [`Cutoff::OFF`], changes no sample; the
    /// interface opens a new instrument at [`Cutoff::OPENS_AT`], with note cutoff on. See
    /// `CAP.IO.CUTOFF` in `CMP.IO`.
    pub cutoff: Cutoff,
}

/// The settings that belong to the instrument rather than to a patch: [`Sound`]'s fields from
/// [`Sound::reverb`] on, which [`Sound::of`] puts beside a patch. Each is described there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InstrumentSettings {
    /// The reverb: [`Sound::reverb`].
    pub reverb: ReverbSettings,
    /// The master volume: [`Sound::volume`].
    pub volume: Volume,
    /// The oversampling setting: [`Sound::quality`].
    pub quality: Quality,
    /// The performance control settings: [`Sound::performance`].
    pub performance: Performance,
    /// Polyphony: [`Sound::polyphony`].
    pub polyphony: Polyphony,
    /// The chorus: [`Sound::chorus`].
    pub chorus: ChorusMode,
    /// Keyboard spread: [`Sound::spread`].
    pub spread: Spread,
    /// Glide: [`Sound::glide`].
    pub glide: Glide,
    /// The split point: [`Sound::split_point`].
    pub split_point: Option<Key>,
    /// Note cutoff: [`Sound::cutoff`].
    pub cutoff: Cutoff,
}

impl Default for InstrumentSettings {
    /// Every instrument setting at the value that changes nothing, which is what
    /// [`Sound::default`] holds. The interface opens a new instrument at settings of its own.
    fn default() -> Self {
        Self {
            reverb: ReverbSettings::OFF,
            volume: Volume::OPENS_AT,
            quality: Quality::DEFAULT,
            performance: Performance::OPENS_AT,
            polyphony: Polyphony::OPENS_AT,
            chorus: ChorusMode::Off,
            spread: Spread::OFF,
            glide: Glide::OFF,
            split_point: None,
            cutoff: Cutoff::OFF,
        }
    }
}

impl Default for Sound {
    /// One carrier, no modulator, with an envelope, and every instrument setting at the value that
    /// changes nothing.
    ///
    /// Nothing is played that an interface drawing this patch would not show: a hidden modulator,
    /// which no control reaches and no drawing shows, put the output up to 77 dB away from the
    /// waveform on screen. A stated absence beats a hidden presence, and an algorithm the player
    /// can edit beats both.
    ///
    /// The player is not asked to choose an oversampling setting before hearing anything: the
    /// renderer's own default is used, which is what `CAP.ENGINE.RENDER.SETTINGS` is for.
    ///
    /// implements: CAP.IO.RUN
    /// uses: CAP.ENGINE.RENDER.SETTINGS
    fn default() -> Self {
        // Velocity sensitivity 2 of 7 on the carrier gives about 24 dB between minimum and maximum
        // velocity, an ordinary keyboard response rather than a dramatic one. There is no
        // whole-note velocity rule, so without it the opening patch would play at one level at any
        // velocity. On the carrier only: a modulator responding to velocity would change the
        // timbre of a new patch.
        let moderate = VelocitySensitivity::new(2).expect("two is one of the eight settings");
        let mut operators =
            [SoundOperator::silent(controls(0.5, [0.5; 3]), default_envelope()); OPERATORS];
        operators[0] = SoundOperator {
            // The most sine-like waveform the waveform layer can make, one constant in the engine
            // that the interface reads as well, so the opening patch and the interface's opening
            // waveform are the same.
            controls: {
                let [interior, first, second, third] = MOST_LIKE_A_SINE;
                controls(interior, [first, second, third])
            },
            // The DX7's full output level multiplied by the gain this velocity sensitivity gives
            // at maximum velocity, so the opening patch reaches the DX7's full level at the
            // hardest velocity: velocity sensitivity here only reduces level.
            level: Level::nearest(moderate.dx7_gain_at(Velocity::MAX)),
            velocity: moderate,
            ..operators[0]
        };
        let instrument = InstrumentSettings::default();
        Self {
            operators,
            // No connections, operator 1 the carrier. See `Algorithm::empty`.
            algorithm: Algorithm::empty(),
            // LFO modulation and a pitch envelope are something a player sets or an imported patch
            // carries, never an opening default.
            lfo: Lfo::STILL,
            pitch_envelope: PitchEnvelope::FLAT,
            own_pitch_envelopes: None,
            transpose: Transpose::NONE,
            // The DX7's initial value, which makes every note identical.
            osc_key_sync: true,
            reverb: instrument.reverb,
            volume: instrument.volume,
            quality: instrument.quality,
            performance: instrument.performance,
            polyphony: instrument.polyphony,
            chorus: instrument.chorus,
            spread: instrument.spread,
            glide: instrument.glide,
            split_point: instrument.split_point,
            cutoff: instrument.cutoff,
        }
    }
}

impl Sound {
    /// What a patch plays, with these instrument settings: the one conversion from a patch to what
    /// the player renders.
    ///
    /// Every setting is passed on as it is, never replaced by a default: a setting dropped here
    /// would load, save and draw correctly and play nothing, which no test of the setting alone
    /// would notice. The patch and the instrument settings are taken apart field by field, with no
    /// `..`, so that a setting added to [`Patch`] or to [`InstrumentSettings`] does not compile
    /// here until it is passed on or named below as one the player does not read; `From` does the
    /// same for each operator.
    #[must_use]
    pub fn of(patch: &Patch, instrument: &InstrumentSettings) -> Self {
        let Patch {
            algorithm,
            operators,
            lfo,
            pitch_envelope,
            transpose,
            osc_key_sync,
            own_pitch_envelopes,
            // What the screen shows and how editing behaves, which the player never reads.
            // Presence is a matter for the editor, not the engine (`Patch::present`).
            present: _,
            envelopes_linked: _,
            keyboard_scaling_linked: _,
        } = *patch;
        let InstrumentSettings {
            reverb,
            volume,
            quality,
            performance,
            polyphony,
            chorus,
            spread,
            glide,
            split_point,
            cutoff,
        } = *instrument;
        Self {
            operators: operators.map(SoundOperator::from),
            algorithm,
            lfo,
            pitch_envelope,
            own_pitch_envelopes,
            transpose,
            osc_key_sync,
            reverb,
            volume,
            quality,
            performance,
            polyphony,
            chorus,
            spread,
            glide,
            split_point,
            cutoff,
        }
    }

    /// One carrier at the DX7's full output level, no modulator, and no envelope shaping it: the
    /// waveform and nothing else.
    ///
    /// Not the instrument's opening patch. It exists for callers that need a patch defined by
    /// nothing but a waveform, such as the measurement tooling, whose subject is what one waveform
    /// does at each oversampling setting. The envelope holds full level while the key is down and
    /// stops at once on note-off, and every operator ignores velocity, so the output depends on
    /// the waveform alone. Every other setting is [`Sound::default`]'s.
    #[must_use]
    pub fn one_operator(carrier: Controls) -> Self {
        let mut operators = [SoundOperator::silent(carrier, Envelope::HELD); OPERATORS];
        operators[0].level = Level::DX7_FULL;
        Self {
            operators,
            ..Self::default()
        }
    }

    /// One carrier and one modulator, with no envelope shaping either: [`Sound::one_operator`] with
    /// operator 2 modulating operator 1 at this frequency ratio and modulation output.
    ///
    /// # Panics
    ///
    /// If the ratio is not a positive finite number. Called when a patch is built, never on the
    /// audio thread.
    #[must_use]
    pub fn two_operators(
        carrier: Controls,
        modulator: Controls,
        ratio: f64,
        amount: ModulationIndex,
    ) -> Self {
        let ratio =
            FrequencyRatio::new(ratio).expect("a pitch ratio must be a positive real number");
        let mut sound = Self::one_operator(carrier);
        sound.operators[1] = SoundOperator {
            tuning: Tuning::from_ratio(ratio),
            amount,
            ..SoundOperator::silent(modulator, Envelope::HELD)
        };
        let [first, second, ..] = Operator::ALL;
        sound.algorithm = sound
            .algorithm
            .connect(second, first)
            .expect("one connection between two operators cannot close a loop");
        sound
    }
}

/// The envelope an operator has before anyone has edited one.
///
/// Chosen settings, not measurements: a plain keyboard envelope, with a near-instant attack, a
/// slight decay to the sustain level while the key is held, and a release rather than an abrupt
/// stop. The rates are the DX7 rate settings nearest to a 5 ms attack, a 200 ms decay and a
/// 150 ms release.
///
/// # Panics
///
/// Never: every level below is between 0 and 1 and every rate is at or below 99. A function
/// rather than a constant because the engine's types are built by a checking constructor, which
/// is what makes an out-of-range setting unrepresentable.
#[must_use]
pub fn default_envelope() -> Envelope {
    let level = |strength: f64| Unit::new(strength).expect("a strength is within nothing to full");
    let rate = |setting: u8| Rate::new(setting).expect("a setting at or below 99 is real");
    Envelope {
        levels: [level(1.0), level(0.7), level(0.7), level(0.0)],
        rates: [rate(83), rate(38), rate(99), rate(70)],
        // No rate scaling, so the opening patch's envelope is the same at every key.
        scaling: RateScaling::NONE,
    }
}

/// Four waveform control values as [`Controls`].
///
/// # Panics
///
/// If any is outside 0 to 1. Called when a patch is built, never on the audio thread.
#[must_use]
pub fn controls(interior: f64, shape: [f64; 3]) -> Controls {
    Controls {
        interior: Unit::new(interior).expect("a control runs from 0 to 1"),
        shape: shape.map(|value| Unit::new(value).expect("a control runs from 0 to 1")),
    }
}

#[cfg(test)]
mod tests;
