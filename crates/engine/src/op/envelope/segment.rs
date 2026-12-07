//! One envelope segment: its duration, the floors that stretch it, and where it has reached at a
//! moment.

use super::dx7::{FLOOR, FULL, RISE_START, RISE_TARGET};
use super::{CLICK_BOUND, Envelope, Rate, SHORTEST_SEGMENT};
use crate::convert::{count_to_f64, whole_count};
use crate::wave::Unit;

/// A level in doublings above silence, clamped to the DX7's range.
pub(super) fn doublings_of(level: Unit) -> f64 {
    let strength = level.get();
    if strength <= 0.0 {
        return FLOOR;
    }
    (FULL + strength.log2()).clamp(FLOOR, FULL)
}

/// The lowest sample rate this project's signal path runs at, in hertz.
///
/// Used only to decide how fast an envelope may move. The step between one sample and the next is
/// what clicks, and the lower the sample rate, the further apart the samples, so the lowest rate is
/// the demanding case. 44.1 kHz is the lowest rate the instrument runs at.
const SLOWEST_ASKING_RATE: f64 = 44_100.0;

/// ln 2, for converting a rate in doublings per second to a rate of change of level.
const LN_2: f64 = std::f64::consts::LN_2;

/// A segment's natural duration, in seconds, before any floor is applied.
fn natural_duration(from: f64, to: f64, rate: Rate) -> f64 {
    if to < from {
        (from - to) / rate.doublings_per_second()
    } else if to > from {
        rise_duration(from, to, rate)
    } else {
        0.0
    }
}

/// The fastest rate of change of level anywhere in a segment, in full levels per second.
///
/// Needed because the segment is a curve. A linear segment moves at one rate throughout, so its
/// rate is distance over time. An exponential decay covers most of its distance at its start, and
/// a rise most of its distance at its end, so the steepest point must be found rather than
/// averaged. It is at the start of a decay and at the end of a rise, both closed forms rather than
/// searches.
///
/// `from` and `to` are on the DX7's scale, with the operator's output level included; `shift` is
/// that level, taken back out so that the slope is measured against the operator's own full level.
/// That keeps the click bound as conservative for a quiet operator as for a loud one: a quiet
/// operator is stretched as a loud one is.
fn steepest_slope(from: f64, to: f64, rate: Rate, shift: f64) -> f64 {
    let speed = rate.doublings_per_second();
    if to < from {
        // A decay's steepest point is its start, where the level is highest.
        speed * LN_2 * (from - shift - FULL).exp2()
    } else if to > from {
        // A rise's steepest point is its end. Its speed is multiplied by the whole number of
        // doublings remaining to `RISE_TARGET`, which is smallest at the end, but the level doubles
        // with every doubling travelled, and that dominates.
        let remaining = (RISE_TARGET - to.ceil()).max(1.0);
        speed * remaining * LN_2 * (to - shift - FULL).exp2()
    } else {
        0.0
    }
}

/// A segment's played duration, in seconds.
///
/// Two floors. A segment set faster than [`SHORTEST_SEGMENT`] is played over that time instead, on
/// the same trajectory, stretched; and a segment whose level would change by more than
/// [`CLICK_BOUND`] between two samples is stretched further, until it does not. The DX7's fastest
/// rates exceed both (its settings of 84 and above arrive inside a single block of its envelope),
/// so reproducing them exactly would cross the click bound. The bound takes precedence,
/// deliberately, at a known cost: imported patches with the very fastest segments are slightly
/// softer than on the DX7.
///
/// The second floor is the one that keeps the bound. A floor on time is a floor on the step only
/// for linear segments; an exponential decay of the same length steps several times harder at its
/// start, and the 3 ms floor alone would let the fastest settings step about 3.5% of full level
/// per sample, more than twice the bound. Stretching in time rather than capping the rate keeps
/// the DX7's trajectory, only slower.
fn played_duration(from: f64, to: f64, rate: Rate, natural: f64, shift: f64) -> f64 {
    if natural <= 0.0 {
        return 0.0;
    }
    let steepest = steepest_slope(from, to, rate, shift);
    let allowed = CLICK_BOUND * SLOWEST_ASKING_RATE;
    let stretch = if steepest > allowed {
        steepest / allowed
    } else {
        1.0
    };
    (natural * stretch).max(SHORTEST_SEGMENT)
}

/// The time a rise takes to reach each whole doubling, at a rate of one doubling per second.
///
/// A rise is a staircase of linear pieces, one per whole doubling remaining to [`RISE_TARGET`],
/// each travelled at a constant speed. So its time is a piecewise-linear function of the level
/// reached, the same function at every rate, divided by the rate. Entry `n` is the time to reach
/// doubling `6 + n`, starting from doubling 6: the sum of 1/10, 1/9, and so on, one term for each
/// band crossed.
///
/// Tabled so that a rise costs what a decay costs: finding where a rise has reached is a short
/// search and one multiplication, rather than a division for every piece passed, for every sample
/// of every operator.
const RISE_TIME: [f64; 11] = rise_times();

/// The lowest whole doubling [`RISE_TIME`] starts from.
const RISE_TIME_FROM: f64 = 6.0;

/// The entries of [`RISE_TIME`]: each band's time added to the time to reach it.
const fn rise_times() -> [f64; 11] {
    let mut times = [0.0; 11];
    let mut band = 0;
    while band + 1 < times.len() {
        times[band + 1] = times[band] + 1.0 / remaining_in_band(band);
        band += 1;
    }
    times
}

/// The whole doublings remaining to [`RISE_TARGET`] from the top of band `band` of
/// [`RISE_TIME`], which is the rise's speed within the band at one doubling per second.
const fn remaining_in_band(band: usize) -> f64 {
    RISE_TARGET - (RISE_TIME_FROM + count_to_f64(band) + 1.0)
}

/// A rise's position on [`RISE_TIME`], at a given level.
fn rise_time_at(doublings: f64) -> f64 {
    let above = (doublings - RISE_TIME_FROM).max(0.0);
    let index = whole_count(above.floor()).min(RISE_TIME.len() - 2);
    // Within a band the rise moves at one speed, so time is linear in distance.
    RISE_TIME[index] + (above - count_to_f64(index)) / remaining_in_band(index).max(1.0)
}

/// The level a rise has reached, at a given position on [`RISE_TIME`].
fn rise_point_at(time: f64) -> f64 {
    let mut index = 0usize;
    while index + 2 < RISE_TIME.len() && time >= RISE_TIME[index + 1] {
        index += 1;
    }
    RISE_TIME_FROM
        + count_to_f64(index)
        + (time - RISE_TIME[index]) * remaining_in_band(index).max(1.0)
}

/// How long a rise takes, in seconds.
///
/// A rise is not a decay in reverse, and this is where that is implemented. The DX7 moves a rising
/// envelope towards [`RISE_TARGET`] by an amount proportional to the distance remaining, but
/// recomputes the proportion only in whole doublings, so the movement is not a smooth curve
/// either. It is a staircase of linear pieces, one per doubling remaining, each travelled at a
/// constant speed. That makes it a third shape, belonging to neither family, and is why this works
/// piece by piece, through [`RISE_TIME`], rather than from a single formula.
fn rise_duration(from: f64, to: f64, rate: Rate) -> f64 {
    let at = from.max(RISE_START);
    if at >= to {
        return 0.0;
    }
    (rise_time_at(to) - rise_time_at(at)) / rate.doublings_per_second()
}

/// The level a rise from `from` towards `to` has reached after `seconds`, at a rate already
/// computed (`step`, in doublings per second), so that the audio path need not look one up.
fn rise_at_from(from: f64, to: f64, step: f64, seconds: f64) -> f64 {
    let at = from.max(RISE_START);
    if at >= to {
        return to;
    }
    rise_point_at(rise_time_at(at) + seconds * step).min(to)
}

/// One envelope segment, with its duration and trajectory computed.
#[derive(Debug, Clone, Copy)]
pub(super) struct Segment {
    /// The start level, in doublings above silence.
    from: f64,
    /// The target level, in doublings above silence.
    pub(super) to: f64,
    /// The start time, in seconds: from the note's onset for the held stages, from key release
    /// for the release stage.
    pub(super) starts: f64,
    /// The played duration, in seconds, floors included.
    pub(super) played: f64,
    /// Natural-trajectory time per second of playing: one where nothing stretched the segment,
    /// less than one where a floor did.
    stretch: f64,
    /// The rate, in doublings per second, before stretching.
    speed: f64,
}

impl Segment {
    /// A segment that takes no time and does not move.
    pub(super) const fn still(at: f64, starts: f64) -> Self {
        Self {
            from: at,
            to: at,
            starts,
            played: 0.0,
            stretch: 1.0,
            speed: 0.0,
        }
    }

    /// A segment between two equal levels, which holds for a time; see
    /// [`hold_seconds`](super::dx7::hold_seconds).
    pub(super) const fn held(at: f64, starts: f64, seconds: f64) -> Self {
        Self {
            played: seconds,
            ..Self::still(at, starts)
        }
    }

    /// Compute a segment's duration and trajectory once.
    pub(super) fn of(from: f64, to: f64, rate: Rate, starts: f64, shift: f64) -> Self {
        let natural = natural_duration(from, to, rate);
        if natural <= 0.0 {
            return Self::still(to, starts);
        }
        let played = played_duration(from, to, rate, natural, shift);
        Self {
            from,
            to,
            starts,
            played,
            stretch: natural / played,
            speed: rate.doublings_per_second(),
        }
    }

    /// The level reached, at a time measured from the segment's start.
    #[expect(
        clippy::float_cmp,
        reason = "a segment between equal levels is still; any other is a decay or a rise"
    )]
    pub(super) fn at(&self, since: f64) -> f64 {
        if self.played <= 0.0 || since >= self.played || self.from == self.to {
            return self.to;
        }
        let along = since * self.stretch;
        if self.to < self.from {
            (self.from - self.speed * along).max(self.to)
        } else {
            rise_at_from(self.from, self.to, self.speed, along).min(self.to)
        }
    }
}

/// How long the envelope takes between two levels at a given rate, in seconds.
///
/// The basic duration question, and the one anything describing a patch in seconds rather than in
/// settings must ask. The answer differs between a rise and a decay at the same rate, which is why
/// it is computed rather than read from a table of times.
#[must_use]
pub fn seconds_between(from: Unit, to: Unit, rate: Rate) -> f64 {
    let (from, to) = (doublings_of(from), doublings_of(to));
    played_duration(from, to, rate, natural_duration(from, to, rate), 0.0)
}

/// The longest a note can sound after key release, in seconds, whenever it is released.
///
/// Needed by the audio thread, which must decide how many samples a released note still needs
/// before it can be dropped. It cannot use [`tail_after`](super::tail_after), whose answer depends
/// on the moment of release; it needs one number safe for every moment. The release is longest
/// from the highest level the envelope reaches, which is the highest of levels 1 to 3.
#[must_use]
pub fn longest_tail(envelope: &Envelope) -> f64 {
    let highest = envelope.levels[..3]
        .iter()
        .map(|level| doublings_of(*level))
        .fold(FLOOR, f64::max);
    let to = doublings_of(envelope.levels[3]);
    let rate = envelope.rates[3];
    played_duration(highest, to, rate, natural_duration(highest, to, rate), 0.0)
}
