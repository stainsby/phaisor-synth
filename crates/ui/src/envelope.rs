//! See and change an operator's envelope.
//!
//! Capability `CAP.UI.OPERATOR.ENVELOPE`.
//!
//! The line is drawn from the engine's own envelope and from nowhere else, as the waveform is: an
//! approximation of the shape would look right and be wrong. Every point on the line is the level
//! `CAP.ENGINE.OP.STRENGTH` gives at that moment.
//!
//! One envelope is edited at a time, the selected operator's: six on screen at once would each be
//! too small to work with.

use crate::convert::count_to_f64;
use crate::decibels::gain_of;
use crate::graph::{Anchor, Ending, Frame};
use crate::steps::whole_step;
use std::fmt::Write as _;
use std::sync::OnceLock;

use phaisor_engine::op::{
    Envelope, Moment, Rate, envelope_level, stage_ends, tail_after, time_to_settle,
};
use phaisor_engine::wave::Unit;

#[cfg(test)]
pub(crate) mod tests;

/// How many points are computed along the line.
///
/// Enough to show the corner where two segments meet, few enough that redrawing while a control is
/// dragged stays cheap. The pitch envelope's line is drawn from as many, so the two lines have the
/// same smoothness side by side on the same screen.
pub(crate) const POINTS: usize = 400;

/// One of an envelope's four stages: a rate, and the level the envelope moves to at that rate.
///
/// The DX7's scheme, which both of a voice's envelopes follow: an operator's, which moves its
/// level, and the pitch envelope, which moves the pitch. The envelope moves to the first, second
/// and third levels in turn, and holds at the third while the key is down; at key up it moves to
/// the fourth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stage {
    First,
    Second,
    Third,
    Fourth,
}

impl Stage {
    /// The four, in order.
    pub(crate) const ALL: [Self; 4] = [Self::First, Self::Second, Self::Third, Self::Fourth];

    /// Where this stage's rate and level sit among an envelope's four, counting from zero.
    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// Which of an envelope's eight parameters a control is moving: one stage's rate or its level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// The rate at which the envelope moves to this stage's level.
    Rate(Stage),
    /// The level this stage moves to.
    Level(Stage),
}

impl Part {
    /// The eight, in the order the page numbers them: the four rates, then the four levels.
    pub(crate) const ALL: [Self; 8] = [
        Self::Rate(Stage::First),
        Self::Rate(Stage::Second),
        Self::Rate(Stage::Third),
        Self::Rate(Stage::Fourth),
        Self::Level(Stage::First),
        Self::Level(Stage::Second),
        Self::Level(Stage::Third),
        Self::Level(Stage::Fourth),
    ];

    /// Where this part's stage sits among the four, counting from zero.
    pub(crate) const fn place(self) -> usize {
        let (Self::Rate(stage) | Self::Level(stage)) = self;
        stage.index()
    }
}

/// Change one of the eight parameters, from a control value running from 0 to 1.
///
/// This cannot fail: the controls' range is the engine's range, and a value from outside it is
/// held inside it here rather than refused at the far end.
///
/// A rate is the control value spread across the DX7's hundred rate settings, and the control sets
/// the nearest of them.
///
/// A level is a position along a fader's travel, as the operator's Level is: the travel cubed is
/// the amplitude requested, so half the travel is about −18 dB and a quarter about −36 dB. The
/// level set is the nearest of the DX7's own envelope levels, through [`nearest_level`], the steps
/// an imported patch arrives on, so a level read off the screen and typed back is exactly the level
/// it was read from.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
/// uses: CAP.ENGINE.OP.STRENGTH
#[must_use]
pub(crate) fn set(envelope: &Envelope, part: Part, value: f64) -> Envelope {
    let held = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let place = part.place();
    let mut changed = *envelope;
    match part {
        Part::Level(_) => changed.levels[place] = nearest_level(held * held * held),
        Part::Rate(_) => {
            let setting = whole_step(held * 99.0, 0..=99, 0);
            changed.rates[place] = Rate::new(setting).expect("a setting at or below 99 is real");
        }
    }
    changed
}

/// Set one of the four levels from decibels typed into its reading: the nearest of the DX7's
/// envelope levels, 0 dB at most, and the lowest for anything below the lowest.
///
/// NaN leaves the envelope alone, as does a part that is not a level: there is nothing to set it
/// to.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[must_use]
pub(crate) fn set_decibels(envelope: &Envelope, part: Part, decibels: f64) -> Envelope {
    let Part::Level(stage) = part else {
        return *envelope;
    };
    if decibels.is_nan() {
        return *envelope;
    }
    let mut changed = *envelope;
    changed.levels[stage.index()] = nearest_level(gain_of(decibels.min(0.0)));
    changed
}

/// Move one of the four levels by a number of the DX7's envelope level steps, up for a positive
/// count, stopping at full level and at the lowest.
///
/// This is what a scroll wheel notch does to a level. The steps are about 1.5 dB apart, a twentieth
/// of the fader's travel near the top, so a notch that moved the travel and took the nearest level
/// would snap back to where it was. A drag takes the nearest, through [`set`], because a drag sends
/// the ring's position, not how far it moved. A part that is not a level is left alone.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[must_use]
pub(crate) fn stepped(envelope: &Envelope, part: Part, steps: isize) -> Envelope {
    /// The DX7's envelope levels as amplitudes, lowest first, each once: the DX7 plays several
    /// pairs of its level settings at one amplitude, and a notch moves to the next amplitude, not
    /// the next setting.
    static LEVELS: OnceLock<Vec<f64>> = OnceLock::new();
    let Part::Level(stage) = part else {
        return *envelope;
    };
    let levels = LEVELS.get_or_init(|| {
        let mut levels: Vec<f64> = (0..=99u8)
            .map(phaisor_patch::dx7::envelope_strength)
            .collect();
        levels.dedup();
        levels
    });
    let here = nearest_level(envelope.levels[stage.index()].get()).get();
    #[expect(
        clippy::float_cmp,
        reason = "`here` is one of `levels` exactly, as `nearest_level` returns it"
    )]
    let from = levels
        .iter()
        .position(|level| *level == here)
        .expect("`nearest_level` returns one of the DX7's levels exactly");
    let to = from.saturating_add_signed(steps).min(levels.len() - 1);
    let mut changed = *envelope;
    changed.levels[stage.index()] =
        Unit::new(levels[to]).expect("a measured strength is within nothing to full");
    changed
}

/// What one of the four levels reads: decibels below full level to 0.1 dB, or `off`.
///
/// The reading of the nearest of the DX7's envelope levels, which is the level itself for every
/// patch the screen or the import has set. Those levels are at least 1 dB apart, so a reading to
/// 0.1 dB names exactly one of them, and typed back gives it. The lowest is where the engine's
/// envelope gives silence, and reads `off`. A part that is not a level reads as an empty string.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[must_use]
pub(crate) fn level_reads(envelope: &Envelope, part: Part) -> String {
    let Part::Level(stage) = part else {
        return String::new();
    };
    let level = nearest_level(envelope.levels[stage.index()].get()).get();
    if level <= phaisor_patch::dx7::envelope_strength(0) {
        return "off".to_owned();
    }
    phaisor_patch::reading::level_decibels(level)
        .map_or_else(|| "off".to_owned(), |decibels| format!("{decibels:.1} dB"))
}

/// The nearest of the DX7's hundred envelope levels to an amplitude, nearest in decibels, through
/// [`phaisor_patch::dx7::envelope_strength`]: the conversion an imported patch goes through, so the
/// screen and the import cannot disagree.
fn nearest_level(strength: f64) -> Unit {
    Unit::new(phaisor_patch::dx7::envelope_strength(
        phaisor_patch::dx7::envelope_setting(strength),
    ))
    .expect("a measured strength is within nothing to full")
}

/// Where one of the eight parameters currently stands, as a control value from 0 to 1.
///
/// The exact inverse of [`set`], so a control put where this says shows what the patch holds: a
/// rate as its setting over 99, and a level as the position along the fader whose cube is its
/// amplitude.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[must_use]
pub(crate) fn at(envelope: &Envelope, part: Part) -> f64 {
    let place = part.place();
    match part {
        Part::Level(_) => envelope.levels[place].get().max(0.0).cbrt(),
        Part::Rate(_) => f64::from(envelope.rates[place].get()) / 99.0,
    }
}

/// How long the whole envelope lasts if the key is released the moment it has settled, in seconds.
///
/// This is what the drawing spans, so that the shape fills the panel rather than sitting in a
/// corner of it. A short envelope is given a floor so that a nearly instantaneous one is still a
/// visible shape rather than a vertical line.
///
/// A slow envelope is not cut off, however long it runs. The DX7's slowest rates take several
/// minutes, and a drawing that stopped before the audio did would say the note never falls
/// silent.
#[must_use]
pub(crate) fn whole_length(envelope: &Envelope) -> f64 {
    let release = Moment::new(released_at(envelope)).expect("a positive length is not negative");
    // Added, as the engine adds when it asks whether a note has finished, so the two agree exactly.
    // The key-up moment worked out as the whole length minus the release would put the end of the
    // release one rounding step short, and the line would stop just above zero.
    released_at(envelope) + tail_after(envelope, release)
}

/// When key up falls in the drawing: once the envelope has reached its sustain level, plus a
/// stretch at that level.
#[must_use]
pub(crate) fn released_at(envelope: &Envelope) -> f64 {
    let settled = time_to_settle(envelope);
    // A stretch at the sustain level is shown even where nothing is held, so the line has a flat
    // part showing what sounds while the key is down.
    let held = (settled * 0.35).max(0.02);
    (settled + held).max(0.06)
}

/// The level at each of a series of moments across the whole envelope, as (seconds, level).
///
/// The engine's own answer at every point. Nothing here works out the shape between two levels;
/// it asks, which matters because the segments are curves rather than straight lines.
///
/// The moments where one segment meets the next are always included: sampling at [`POINTS`]
/// evenly spaced moments misses the corners, and a drawing that rounds them off disagrees with
/// what is heard.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
/// uses: CAP.ENGINE.OP.STRENGTH
#[must_use]
pub(crate) fn strengths(envelope: &Envelope) -> Vec<(f64, f64)> {
    let length = whole_length(envelope);
    let release = released_at(envelope);

    let mut moments: Vec<f64> = (0..POINTS)
        .map(|step| length * (count_to_f64(step) / count_to_f64(POINTS - 1)))
        .collect();
    // Where each of the three key-down segments ends, so no corner is rounded off. The engine's own
    // answer, which counts a segment held between two equal levels.
    moments.extend(stage_ends(envelope));
    moments.extend([
        release,
        // The end itself, so the line always reaches the moment the note falls silent.
        length,
    ]);
    // Held inside the drawing's span rather than dropped.
    for at in &mut moments {
        *at = if at.is_finite() {
            at.clamp(0.0, length)
        } else {
            0.0
        };
    }
    moments.sort_by(f64::total_cmp);

    moments
        .into_iter()
        .map(|at| {
            let moment =
                Moment::new(at).expect("a moment within a positive length is not negative");
            let released = if at >= release {
                Some(Moment::new(release).expect("a positive length is not negative"))
            } else {
                None
            };
            (at, envelope_level(envelope, moment, released))
        })
        .collect()
}

/// Draw the envelope as a line, with the point the key comes up marked.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
/// uses: CAP.ENGINE.OP.STRENGTH
#[must_use]
pub(crate) fn draw(envelope: &Envelope, width: f64, height: f64) -> String {
    let values = strengths(envelope);
    let length = whole_length(envelope);
    let frame = Frame::inside(width, height);
    let across = |at: f64| frame.across(along(at, length));

    let mut svg = frame.open("envelope");
    svg.push_str(&time_axis(length, &frame));

    // Key up, drawn as a marked line with its label, because everything to the right of it is what
    // happens after the player has released the key.
    svg.push_str(&key_up_mark(across(released_at(envelope)), &frame));

    // The line runs on to the right-hand edge, flat at the envelope's final level, where it stays:
    // the axis always shows at least ten seconds, so a shorter envelope would otherwise stop
    // part-way across.
    frame.line(
        &mut svg,
        "envelope-line",
        values
            .iter()
            .map(|&(at, value)| (across(at), frame.up(value))),
        Ending::HeldToEdge,
    );
    svg.push_str("</svg>");
    svg
}

/// The decades the time axis is marked at, in seconds, and what each is called.
///
/// The DX7's useful range. An envelope here can settle in three milliseconds or take half a
/// minute, and these five show which without reading a number off a dial.
pub(crate) const DECADES: [(f64, &str); 5] = [
    (0.001, "1ms"),
    (0.01, "10ms"),
    (0.1, "100ms"),
    (1.0, "1s"),
    (10.0, "10s"),
];

/// The shortest moment the axis shows, in seconds.
///
/// A logarithmic axis has no place for zero, and a note begins at zero. The start of the note is
/// drawn at the left-hand edge, which is where any moment shorter than this lands. A millisecond is
/// far shorter than the fastest segment this instrument can make, so nothing real is lost off the
/// end.
pub(crate) const AXIS_STARTS_AT: f64 = 0.001;

/// The shortest the axis ever runs to, in seconds.
///
/// So that two patches can be compared: an axis that ended wherever each envelope ended would draw
/// a fast envelope and a slow one identically. It is stretched past this only where an envelope
/// runs longer.
pub(crate) const AXIS_RUNS_TO: f64 = 10.0;

/// Where a moment falls across the axis, from 0 at the left-hand edge to 1 at the right.
///
/// Logarithmic, because this instrument's envelopes run from a few milliseconds to tens of seconds.
/// On a linear axis scaled for a long one, a short one is drawn inside its first pixel; scaled for
/// a short one, a long one runs off the end. Every decade gets the same width instead.
#[must_use]
pub(crate) fn along(at: f64, length: f64) -> f64 {
    let ends_at = length.max(AXIS_RUNS_TO);
    let first = AXIS_STARTS_AT.log10();
    let last = ends_at.log10();
    if last <= first {
        return 0.0;
    }
    ((at.max(AXIS_STARTS_AT).log10() - first) / (last - first)).clamp(0.0, 1.0)
}

/// Key up: a vertical line through the picture with its label above the top.
///
/// Used by both graphs, the amplitude envelope's and the pitch envelope's, so that the two, one
/// above the other, cannot mark the same moment two different ways. The label is centred above the
/// picture, clear of the envelope's own line, and kept clear of both ends of the picture, where it
/// would otherwise be cut in half.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[must_use]
pub(crate) fn key_up_mark(mark: f64, frame: &Frame) -> String {
    /// Half the width of the "key up" label at its font size.
    const HALF_THE_WORDS: f64 = 13.0;
    let mut svg = String::with_capacity(256);
    frame.vertical(&mut svg, "released", mark);
    let (left, right) = (frame.left(), frame.right());
    let at = mark.clamp(
        left + HALF_THE_WORDS,
        (right - HALF_THE_WORDS).max(left + HALF_THE_WORDS),
    );
    let _ = write!(
        svg,
        r#"<text class="keyup-label" x="{at:.1}" y="{:.1}" text-anchor="middle">key up</text>"#,
        frame.top() - 1.0
    );
    svg
}

/// The gridlines and labels of the time axis.
///
/// Shared with the pitch envelope's drawing, so that the two graphs cannot disagree about time.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[must_use]
pub(crate) fn time_axis(length: f64, frame: &Frame) -> String {
    let mut svg = String::with_capacity(1_024);
    let last = DECADES.len() - 1;
    for (which, (at, name)) in DECADES.iter().enumerate() {
        let place = along(*at, length);
        // A decade the axis does not reach is left off rather than drawn on its edge, where it
        // would say the line ends there.
        if place >= 1.0 && which != last {
            continue;
        }
        let x = frame.across(place);
        frame.vertical(&mut svg, "tick", x);
        // The first and last stay inside the picture rather than hanging off its ends.
        let anchor = match which {
            0 => Anchor::Start,
            n if n == last => Anchor::End,
            _ => Anchor::Middle,
        };
        frame.axis_label(&mut svg, x, anchor, name);
    }
    svg
}
