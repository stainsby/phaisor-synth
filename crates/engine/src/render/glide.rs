//! Portamento and the instrument-wide pitch offset, delivered as a phase offset.

/// The most linear pieces between a block's start and any one moment: the glide's arrival, the
/// ramp's end, and each semitone a glissando crosses.
///
/// A bound on the work, not on the span integrated: the last piece runs to the moment asked for
/// whatever lies between. Only a glissando crossing more than 60 semitones from the block's start
/// reaches it, which at 5 ms per octave, the instrument's fastest glide, takes a block longer than
/// 25 ms: 512 samples below 20 kHz. The last piece then holds the semitone at its middle across
/// the steps it spans.
pub(super) const MOST_PIECES: usize = 64;

/// A note's portamento and the instrument-wide pitch offset (pitch bend and master tuning) for one
/// block, as the renderer needs them.
///
/// The renderer is given the note's own frequency and this, rather than a changed frequency.
/// Multiplying the frequency by the glide's position once per block holds it constant for the
/// block and steps it at the boundary, and a phase computed as frequency times time then jumps
/// there by the step times the note's whole duration: crackling, measured as a discontinuity at the
/// block boundary 22,000 times the signal's own smoothness. As a phase offset computed afresh at
/// every value, on the path the LFO's pitch modulation and the pitch envelope take, the glide has
/// no boundary to step at.
///
/// Every field is finite. All zero, as in [`PitchGlide::STILL`], changes nothing by a bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchGlide {
    /// How far the note's pitch still is from its target, in octaves, at the block's first value;
    /// either sign. Zero means it has arrived.
    pub remaining: f64,
    /// How much of that is covered each second, with the sign that moves `remaining` towards zero.
    /// Zero where nothing is gliding.
    pub per_second: f64,
    /// The phase offset, in seconds, the glide and the pitch offset have added to every operator
    /// before this block.
    ///
    /// The renderer keeps no state between blocks, so the caller carries this from block to block
    /// by [`PitchGlide::phase_offset_at`]; it is what makes the phase continuous across a boundary
    /// rather than only within a block.
    pub phase_offset: f64,
    /// The instrument-wide pitch offset at the block's first value, in octaves.
    ///
    /// Ramped to [`Self::offset_to`] across the block rather than applied whole. The pitch wheel
    /// sends a message every few milliseconds and the audio thread reads it once per block, so a
    /// factor applied for a whole block steps at the boundary as an unramped glide does: measured
    /// at 600 times the signal's own smoothness at a realistic wheel speed. The ramp costs one
    /// block of latency, about 11 ms.
    pub offset_from: f64,
    /// The instrument-wide pitch offset at the block's last value, in octaves.
    pub offset_to: f64,
    /// The block's duration, in seconds, over which the ramp runs. Zero or less applies
    /// [`Self::offset_to`] at once.
    pub ramp_duration: f64,
    /// Whether the glide steps through the semitones rather than gliding continuously.
    ///
    /// The frequency holds at each semitone and jumps to the next, a change of frequency and not of
    /// phase, so the phase stays continuous through it.
    pub glissando: bool,
}

impl PitchGlide {
    /// A note that is not gliding, at concert pitch with no pitch bend. Every value it returns is
    /// exactly zero.
    pub const STILL: Self = Self {
        remaining: 0.0,
        per_second: 0.0,
        phase_offset: 0.0,
        offset_from: 0.0,
        offset_to: 0.0,
        ramp_duration: 1.0,
        glissando: false,
    };

    /// Whether this changes no phase at all, which keeps a note at rest unchanged to the bit.
    #[must_use]
    pub fn changes_nothing(&self) -> bool {
        self.remaining == 0.0
            && self.phase_offset == 0.0
            && self.offset_from == 0.0
            && self.offset_to == 0.0
    }

    /// The instrument-wide pitch offset, in octaves, `seconds` into the block.
    ///
    /// Held at each end rather than extrapolated, so the values the decimation filter reads either
    /// side of the block are the ones the neighbouring blocks produce.
    #[expect(
        clippy::float_cmp,
        reason = "an offset that does not move is returned as it is, without arithmetic"
    )]
    fn offset_at(&self, seconds: f64) -> f64 {
        if self.offset_from == self.offset_to {
            return self.offset_to;
        }
        let part = if self.ramp_duration > 0.0 {
            (seconds / self.ramp_duration).clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.offset_from + (self.offset_to - self.offset_from) * part
    }

    /// How far the glide still is from the note, in octaves, `seconds` into the block, as it is
    /// heard: rounded to the nearest semitone for glissando, which steps the glide alone and not
    /// the pitch bend.
    ///
    /// Portamento stops at its target rather than overshooting, from whichever side it approaches.
    /// Arrival is decided by the direction of travel, not by where the block started, so the answer
    /// is right before the block as well as after it; the caller keeps the glide for one block
    /// after it arrives so that the filter's look-back is answered correctly.
    fn travelled_at(&self, seconds: f64) -> f64 {
        let moved = self.remaining - self.per_second * seconds;
        let arrived = self.per_second != 0.0 && moved * self.per_second <= 0.0;
        let remaining = if arrived { 0.0 } else { moved };
        if self.glissando {
            (remaining * 12.0).round() / 12.0
        } else {
            remaining
        }
    }

    /// The note's pitch offset, in octaves, at each end of a piece from `from` to `to` over which
    /// it is linear: the glide plus the instrument-wide offset, which add because both are in
    /// octaves.
    ///
    /// For glissando the semitone a piece holds is read at its middle and only the
    /// instrument-wide offset at its ends. A piece ends where the glide steps, exactly where
    /// rounding to the nearest semitone is ambiguous: rounding there can return the semitone on
    /// the far side of the step, and the piece would then be integrated as a slide between two
    /// semitones rather than a held one.
    fn ends_of_piece(&self, from: f64, to: f64) -> (f64, f64) {
        if self.glissando {
            let held = self.travelled_at(f64::midpoint(from, to));
            (held + self.offset_at(from), held + self.offset_at(to))
        } else {
            (
                self.travelled_at(from) + self.offset_at(from),
                self.travelled_at(to) + self.offset_at(to),
            )
        }
    }

    /// What the piece from `from` to `to` adds to the phase offset, in seconds: the integral of the
    /// frequency ratio less one across it, in closed form.
    fn area_of_piece(&self, from: f64, to: f64) -> f64 {
        let (here, there) = self.ends_of_piece(from, to);
        let length = to - from;
        let slope = if length == 0.0 {
            0.0
        } else {
            (there - here) / length
        };
        glided_area(here, -slope, length)
    }

    /// The phase offset the glide and the pitch offset have added to every operator, in seconds,
    /// `seconds` into the block.
    ///
    /// An integral of frequency ratio, the same for the whole voice, which the caller multiplies by
    /// an operator's frequency to get cycles. Computed in closed form, piece by linear piece,
    /// rather than by summing steps. The caller carrying the note to the next block asks here once
    /// a block; the renderer, which asks at every value, walks the same pieces once a block and
    /// adds them in the same order, so the two give the same value to the bit and cannot disagree
    /// at a boundary.
    ///
    /// `seconds` may be negative: the decimation filter looks back before the block's first sample,
    /// and answering there with a constant rather than where the pitch was would put an error in
    /// the filter's tail that changes from block to block.
    ///
    /// Each call walks the pieces from the block's start, at most 64 of them, so it suits asking a
    /// few times a block, not at every sample.
    #[must_use]
    pub fn phase_offset_at(&self, seconds: f64) -> f64 {
        if self.changes_nothing() || seconds == 0.0 || !seconds.is_finite() {
            return self.phase_offset;
        }
        self.phase_offset + Pieces::towards(self, seconds).added_at(self, seconds)
    }

    /// The next moment after `from` and short of `until` at which the offset stops being linear:
    /// where the glide arrives, where the instrument-wide ramp ends, and each semitone a glissando
    /// crosses. `None` where nothing changes before `until`.
    #[expect(
        clippy::float_cmp,
        reason = "a ramp whose two ends are the same value has no ends to stop at"
    )]
    fn next_change_after(&self, from: f64, until: f64) -> Option<f64> {
        let forwards = until > from;
        let mut next = None;
        let mut consider = |moment: f64| {
            let limit = next.unwrap_or(until);
            let nearer = if forwards {
                moment > from && moment < limit
            } else {
                moment < from && moment > limit
            };
            if nearer {
                next = Some(moment);
            }
        };
        if self.per_second != 0.0 {
            consider(self.remaining / self.per_second);
        }
        if self.offset_from != self.offset_to {
            consider(0.0);
            consider(self.ramp_duration);
        }
        if self.glissando && self.per_second != 0.0 {
            // The next step is found from the glide's position, not from its rounded pitch. A
            // piece ends exactly on a step, where the rounded pitch can be the semitone being left;
            // the step found from it is then `from` itself, and the piece runs on to `until`.
            let position = (self.remaining - self.per_second * from) * 12.0;
            let falling = (self.per_second > 0.0) == forwards;
            // The nearest half semitone strictly beyond the position, in the direction it moves.
            let (edge, onwards) = if falling {
                ((position - 0.5).ceil() - 0.5, -1.0)
            } else {
                ((position + 0.5).floor() + 0.5, 1.0)
            };
            let moment = |edge: f64| (self.remaining - edge / 12.0) / self.per_second;
            consider(moment(edge));
            // Where `from` is the step just reached, rounding can put that step's moment back on
            // `from`, which `consider` rejects; the step after it is then the next.
            consider(moment(edge + onwards));
            // Past the arrival the search goes on finding steps, and each piece holds zero.
            // Stopping it there would merge those pieces and change how a moving pitch bend's
            // integral rounds, in the last bits of the samples; walked once a block, they cost
            // little.
        }
        next
    }
}

#[cfg(test)]
thread_local! {
    /// How many walks of a glide's pieces from a block's start ([`Pieces::towards`]) this thread
    /// has made. The walk is the cost of a phase offset, and the value is the same whichever path
    /// answers, so the count is how a test sees that the renderer walks a block's glide once each
    /// way rather than at every value.
    pub(super) static WALKS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

/// A glide's whole linear pieces from the block's start towards a moment, each integrated once,
/// with the running total of what they add.
#[derive(Debug)]
struct Pieces {
    /// Where each whole piece ends, in the order walked: rising when walked forwards, falling when
    /// walked back.
    ends: [f64; MOST_PIECES - 1],
    /// What the pieces add to the phase offset from the block's start to the end of each, in
    /// seconds: running totals, added in the order walked.
    totals: [f64; MOST_PIECES - 1],
    /// How many whole pieces there are.
    count: usize,
}

impl Pieces {
    /// No whole pieces: every moment falls in the first piece.
    const NONE: Self = Self {
        ends: [0.0; MOST_PIECES - 1],
        totals: [0.0; MOST_PIECES - 1],
        count: 0,
    };

    /// The whole pieces of `glide` from the block's start towards `until`, which is not zero: each
    /// piece that ends short of `until`, up to one fewer than [`MOST_PIECES`]. The piece a moment
    /// falls in is not among them; [`Self::added_at`] adds it, as the last of the integration.
    fn towards(glide: &PitchGlide, until: f64) -> Self {
        #[cfg(test)]
        WALKS.with(|walks| walks.set(walks.get() + 1));
        let mut pieces = Self::NONE;
        let mut total = 0.0;
        let mut from = 0.0;
        while pieces.count < MOST_PIECES - 1
            && let Some(to) = glide.next_change_after(from, until)
        {
            total += glide.area_of_piece(from, to);
            pieces.ends[pieces.count] = to;
            pieces.totals[pieces.count] = total;
            pieces.count += 1;
            from = to;
        }
        pieces
    }

    /// What `glide` adds to the phase offset from the block's start to `seconds`: the running total
    /// to the last whole piece ending short of `seconds`, and the part of the piece it falls in.
    ///
    /// `seconds` lies on the side of the block's start these pieces were walked towards, and no
    /// further than they were walked. Every whole piece ending short of it is then the one a walk
    /// towards `seconds` itself finds, so the sum is that walk's, addition for addition.
    fn added_at(&self, glide: &PitchGlide, seconds: f64) -> f64 {
        let ends = &self.ends[..self.count];
        let short = if seconds > 0.0 {
            ends.partition_point(|&end| end < seconds)
        } else {
            ends.partition_point(|&end| end > seconds)
        };
        let (start, before) = match short.checked_sub(1) {
            Some(last) => (ends[last], self.totals[last]),
            None => (0.0, 0.0),
        };
        before + glide.area_of_piece(start, seconds)
    }
}

/// A glide prepared for one block: its pieces walked once each way from the block's start, as far
/// as the block's values reach, so that the phase offset at each value adds only the piece the
/// value falls in.
///
/// [`PitchGlide::phase_offset_at`] walks from the block's start at every call. A glissando at the
/// fastest glide crosses about 25 semitones in a 512-sample block at 48 kHz, each a piece, and the
/// renderer asks at each of the block's 2,109 values at the default setting and 8,433 at 16×.
/// Measured on 2026-12-05 on an AMD Ryzen 9 5950X, optimised, one voice, 512-sample blocks at
/// 48 kHz: walked at every value, a glissando at 5 ms per octave cost 0.75 to 0.85 ms a block more
/// than the same glide as portamento at the default setting and 3.1 to 3.4 ms more at 16×, against
/// the 10.67 ms the block lasts. Walked once a block, it costs 23 to 47 µs more at the default
/// setting and 114 to 214 µs more at 16×. The same pieces are added in the same order, so every
/// value is the one `phase_offset_at` gives, to the bit.
#[derive(Debug)]
pub(super) struct PreparedGlide {
    glide: PitchGlide,
    /// The pieces from the block's start towards [`Self::latest`].
    later: Pieces,
    /// The pieces from the block's start back towards [`Self::earliest`], which the decimation
    /// filter reads before the block.
    earlier: Pieces,
    /// The earliest moment walked to, in seconds from the block's start; zero or less.
    earliest: f64,
    /// The latest moment walked to, in seconds from the block's start; zero or more.
    latest: f64,
}

impl PreparedGlide {
    /// `glide` prepared for values from `earliest` to `latest` seconds from the block's start.
    pub(super) fn new(glide: PitchGlide, earliest: f64, latest: f64) -> Self {
        let (earliest, latest) = (earliest.min(0.0), latest.max(0.0));
        let walk = |until: f64| {
            if glide.changes_nothing() || until == 0.0 || !until.is_finite() {
                Pieces::NONE
            } else {
                Pieces::towards(&glide, until)
            }
        };
        Self {
            glide,
            later: walk(latest),
            earlier: walk(earliest),
            earliest,
            latest,
        }
    }

    /// The phase offset at `seconds` from the block's start: [`PitchGlide::phase_offset_at`]'s
    /// value, to the bit. A moment outside the span prepared is answered by that function itself.
    pub(super) fn phase_offset_at(&self, seconds: f64) -> f64 {
        let glide = &self.glide;
        if glide.changes_nothing() || seconds == 0.0 || !seconds.is_finite() {
            return glide.phase_offset;
        }
        let pieces = if seconds > 0.0 && seconds <= self.latest {
            &self.later
        } else if seconds < 0.0 && seconds >= self.earliest {
            &self.earlier
        } else {
            return glide.phase_offset_at(seconds);
        };
        glide.phase_offset + pieces.added_at(glide, seconds)
    }
}

/// `∫₀ᵗ (2^(start − per_second·u) − 1) du`, with `t` = `until`: what a glide starting `start`
/// octaves away and closing at `per_second` adds to the phase, in seconds, over a note at its own
/// pitch.
fn glided_area(start: f64, per_second: f64, until: f64) -> f64 {
    /// Below this many nepers of travel the closed form cancels, and the series is used.
    const SERIES_BELOW: f64 = 1e-6;
    if until == 0.0 {
        return 0.0;
    }
    let travelled = per_second * until * std::f64::consts::LN_2;
    // The closed form divides a difference of two nearly equal powers by a rate near zero. When the
    // line barely moves the numerator cancels to zero and the denominator does not, giving
    // `-until`: the wrong sign and a thousand times too large, and a click where a glide arrives,
    // because the rest of that block is a line that does not move. The first two terms of the
    // series are exact to double precision here and do not cancel.
    if travelled.abs() < SERIES_BELOW {
        let level = start.exp2();
        return (level - 1.0) * until - level * travelled * until / 2.0;
    }
    let ended = start - per_second * until;
    (ended.exp2() - start.exp2()) / (-per_second * std::f64::consts::LN_2) - until
}
