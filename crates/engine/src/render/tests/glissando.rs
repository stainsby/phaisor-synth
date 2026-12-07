//! Glissando, `ST.PLAY.14`, as the renderer delivers it: each semitone held, and no click where it
//! steps.
//!
//! A glide is carried from block to block as the instrument carries it: the phase offset owed at
//! the end of a block is the glide's own `phase_offset_at` the block's duration, the distance
//! remaining falls by the rate times the block, and the glide is kept for one block after it
//! arrives, so that the decimation filter's look-back still reads where it was.

use core::cell::Cell;

use super::{
    GLISSANDO_CLICK_RATIO_BOUND, GLISSANDO_PAST_MOST_PIECES_BOUND, GLISSANDO_PHASE_BOUND, level,
};
use crate::graph::FeedbackState;
use crate::lfo::LfoClock;
use crate::render::decimate::FILTER_SPAN;
use crate::render::glide::{MOST_PIECES, PreparedGlide, WALKS};
use crate::render::{Grid, PitchGlide, Quality, Renderer, Voice};
use crate::test_support::{
    count_to_f64, largest_step, moment, pitch, sample_rate, shape_of, zero_phase,
};
use crate::wave::{MOST_LIKE_A_SINE, Waveform};

/// The output rate.
const RATE: f64 = 48_000.0;

/// The block length the instrument renders in.
const BLOCK: usize = 512;

/// The glide times, in seconds per octave: from 5 ms to 3 s, the span the instrument's glide time
/// covers, spaced evenly in ratio and 1.17 apart, closer than any two of its neighbouring choices
/// (1.2 to 4/3 apart).
fn glide_times() -> impl Iterator<Item = f64> {
    const STEPS: i32 = 40;
    (0..=STEPS).map(|step| 0.005 * 600.0_f64.powf(f64::from(step) / f64::from(STEPS)))
}

/// The glide the renderer is given for each block of a glide from `start` octaves away from the
/// note at `seconds_per_octave`: every block up to the first that begins already arrived, then two
/// with the glide finished and its phase offset still carried.
///
/// With `bend`, the instrument-wide offset moves as a pitch bend does, swinging two semitones
/// either way about once every 21 blocks, ramped across each block from where the last one ended.
fn glide_blocks(
    start: f64,
    seconds_per_octave: f64,
    glissando: bool,
    bend: bool,
) -> Vec<PitchGlide> {
    let duration = count_to_f64(BLOCK) / RATE;
    let bend_after = |index: usize| {
        if bend {
            (2.0 / 12.0) * (0.3 * count_to_f64(index)).sin()
        } else {
            0.0
        }
    };
    let next = |glide: &PitchGlide, index: usize| PitchGlide {
        remaining: glide.remaining - glide.per_second * duration,
        phase_offset: glide.phase_offset_at(duration),
        offset_from: glide.offset_to,
        offset_to: bend_after(index),
        ..*glide
    };
    let mut glide = PitchGlide {
        remaining: start,
        per_second: start.signum() / seconds_per_octave,
        phase_offset: 0.0,
        offset_from: 0.0,
        offset_to: bend_after(0),
        ramp_duration: duration,
        glissando,
    };
    let mut blocks = vec![glide];
    while glide.remaining * glide.per_second > 0.0 {
        glide = next(&glide, blocks.len());
        blocks.push(glide);
    }
    for _ in 0..2 {
        glide = PitchGlide {
            remaining: 0.0,
            per_second: 0.0,
            ..next(&glide, blocks.len())
        };
        blocks.push(glide);
    }
    blocks
}

/// The semitone a glissando holds `seconds` into a glide from `start` octaves away at `per_second`
/// octaves a second, from its definition: the glide's position rounded to the nearest semitone,
/// and zero once it has arrived.
fn held_semitone(start: f64, per_second: f64, seconds: f64) -> f64 {
    let moved = start - per_second * seconds;
    if moved * per_second <= 0.0 {
        0.0
    } else {
        (moved * 12.0).round()
    }
}

/// The instrument-wide offset `glide` gives, in octaves, `seconds` into its block: ramped from one
/// end to the other across the block, and held either side of it.
fn bend_at(glide: &PitchGlide, seconds: f64) -> f64 {
    let part = (seconds / glide.ramp_duration).clamp(0.0, 1.0);
    glide.offset_from + (glide.offset_to - glide.offset_from) * part
}

/// The phase offset, in seconds, that `glide` should add between `from` and `to` seconds into its
/// block, the block beginning `began` seconds into a glissando from `start` octaves away at
/// `per_second`: the integral of the frequency ratio less one, at the semitone held plus the
/// instrument-wide offset, worked out numerically and independently of the renderer.
///
/// The glide moves only one way, so where both ends of the interval hold the same semitone it is
/// held throughout, and the integrand is a constant, or with the offset moving a smooth function,
/// for which a midpoint sum of 16 points is exact to about 1e-17 s. Across a step it is a midpoint
/// sum of 4,096 points, which places the step to within 1/8,192 of the interval.
fn held_area(
    start: f64,
    per_second: f64,
    began: f64,
    glide: &PitchGlide,
    from: f64,
    to: f64,
) -> f64 {
    let semitone = |seconds: f64| held_semitone(start, per_second, began + seconds);
    let ratio = |seconds: f64| (semitone(seconds) / 12.0 + bend_at(glide, seconds)).exp2() - 1.0;
    let points = if semitone(from).to_bits() != semitone(to).to_bits() {
        4_096
    } else if glide.offset_from.to_bits() == glide.offset_to.to_bits() {
        1
    } else {
        16
    };
    let width = (to - from) / count_to_f64(points);
    (0..points)
        .map(|point| ratio(from + (count_to_f64(point) + 0.5) * width))
        .sum::<f64>()
        * width
}

/// Glissando's phase offset is the integral of the semitones it holds: at every glide time from
/// 5 ms to 3 s per octave, gliding an octave down to the note and an octave up to it, with the
/// pitch bend still and moving, over every sample of every block and of the decimation filter's
/// reach either side of it.
///
/// `ST.PLAY.14`'s third criterion, that the pitch holds steady at each step, and its eighth, that
/// the steps are evenly spaced. The offset added over each sample is compared with
/// [`held_area`]'s numerical integral, so a pitch that drifts between two semitones, a step in the
/// wrong place, or a jump in phase all show as a difference.
///
/// With the bend still, the two blocks either side of each boundary are also compared with each
/// other over the filter's reach either side of it, at the same moments: the later block's values
/// before its start, which the filter reads as it looks back, and the earlier block's values after
/// its end, which it reads as it looks ahead. They must agree for the filter's output to join
/// across the boundary. A moving bend is ramped within each block and held either side of it, so
/// there the two blocks differ by the bend's own movement whether or not anything glides, which is
/// not glissando's to check.
#[test]
fn glissando_holds_each_semitone_at_every_glide_time() {
    let duration = count_to_f64(BLOCK) / RATE;
    let width = 1.0 / RATE;
    let reach = i32::try_from(FILTER_SPAN).expect("a short filter");
    let block = i32::try_from(BLOCK).expect("a short block");
    // The moment of a sample counted from the block's first, which is before the block for a
    // negative count.
    let local = |sample: i32| f64::from(sample) * width;
    let mut worst = (0.0_f64, 0.0, 0.0, false, 0.0);
    let mut worst_seam = 0.0_f64;
    for seconds_per_octave in glide_times() {
        for start in [1.0_f64, -1.0] {
            for bend in [false, true] {
                let per_second = start.signum() / seconds_per_octave;
                let blocks = glide_blocks(start, seconds_per_octave, true, bend);
                for (index, glide) in blocks.iter().enumerate() {
                    let began = count_to_f64(index) * duration;
                    let mut was = glide.phase_offset_at(local(-reach));
                    for sample in -reach + 1..=block + reach {
                        let (from, to) = (local(sample - 1), local(sample));
                        let now = glide.phase_offset_at(to);
                        let expected = held_area(start, per_second, began, glide, from, to);
                        let error = (now - was - expected).abs();
                        if error > worst.0 {
                            worst = (error, seconds_per_octave, start, bend, began + to);
                        }
                        was = now;
                    }
                }
                if !bend {
                    for pair in blocks.windows(2) {
                        let (earlier, later) = (pair[0], pair[1]);
                        for sample in -reach..=reach {
                            let here = later.phase_offset_at(local(sample));
                            let there = earlier.phase_offset_at(duration + local(sample));
                            worst_seam = worst_seam.max((here - there).abs());
                        }
                    }
                }
            }
        }
    }
    let (error, seconds_per_octave, start, bend, at) = worst;
    let bend = if bend { "moving" } else { "still" };
    println!(
        "the largest difference over one sample from the integral of the held semitones is \
         {error:.3e} s, at {seconds_per_octave:.4} s per octave from {start:+} octave with the \
         bend {bend}, {at:.6} s into the glide; at a block boundary the two blocks differ by at \
         most {worst_seam:.3e} s"
    );
    assert!(
        error <= GLISSANDO_PHASE_BOUND,
        "glissando added {error:.3e} s more or less phase over one sample than the semitones it \
         should hold, at {seconds_per_octave} s per octave from {start:+} octave with the bend \
         {bend}, {at} s into the glide"
    );
    assert!(
        worst_seam <= GLISSANDO_PHASE_BOUND,
        "two neighbouring blocks disagree by {worst_seam:.3e} s about the phase offset at the same \
         moment, which the decimation filter reads from both"
    );
}

/// A glissando makes no click: rendered at the default oversampling, block by block, the largest
/// step between neighbouring samples is within the bound of the same glide's as portamento, at
/// every glide time from 5 ms to 3 s per octave, gliding an octave down to A4 and an octave up.
///
/// A glissando changes frequency, not phase, at each step, so its waveform has no discontinuity,
/// and its largest step between samples is about the portamento's, set by the highest frequency
/// both reach. A phase that jumps where a step falls shows as a larger step. The note's first
/// [`FILTER_SPAN`] samples are left out, where the note's onset, the same in both, would hide
/// what follows. A render gone to not-a-number gives a ratio that is not a number, which is kept as
/// the worst and fails the bound.
#[test]
fn a_glissando_makes_no_click() {
    let [interior, first, second, third] = MOST_LIKE_A_SINE;
    let shape = shape_of(interior, first, second, third);
    let render = |start: f64, seconds_per_octave: f64, glissando: bool| {
        let mut voice = Voice::single(&shape, pitch(440.0), zero_phase(), level(1.0));
        let mut renderer = Renderer::new(Quality::DEFAULT, BLOCK);
        let mut history = FeedbackState::new();
        let mut all = Vec::new();
        let mut out = [0.0; BLOCK];
        for (index, glide) in glide_blocks(start, seconds_per_octave, glissando, false)
            .into_iter()
            .enumerate()
        {
            voice.glide = glide;
            let from = moment(count_to_f64(index * BLOCK) / RATE);
            renderer.render(
                &voice,
                sample_rate(RATE),
                from,
                LfoClock::alone(from),
                &mut history,
                &mut out,
            );
            all.extend_from_slice(&out);
        }
        largest_step(&all[FILTER_SPAN..])
    };
    let mut worst = (0.0_f64, 0.0, 0.0);
    for seconds_per_octave in glide_times() {
        for start in [1.0_f64, -1.0] {
            let stepped = render(start, seconds_per_octave, true);
            let gliding = render(start, seconds_per_octave, false);
            let ratio = stepped / gliding;
            if ratio.is_nan() || ratio > worst.0 {
                worst = (ratio, seconds_per_octave, start);
            }
        }
    }
    let (ratio, seconds_per_octave, start) = worst;
    println!(
        "a glissando's largest step between samples is at most {ratio:.4} times the same glide's \
         as portamento, at {seconds_per_octave:.4} s per octave from {start:+} octave"
    );
    assert!(
        ratio <= GLISSANDO_CLICK_RATIO_BOUND,
        "a glissando at {seconds_per_octave} s per octave from {start:+} octave stepped by \
         {ratio:.3} times as much between two samples as the same glide as portamento; that is a \
         click"
    );
}

/// The 24 glides on which the renderer's reading of a glide is tested, each as the blocks
/// [`glide_blocks`] gives: portamento and glissando, an octave down and up, at 5 ms, 30 ms and
/// 0.3 s per octave, with the pitch bend still and moving.
fn glide_grid() -> Vec<Vec<PitchGlide>> {
    let mut grid = Vec::new();
    for seconds_per_octave in [0.005, 0.03, 0.3] {
        for start in [1.0, -1.0] {
            for glissando in [false, true] {
                for bend in [false, true] {
                    grid.push(glide_blocks(start, seconds_per_octave, glissando, bend));
                }
            }
        }
    }
    grid
}

/// The renderer reads the glide's own phase offset, to the bit: at every value the renderer
/// computes for a block, the offset it takes from the glide's pieces, walked once for the block, is
/// the one [`PitchGlide::phase_offset_at`] gives, which is also what the instrument carries to the
/// next block. In every block of every glide [`glide_grid`] gives; without oversampling, which has
/// no look-back, at the default setting and at 16×; at moments either side of the span the block's
/// values reach; and a block at 16 kHz in which a glissando crosses more semitones than
/// [`MOST_PIECES`] allows pieces.
///
/// Identity, not closeness: the two add the same pieces in the same order. If they did not, the
/// renderer's values at a block's end would differ from the offset carried into the next block,
/// and the filter's output would step where the two blocks join.
#[test]
fn the_renderer_reads_the_glides_own_phase_offset_to_the_bit() {
    let mut blocks: Vec<(PitchGlide, f64, usize)> = glide_grid()
        .into_iter()
        .flat_map(|glides| {
            glides
                .into_iter()
                .enumerate()
                .map(|(index, glide)| (glide, RATE, index))
        })
        .collect();
    let low_rate = 16_000.0;
    for glissando in [false, true] {
        blocks.push((far_glide(low_rate, glissando), low_rate, 0));
    }
    let mut compared = 0_usize;
    for (glide, rate, index) in blocks {
        for quality in [Quality::Raw, Quality::DEFAULT, Quality::Finest] {
            let from = moment(count_to_f64(index * BLOCK) / rate);
            let needed = Renderer::new(quality, BLOCK).values_per_block(BLOCK);
            let grid = Grid::new(quality.factor(), from, sample_rate(rate));
            let reach = grid.reach(from, needed);
            let prepared = PreparedGlide::new(glide, *reach.start(), *reach.end());
            let beyond = [*reach.start() - 1e-3, *reach.end() + 1e-3];
            for since in (0..needed)
                .map(|value| grid.seconds_at(value) - from.get())
                .chain(beyond)
            {
                let (read, own) = (
                    prepared.phase_offset_at(since),
                    glide.phase_offset_at(since),
                );
                assert!(
                    read.to_bits() == own.to_bits(),
                    "the renderer read {read:e} s where the glide gives {own:e} s, {since} s into \
                     block {index} at {rate} Hz, {} oversampling, from {glide:?}",
                    quality.name()
                );
                compared += 1;
            }
        }
    }
    println!("{compared} values compared, every one the same to the bit");
}

/// The renderer walks a glide's pieces at most twice a block, once each way from the block's
/// start, so that each value it reads adds only the piece the value falls in.
///
/// A value outside the span the renderer prepared the glide for is answered by walking from the
/// block's start, [`PitchGlide::phase_offset_at`], to the bit the same value. A span that is
/// short, wrong or empty therefore changes no sample and fails no other test; it brings back a
/// walk at every value, whose cost [`PreparedGlide`]'s documentation records. The count of walks
/// tells the two paths apart, and the test first shows that it counts none for a value inside a
/// prepared span and one for a value outside it.
///
/// Every glide [`glide_grid`] gives, rendered through [`Renderer::render`] by
/// [`render_counting_walks`]: without oversampling, at the default setting and at 16×; at 44.1 and
/// 48 kHz; in 512-sample blocks, and in 64-sample blocks from a renderer built for 512.
#[test]
fn the_renderer_walks_a_glide_at_most_twice_a_block() {
    let glide = glide_blocks(1.0, 0.005, true, false)[0];
    let at = 1e-3;
    let own = glide.phase_offset_at(at);
    for (latest, expected) in [(at, 0), (0.0, 1)] {
        let prepared = PreparedGlide::new(glide, 0.0, latest);
        let before = walks();
        let read = prepared.phase_offset_at(at);
        let walked = walks() - before;
        assert!(
            walked == expected && read.to_bits() == own.to_bits(),
            "a glide prepared to {latest} s, asked at {at} s, walked {walked} times where {expected} \
             was expected, and read {read:e} s where the glide gives {own:e} s"
        );
    }

    let [interior, first, second, third] = MOST_LIKE_A_SINE;
    let shape = shape_of(interior, first, second, third);
    let grid = glide_grid();
    let mut blocks_rendered = 0_usize;
    for quality in [Quality::Raw, Quality::DEFAULT, Quality::Finest] {
        for rate in [44_100.0, RATE] {
            for samples in [BLOCK, 64] {
                blocks_rendered += render_counting_walks(&shape, &grid, quality, rate, samples);
            }
        }
    }
    println!("{blocks_rendered} blocks rendered, none walking its glide more than twice");
}

/// How many walks of a glide's pieces from a block's start this thread has made.
fn walks() -> usize {
    WALKS.with(Cell::get)
}

/// Renders a note of `shape` through each glide of `grid`, block by block, in blocks of `samples`
/// at `rate` and `quality` from a renderer built for [`BLOCK`], and fails if any block walks its
/// glide's pieces more than twice. Returns how many blocks it rendered.
fn render_counting_walks(
    shape: &Waveform,
    grid: &[Vec<PitchGlide>],
    quality: Quality,
    rate: f64,
    samples: usize,
) -> usize {
    for glides in grid {
        let mut voice = Voice::single(shape, pitch(440.0), zero_phase(), level(1.0));
        let mut renderer = Renderer::new(quality, BLOCK);
        let mut history = FeedbackState::new();
        let mut out = [0.0; BLOCK];
        for (index, glide) in glides.iter().enumerate() {
            voice.glide = *glide;
            let from = moment(count_to_f64(index * samples) / rate);
            let before = walks();
            renderer.render(
                &voice,
                sample_rate(rate),
                from,
                LfoClock::alone(from),
                &mut history,
                &mut out[..samples],
            );
            let walked = walks() - before;
            assert!(
                walked <= 2,
                "the renderer walked the glide {walked} times in block {index} of {samples} \
                 samples at {rate} Hz, {} oversampling, from {glide:?}: values are being answered \
                 by walking from the block's start",
                quality.name()
            );
        }
    }
    grid.iter().map(Vec::len).sum()
}

/// The whole semitones above the note [`far_glide`] starts from, seven octaves.
const FAR_ABOVE: u8 = 84;

/// A glide falling from [`FAR_ABOVE`] semitones and a third of one more above the note at the
/// fastest glide, 5 ms per octave, in the first block of a note at `rate` in 512-sample blocks.
fn far_glide(rate: f64, glissando: bool) -> PitchGlide {
    PitchGlide {
        remaining: (f64::from(FAR_ABOVE) + 1.0 / 3.0) / 12.0,
        per_second: 200.0,
        phase_offset: 0.0,
        offset_from: 0.0,
        offset_to: 0.0,
        ramp_duration: count_to_f64(BLOCK) / rate,
        glissando,
    }
}

/// A glissando crossing more semitones from a block's start than [`MOST_PIECES`] allows pieces is
/// still integrated to the moment asked for. At 16 kHz in 512-sample blocks, falling from seven
/// octaves above the note at 5 ms per octave, it crosses 76 semitones in the block. At every sample
/// of the block, the last being the moment at which the instrument asks for the offset to carry
/// into the next block, the phase offset is what `MOST_PIECES` documents: every semitone held
/// exactly while no more than 60 have been crossed; beyond, each held exactly up to the step that
/// ends the last whole piece, and from there the semitone at the middle of what remains.
///
/// The reference is worked out from the definition, apart from the renderer: the steps fall where
/// the glide's position passes each half semitone, and between two steps a semitone is held, whose
/// integral is its frequency ratio less one times the time it is held. The glide starts a third of
/// a semitone above a whole semitone, so that the middle of the last piece falls on no half
/// semitone at any sample: there, rounding to the nearest semitone is a tie, and the reference and
/// the renderer could settle it either way.
#[test]
fn a_glissando_crossing_more_semitones_than_pieces_is_integrated_to_the_end() {
    /// The most semitones `MOST_PIECES` promises to integrate exactly from a block's start.
    const EXACT_TO: usize = 60;
    let rate = 16_000.0;
    let glide = far_glide(rate, true);
    let (start, per_second) = (glide.remaining, glide.per_second);
    // The moment of the `k`th step, where the glide's position passes the `k`th half semitone
    // below where it starts.
    let first_edge = (12.0 * start - 0.5).ceil() - 0.5;
    let step = |k: usize| (12.0 * start - first_edge + count_to_f64(k - 1)) / (12.0 * per_second);
    let ratio_less_one = |from: f64, to: f64| {
        (held_semitone(start, per_second, f64::midpoint(from, to)) / 12.0).exp2() - 1.0
    };
    // Every step short of `seconds` is a piece of its own while at most `EXACT_TO` lie short of
    // it; past that, only the first `MOST_PIECES - 1`, and the last piece runs on to `seconds`.
    // The glide does not arrive within the block, so it takes no more steps than the semitones
    // it starts above the note.
    let expected = |seconds: f64| {
        let steps = (1..=usize::from(FAR_ABOVE))
            .take_while(|&k| step(k) < seconds)
            .count();
        let pieces = if steps <= EXACT_TO {
            steps
        } else {
            steps.min(MOST_PIECES - 1)
        };
        let mut total = 0.0;
        let mut from = 0.0;
        for to in (1..=pieces).map(step) {
            total += ratio_less_one(from, to) * (to - from);
            from = to;
        }
        total + ratio_less_one(from, seconds) * (seconds - from)
    };
    let crossed = held_semitone(start, per_second, 0.0)
        - held_semitone(start, per_second, count_to_f64(BLOCK) / rate);
    assert!(
        crossed > count_to_f64(MOST_PIECES),
        "the glide must cross more semitones in the block than there are pieces, and crosses \
         {crossed}"
    );
    let mut worst = (0.0_f64, 0.0);
    for sample in 1..=BLOCK {
        let seconds = count_to_f64(sample) / rate;
        let error = (glide.phase_offset_at(seconds) - expected(seconds)).abs();
        if error > worst.0 {
            worst = (error, seconds);
        }
    }
    let (error, at) = worst;
    println!(
        "crossing {crossed} semitones in a block, the phase offset differs from the semitones held \
         by at most {error:.3e} s, {at:.6} s into the block"
    );
    assert!(
        error <= GLISSANDO_PAST_MOST_PIECES_BOUND,
        "crossing {crossed} semitones in a block, the phase offset differs by {error:.3e} s from \
         the semitones held, {at} s into the block"
    );
}
