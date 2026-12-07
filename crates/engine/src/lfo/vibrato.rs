//! LFO pitch modulation for one note, including while the delay climbs.

use std::cell::OnceCell;

use super::dx7::LEAD;
use super::integral::exponential_run;
use super::prepared::{LfoClock, PreparedLfo};
use super::settings::LfoWaveform;
use crate::convert::{count_to_f64, whole_count};
use crate::op::Moment;

/// LFO pitch modulation for one note: a [`PreparedLfo`] with the part that depends on when the
/// note began worked out once for as long as the value is kept. The renderer builds one for every
/// block.
///
/// The phase offset at a moment is the integral of `2^(d·s) − 1` from the note's start to that
/// moment, where `s` is the bipolar LFO value and `d` the depth the delay had reached at each
/// moment along the way. Its rate of change is then exactly the frequency ratio the DX7 applies at
/// that moment, so the pitch never goes further than the depth reached, however long the
/// instrument has been running and whatever the LFO's rate.
///
/// The depth is constant except while the delay climbs: before the climb it is the controls' depth
/// (or none), and after it the full depth. Where it has not changed between the note's start and
/// the moment asked about, which is every moment of a note with no delay or one struck after the
/// climb, the integral is in closed form at that depth. Where it has, the integral is taken in
/// three parts: up to the climb at the depth the note began with, over the climb with the depth
/// rising linearly in time, and after it at full depth, the first and last in closed form.
///
/// Over the climb there is no closed form for every waveform, so the climb is cut at each half
/// cycle of the LFO, where every waveform has its corners and discontinuities, and each piece is
/// integrated on its own: in closed form for the square and sample-and-hold, which are constant
/// across a piece, and by Gauss–Legendre quadrature for the others, whose integrand is smooth
/// across a piece. The running sum up to the start of each piece is worked out once for the value,
/// the first time a moment on or after the climb is asked for, always adding the pieces in the same
/// order from the climb's start. A moment's value therefore depends on the moment and the note
/// alone, not on which block asks for it or how long that block is. The climb lasts at most two
/// thirds of a second, so the pieces fit in a table of fixed size and the work is bounded.
#[derive(Debug, Clone)]
pub struct Vibrato {
    /// The LFO.
    lfo: PreparedLfo,
    /// How long the delay and the LFO had each been running when the note began.
    before: LfoClock,
    /// The pitch modulation depth when the note began, in octaves.
    opening: f64,
    /// [`LfoWaveform::exact_area`] at that depth at the LFO phase when the note began, which every
    /// moment before the depth changes counts from. Worked out once here rather than at every
    /// moment.
    at_the_key: f64,
    /// The integral over the climb, worked out the first time it is needed.
    pub(super) climb: OnceCell<Climb>,
}

/// The most pieces the climb is cut into.
///
/// The longest climb is 0.666 s, at every Delay from 64 to 99, and the fastest rate 50.9 Hz, which
/// is 67.8 half cycles, so at most 69 pieces counting a part-piece at each end.
/// `every_climb_fits_in_its_pieces` checks every Rate and Delay against this.
pub(super) const MOST_PIECES: usize = 72;

/// What the climb contributes to a note's phase offset, in seconds.
#[derive(Debug, Clone, Copy)]
pub(super) struct Climb {
    /// When the depth starts to rise, in seconds into the note: where the patch's own depth passes
    /// the controls' depth, or the note's start if the climb was already under way.
    starts: f64,
    /// When the depth reaches its full value, in seconds into the note.
    pub(super) ends: f64,
    /// The phase offset gathered from the note's start to `starts`.
    up_to: f64,
    /// The index of the half cycle the climb starts in: twice the LFO phase, rounded down.
    first_half: f64,
    /// How many pieces the climb is cut into, at least one.
    pub(super) pieces: usize,
    /// The integral over the climb from its start to the start of each piece; entry `pieces` is
    /// the whole climb.
    reached: [f64; MOST_PIECES + 1],
    /// [`LfoWaveform::exact_area`] at full depth at the climb's end, from which the rest of the
    /// note is counted.
    area_at_end: f64,
}

/// The positive nodes and their weights of 8-point Gauss–Legendre quadrature on −1 to 1; the
/// negative nodes mirror them.
///
/// Eight points integrate a polynomial of degree 15 exactly. Over a worst-case piece of the climb,
/// a half cycle of the triangle with the depth rising from nothing to the greatest there is, the
/// error measured on 2026-12-01 against a 4,000-point sum is 1.8e-13 of a cycle, far below
/// anything heard. Checked by `the_quadrature_is_exact_on_polynomials_it_should_be`.
pub(super) const STRAIGHT_NODES: [(f64, f64); 4] = [
    (0.183_434_642_495_649_78, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_4),
    (0.796_666_477_413_626_8, 0.222_381_034_453_374_45),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_18),
];

/// The same for 12 points, used for the sine.
///
/// A half cycle of the sine curves more than a half cycle of the straight waveforms, so eight
/// points leave 1.1e-8 of a cycle there; twelve leave 2.3e-13, measured the same way. Nothing
/// heard or tested could tell the two apart: measured on 2026-12-01, eight points move the phase
/// offset over a whole climb by at most 3.3e-9 s, and no test asserts the choice. Twelve are used
/// so that the climb is as exact as the closed forms on either side of it, at a third more cost
/// while it lasts.
pub(super) const SINE_NODES: [(f64, f64); 6] = [
    (0.125_233_408_511_468_94, 0.249_147_045_813_402_88),
    (0.367_831_498_998_180_2, 0.233_492_536_538_354_78),
    (0.587_317_954_286_617_5, 0.203_167_426_723_065_84),
    (0.769_902_674_194_304_7, 0.160_078_328_543_346_33),
    (0.904_117_256_370_474_8, 0.106_939_325_995_318_57),
    (0.981_560_634_246_719_2, 0.047_175_336_386_511_835),
];

impl Vibrato {
    /// The pitch modulation of a note whose LFO state when it began is `before`.
    pub(super) fn new(lfo: PreparedLfo, before: LfoClock) -> Self {
        let began = lfo.starts_at + lfo.frequency * (before.phase + LEAD);
        let opening = lfo.pitch_depth_at(lfo.ramp.at(before.delay + LEAD));
        Self {
            lfo,
            before,
            opening,
            at_the_key: lfo.waveform.exact_area(began, Self::k(opening)),
            climb: OnceCell::new(),
        }
    }

    /// The LFO pitch modulation as a phase offset, per hertz of the frequency it modulates, at a
    /// moment in the note. See [`PreparedLfo::phase_offset_per_hz`].
    ///
    /// implements: CAP.ENGINE.LFO.PITCH
    #[must_use]
    pub fn phase_offset_per_hz(&self, at: Moment) -> f64 {
        let lfo = &self.lfo;
        if lfo.still || (lfo.octaves == 0.0 && lfo.octaves_at_once == 0.0) || lfo.frequency <= 0.0 {
            return 0.0;
        }
        let elapsed = self.before.at(at.get());
        // The delay fraction is applied to the depth rather than to the result: the depth is in an
        // exponent, and scaling the result is not the same as a smaller depth.
        let depth = lfo.pitch_depth_at(lfo.ramp.at(elapsed.delay + LEAD));
        // The LFO phase now. The note reads the global LFO at its current phase, and the integral
        // runs from the phase at the note's start, not from the start of the LFO's clock: a rising
        // depth times an integral gathered since the instrument started would be a pitch sweep
        // growing with how long it had been running.
        let now = lfo.starts_at + lfo.frequency * (elapsed.phase + LEAD);
        // The depth never falls during a note, so the same depth now as at the start means the same
        // depth all the way, and the closed form at that depth is the whole integral.
        #[expect(
            clippy::float_cmp,
            reason = "only the same depth to the bit makes the closed form the whole integral"
        )]
        if depth == self.opening {
            return self.gathered_since_the_key(now);
        }
        let climb = self.climb.get_or_init(|| self.climb());
        let into = at.get();
        if into <= climb.starts {
            // Reached only by rounding at the corner, where the two ways of finding it differ in
            // the last bit.
            return self.gathered_since_the_key(now);
        }
        if into < climb.ends {
            let piece = climb.piece_holding(now);
            return climb.up_to
                + climb.reached[piece]
                + self.piece(self.piece_starts(climb, piece), into);
        }
        climb.up_to
            + climb.reached[climb.pieces]
            + (lfo
                .waveform
                .exact_area(now, Self::k(lfo.pitch_depth_at(1.0)))
                - climb.area_at_end)
                / lfo.frequency
    }

    /// The exponent's scale for a depth in octaves: the depth times ln 2.
    fn k(octaves: f64) -> f64 {
        octaves * std::f64::consts::LN_2
    }

    /// The integral of `2^(d·s) − 1` from the note's start to an LFO phase, at the depth the note
    /// began with, in seconds.
    fn gathered_since_the_key(&self, to: f64) -> f64 {
        let lfo = &self.lfo;
        (lfo.waveform.exact_area(to, Self::k(self.opening)) - self.at_the_key) / lfo.frequency
    }

    /// The LFO phase at a time into the note, in cycles, by the same arithmetic as the moment asked
    /// about, so that the two agree to the bit.
    fn phase(&self, into: f64) -> f64 {
        self.lfo.starts_at + self.lfo.frequency * (self.before.phase + into + LEAD)
    }

    /// The time into the note at which the LFO reaches a half cycle, given as twice its phase.
    fn half_cycle_time(&self, half: f64) -> f64 {
        (half / 2.0 - self.lfo.starts_at) / self.lfo.frequency - self.before.phase - LEAD
    }

    /// The depth in octaves at a time into the note.
    fn depth(&self, into: f64) -> f64 {
        let lfo = &self.lfo;
        lfo.pitch_depth_at(lfo.ramp.at(self.before.delay + into + LEAD))
    }

    /// Where a piece of the climb starts, in seconds into the note.
    pub(super) fn piece_starts(&self, climb: &Climb, piece: usize) -> f64 {
        if piece == 0 {
            climb.starts
        } else {
            self.half_cycle_time(climb.first_half + count_to_f64(piece))
        }
    }

    /// The climb, cut into pieces and summed.
    fn climb(&self) -> Climb {
        let lfo = &self.lfo;
        let ramp = lfo.ramp;
        let opened = self.before.delay + LEAD;
        // Where the patch's rising depth passes the controls' depth. This type is only asked for a
        // climb when the depth rose during the note, which needs the patch's depth above the
        // controls'.
        let passes = ramp.waits + ramp.climbs * (lfo.octaves_at_once / lfo.octaves);
        let starts = passes.max(opened) - opened;
        let ends = ramp.waits + ramp.climbs - opened;
        let first_half = (2.0 * self.phase(starts)).floor();
        let last_half = (2.0 * self.phase(ends)).floor();
        // A count of half cycles, at least one and, for any note, at most 69 (see `MOST_PIECES`).
        let pieces = whole_count((last_half - first_half).max(0.0))
            .saturating_add(1)
            .min(MOST_PIECES);
        let mut climb = Climb {
            starts,
            ends,
            up_to: self.gathered_since_the_key(self.phase(starts)),
            first_half,
            pieces,
            reached: [0.0; MOST_PIECES + 1],
            area_at_end: lfo
                .waveform
                .exact_area(self.phase(ends), Self::k(lfo.pitch_depth_at(1.0))),
        };
        for piece in 0..pieces {
            let from = self.piece_starts(&climb, piece);
            let to = if piece + 1 == pieces {
                ends
            } else {
                self.half_cycle_time(first_half + count_to_f64(piece + 1))
            };
            climb.reached[piece + 1] = climb.reached[piece] + self.piece(from, to);
        }
        climb
    }

    /// The integral of `2^(d·s) − 1` over part of the climb lying within one half cycle of the
    /// LFO, in seconds.
    fn piece(&self, from: f64, to: f64) -> f64 {
        let lfo = &self.lfo;
        let length = to - from;
        let middle = from + length / 2.0;
        match lfo.waveform {
            LfoWaveform::Square | LfoWaveform::Random => {
                // Constant across the piece, and the depth linear in time, so the integrand is an
                // exponential of a linear function: exact.
                let held = lfo.waveform.swing(self.phase(middle));
                let rises = Self::k(lfo.octaves) / lfo.ramp.climbs;
                (Self::k(self.depth(from)) * held).exp() * exponential_run(rises * held, length)
                    - length
            }
            LfoWaveform::Sine => self.gauss_legendre(&SINE_NODES, middle, length / 2.0),
            LfoWaveform::Triangle | LfoWaveform::SawtoothDown | LfoWaveform::SawtoothUp => {
                self.gauss_legendre(&STRAIGHT_NODES, middle, length / 2.0)
            }
        }
    }

    /// Gauss–Legendre quadrature of `2^(d·s) − 1` about a middle time with a half-width.
    fn gauss_legendre(&self, nodes: &[(f64, f64)], middle: f64, half: f64) -> f64 {
        let mut total = 0.0;
        for &(node, weight) in nodes {
            for into in [middle - half * node, middle + half * node] {
                let swing = self.lfo.waveform.swing(self.phase(into));
                total += weight * (Self::k(self.depth(into)) * swing).exp_m1();
            }
        }
        total * half
    }
}

impl Climb {
    /// The piece of the climb that holds an LFO phase.
    fn piece_holding(&self, phase: f64) -> usize {
        let half = (2.0 * phase).floor() - self.first_half;
        if half <= 0.0 {
            return 0;
        }
        whole_count(half).min(self.pieces - 1)
    }
}
