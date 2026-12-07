//! Rendering a voice to samples, with selectable oversampling.
//!
//! Component `CMP.ENGINE.RENDER`, specified in `docs/specifications/CMP.ENGINE.RENDER.md`.
//!
//! Phase modulation produces content with no bound in frequency, so some of it lies above the
//! output Nyquist frequency and aliases, folding back as partials unrelated to the note. Because
//! [`crate::op::value`] gives an operator's value at any moment rather than on a sample grid, the
//! standard remedy is cheap here: compute values at a multiple of the output rate, then decimate
//! them with a lowpass filter that removes what the output rate cannot carry. In an engine built on
//! wavetables this is expensive and awkward; here it is a matter of asking for more values.
//!
//! This is the audio path, and the specification's real-time rules apply to everything it runs: no
//! allocation, no locks, no operation that can block, no disk access, logging or system calls.
//! Every buffer is allocated by [`Renderer::new`] and never afterwards: each is a boxed slice,
//! which cannot grow, and `producing_samples_asks_for_no_memory` checks by counting allocations
//! that nothing else is asked for.

use core::ops::RangeInclusive;

use crate::convert::count_to_f64;
use crate::graph::{CHUNK, Chunk, FeedbackState, OPERATORS, OperatorLevels};
use crate::lfo::{LfoClock, LfoState};
use crate::op::Moment;

mod decimate;
mod glide;
mod prepared;
pub mod spread;
#[cfg(test)]
mod tests;
mod voice;

use decimate::{Decimator, FILTER_SPAN, LARGEST_FACTOR};
pub use glide::PitchGlide;
use prepared::PreparedVoice;
pub use voice::{LfoInForce, Voice, VoiceOperator, lfo_phase_offset_change};

/// The renderer's gain for a carrier at a Level of 1, as a fraction of full scale.
///
/// Every waveform has an RMS level of one and a crest factor within the bound
/// `the_output_stays_within_headroom` asserts, a little below 7, so a carrier scaled by this stays
/// within full scale. What is left over is room for the decimation filter's overshoot, which
/// `no_setting_and_no_amount_can_clip` measures.
const FULL_LEVEL: f64 = 1.0 / 7.0;

/// The oversampling setting: the trade between alias rejection and processing cost.
///
/// The five factors are structural: they define this component, not how well it performs.
///
/// implements: CAP.ENGINE.RENDER.SETTINGS
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    /// No oversampling: the raw sound of the instruments this design follows.
    Raw,
    /// 2× oversampling.
    Light,
    /// 4× oversampling, the default: a middle setting, so the instrument sounds right before
    /// anyone has chosen.
    #[default]
    Balanced,
    /// 8× oversampling.
    Fine,
    /// 16× oversampling.
    Finest,
}

impl Quality {
    /// Every setting, cheapest first.
    pub const ALL: [Self; 5] = [
        Self::Raw,
        Self::Light,
        Self::Balanced,
        Self::Fine,
        Self::Finest,
    ];

    /// The default setting.
    pub const DEFAULT: Self = Self::Balanced;

    /// The oversampling factor: values computed per output sample.
    #[must_use]
    pub const fn factor(self) -> usize {
        match self {
            Self::Raw => 1,
            Self::Light => 2,
            Self::Balanced => 4,
            Self::Fine => 8,
            Self::Finest => 16,
        }
    }

    /// The setting's name, as the settings file stores it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Light => "light",
            Self::Balanced => "balanced",
            Self::Fine => "fine",
            Self::Finest => "finest",
        }
    }
}

crate::bounded! {
    /// A sample rate in hertz: finite and greater than zero.
    pub struct SampleRate(f64) where |samples_per_second| samples_per_second > 0.0;
}

crate::bounded! {
    /// An operator's output level at the highest velocity, on the DX7's scale: 1 is the DX7's full
    /// output level, and the maximum is [`Level::LOUDEST`].
    ///
    /// The DX7 raises an operator above its full output level at high velocity, by up to 224 of its
    /// level steps at the highest velocity sensitivity. Velocity sensitivity here only reduces
    /// level, so that raise is part of the level instead: the output reaches what the DX7 reaches
    /// at its highest velocity, and no further.
    pub struct Level(f64) where |fraction| (0.0..=Self::LOUDEST.get()).contains(&fraction);
}

impl Level {
    /// No output.
    pub const SILENT: Self = Self(0.0);

    /// The DX7's full output level.
    pub const DX7_FULL: Self = Self(1.0);

    /// The highest output level: the DX7's full output level raised by what the highest velocity
    /// sensitivity adds at the highest velocity, 224 of the DX7's level steps or about 5.3 dB.
    ///
    /// 2^(224/256), written out because the power is not a constant expression.
    /// `the_loudest_level_is_the_dx7s_at_full_velocity_and_the_strongest_vel_sens` asserts that it
    /// is that gain, to the bit.
    pub const LOUDEST: Self = Self(1.834_008_086_409_342_4);

    /// The level nearest to a number from an untrusted source: clamped to the range, with
    /// not-a-number taken as silence.
    ///
    /// For a value arriving from outside the engine, such as a patch file, where refusing the whole
    /// patch for one operator's level would be worse than playing it at the nearest level there is.
    #[must_use]
    pub fn nearest(fraction: f64) -> Self {
        if fraction.is_nan() {
            Self::SILENT
        } else {
            Self(fraction.clamp(0.0, Self::LOUDEST.0))
        }
    }
}

/// Renders blocks of samples at a chosen oversampling setting.
///
/// Every buffer it needs is allocated when it is built, sized for the largest factor on offer, so
/// neither producing samples nor changing the setting allocates.
///
/// One renderer may render any number of voices in turn: everything a voice carries from block to
/// block is the caller's, in the voice's [`FeedbackState`] and its [`PitchGlide`].
#[derive(Debug)]
pub struct Renderer {
    quality: Quality,
    decimator: Decimator,
    /// The oversampled values a block needs, including the filter's run-in and run-out.
    scratch: Box<[f64]>,
    /// Each operator's levels over one chunk, refilled per chunk. Boxed because it is 9 KB and
    /// this is the audio thread's stack.
    levels: Box<[OperatorLevels; OPERATORS]>,
    largest_block: usize,
    /// The most moments evaluated together: [`CHUNK`], or 1 where a test compares the chunked
    /// evaluation bit for bit with one moment at a time.
    largest_chunk: usize,
}

impl Renderer {
    /// A renderer for one setting, able to produce blocks of up to `largest_block` samples. All
    /// allocation happens here.
    #[must_use]
    pub fn new(quality: Quality, largest_block: usize) -> Self {
        let largest_block = largest_block.max(1);
        Self {
            quality,
            decimator: Decimator::new(quality),
            scratch: vec![0.0; (largest_block + FILTER_SPAN) * LARGEST_FACTOR + 1]
                .into_boxed_slice(),
            levels: Box::new([OperatorLevels::SILENT; OPERATORS]),
            largest_block,
            largest_chunk: CHUNK,
        }
    }

    /// Evaluate one moment at a time, whatever the routing allows, for
    /// `a_chunk_gives_what_one_moment_at_a_time_gives`.
    #[cfg(test)]
    pub(crate) const fn one_moment_at_a_time_for_checking(&mut self) {
        self.largest_chunk = 1;
    }

    /// The setting in use.
    #[must_use]
    pub const fn quality(&self) -> Quality {
        self.quality
    }

    /// Change the setting. Allocates nothing: the buffers were sized for the largest factor.
    pub fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
        self.decimator.set(quality);
    }

    /// How many oversampled values a block of this many samples needs at this setting.
    ///
    /// A property of the setting and the block length alone, so "a cleaner setting costs more" can
    /// be asserted rather than timed.
    #[must_use]
    pub const fn values_per_block(&self, samples: usize) -> usize {
        let factor = self.quality.factor();
        if factor == 1 || samples == 0 {
            samples
        } else {
            (samples - 1) * factor + FILTER_SPAN * factor + 1
        }
    }

    /// Render a block of samples at the output rate, starting at the note's moment `from`.
    ///
    /// One block of twice the length gives the same samples, bit for bit, as two blocks, the second
    /// starting where the first ended: without feedback because each value is computed from its own
    /// moment and nothing is carried across, and with feedback because each step of the loop is
    /// computed once and never revised. Where anything has feedback, blocks must be rendered in
    /// order.
    ///
    /// The block's first moment is snapped to the sample grid and every moment in it is an integer
    /// position divided once by the oversampled rate. Adding a step repeatedly, or multiplying a
    /// step by an index from `from`, gives the same sample different floating-point moments in two
    /// blocks, because addition does not associate; `two_blocks_join_exactly_as_one` catches that.
    /// A block starting between two samples is not a meaningful request, so snapping costs
    /// nothing.
    ///
    /// Moments before zero are silence: the filter reads a little either side of each sample, and
    /// the note was not sounding before it began, so a note starting at zero starts from silence
    /// rather than a step.
    ///
    /// `lfo_from` is the global LFO's clock at `from`, one value for every voice in the block.
    /// `history` is the voice's feedback state, kept by the caller, one per voice; a fresh one
    /// starts the note from silence. A block longer than the renderer was built for is truncated
    /// rather than growing a buffer.
    ///
    /// implements: CAP.ENGINE.RENDER.BLOCK
    /// uses: CAP.ENGINE.RENDER.REDUCE
    /// uses: CAP.ENGINE.GRAPH.VALUE
    /// uses: CAP.ENGINE.OP.STRENGTH
    /// uses: CAP.ENGINE.OP.KEYBOARD
    /// uses: CAP.ENGINE.LFO.STANDING
    /// uses: CAP.ENGINE.LFO.PITCH
    /// uses: CAP.ENGINE.LFO.QUIETEN
    /// uses: CAP.ENGINE.LFO.SWOOP
    pub fn render(
        &mut self,
        voice: &Voice,
        rate: SampleRate,
        from: Moment,
        lfo_from: LfoClock,
        history: &mut FeedbackState,
        out: &mut [f64],
    ) {
        let samples = out.len().min(self.largest_block);
        if samples == 0 {
            return;
        }
        let needed = self.values_per_block(samples);
        let grid = Grid::new(self.quality.factor(), from, rate);
        let prepared = PreparedVoice::new(voice, from, lfo_from, grid.reach(from, needed));
        let chunk = if prepared.needs_one_moment_at_a_time() {
            1
        } else {
            self.largest_chunk
        };
        self.oversampled_values(&prepared, &grid, needed, chunk, history);
        self.decimator
            .reduce(self.quality, &self.scratch[..needed], &mut out[..samples]);
        out[samples..].fill(0.0);
    }

    /// Fill the first `needed` oversampled values, `chunk` moments at a time.
    fn oversampled_values(
        &mut self,
        prepared: &PreparedVoice<'_, '_>,
        grid: &Grid,
        needed: usize,
        chunk: usize,
        history: &mut FeedbackState,
    ) {
        let mut moments = [Moment::ZERO; CHUNK];
        let mut lfo_states = [LfoState::STILL; CHUNK];
        let mut pitch_offset = [0.0f64; CHUNK];
        let mut own_pitch_offset = [[0.0f64; CHUNK]; OPERATORS];
        let mut index = 0;
        while index < needed {
            let span = (needed - index).min(chunk);
            // Before the note began is silence and is not computed. Moments only increase, so the
            // silent values are a prefix of the block.
            let mut have = 0;
            for (step, value) in self.scratch[index..index + span].iter_mut().enumerate() {
                match Moment::new(grid.seconds_at(index + step)) {
                    Some(at) => {
                        moments[have] = at;
                        have += 1;
                    }
                    None => *value = 0.0,
                }
            }
            let skipped = span - have;
            if have > 0 {
                let moments = &moments[..have];
                prepared.lfo_states(moments, &mut lfo_states[..have]);
                for (which, levels) in self.levels.iter_mut().enumerate() {
                    prepared.fill_levels(which, moments, &lfo_states[..have], levels);
                }
                prepared.fill_pitch(moments, &mut pitch_offset[..have], &mut own_pitch_offset);
                let inputs = Chunk {
                    at: moments,
                    levels: &self.levels,
                    pitch_offset: &pitch_offset[..have],
                    own_pitch_offset: prepared
                        .has_own_pitch_envelopes()
                        .then_some(&own_pitch_offset),
                };
                let start = index + skipped;
                prepared
                    .algorithm
                    .values(&inputs, history, &mut self.scratch[start..start + have]);
            }
            index += span;
        }
    }

    /// Decimate oversampled values to the output rate at the setting in use: the filter the
    /// renderer applies, for a caller measuring it alone.
    ///
    /// implements: CAP.ENGINE.RENDER.REDUCE
    pub fn reduce(&self, values: &[f64], out: &mut [f64]) {
        self.decimator.reduce(self.quality, values, out);
    }
}

/// Where a block's oversampled values fall in the note's time.
struct Grid {
    /// The first value's position on the oversampled grid, counted from the note's start: the
    /// block's first sample, snapped to the sample grid, less the filter's run-in.
    base: f64,
    /// The oversampled rate, in values per second.
    rate: f64,
}

impl Grid {
    fn new(factor: usize, from: Moment, rate: SampleRate) -> Self {
        // The filter reads half its span either side of each sample. Without oversampling there is
        // no filter, and no run-in.
        let run_in = if factor == 1 {
            0
        } else {
            FILTER_SPAN * factor / 2
        };
        let first_sample = (from.get() * rate.get()).round();
        Self {
            base: first_sample * count_to_f64(factor) - count_to_f64(run_in),
            rate: rate.get() * count_to_f64(factor),
        }
    }

    /// The note's time, in seconds, of value `index`: an integer position divided once.
    fn seconds_at(&self, index: usize) -> f64 {
        (self.base + count_to_f64(index)) / self.rate
    }

    /// The span the first `needed` values reach, in seconds from the block's first moment `from`,
    /// each measured as the renderer measures a value's own moment: from the filter's run-in before
    /// the block to its run-out after it.
    fn reach(&self, from: Moment, needed: usize) -> RangeInclusive<f64> {
        self.seconds_at(0) - from.get()..=self.seconds_at(needed.saturating_sub(1)) - from.get()
    }
}
