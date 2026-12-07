//! The routing drawn as a picture: the boxes where the layout puts them, the connections between
//! them, and what each box shows inside. Each element carries what it stands for, so the picture
//! can be read back as data.

use std::fmt::Write as _;

use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};

use super::{PANEL_GAPS, PICTURE_GAPS, Placed, layout_with};

/// Draw the six operators, the connections between them, and which are carriers.
///
/// The boxes carry no text: the frequency ratio is on the Pitch control, in three bands, for the
/// operator being edited. The operator's number is in each box's tooltip.
///
/// Every element carries what it stands for. A box has `data-op`, a connection has `data-modulates`,
/// and a carrier has `data-carrier`. The interface uses those to know what was clicked; a test uses
/// them to read the picture back as data. Both are the same reading.
///
/// implements: CAP.UI.ALGORITHM.WIRE
/// uses: CAP.ENGINE.GRAPH.CONNECT
#[must_use]
pub fn draw(
    algorithm: &Algorithm,
    present: [bool; OPERATORS],
    with_feedback: [bool; OPERATORS],
    width: f64,
    height: f64,
) -> String {
    draw_at(
        algorithm,
        present,
        with_feedback,
        width,
        height,
        Purpose::ToWorkOn,
    )
}

/// What a wiring picture is for.
///
/// The two differ in what the player can do with the picture, not in what it shows. The one on the
/// panel is edited by hand, so every connection carries an invisible band wide enough to hit,
/// every icon in a box carries a hit area, and the boxes stand further apart. The one inside the
/// algorithm picker is a picture of a choice: the whole button is what is pressed, and a drag
/// handle on it would catch a click meant for the button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// The picture on the panel, which is edited by hand.
    ToWorkOn,
    /// A small picture of one algorithm, inside a button that chooses it.
    ToChooseFrom,
}

/// Draw one algorithm small, as the picture inside the button that chooses it.
///
/// The picture comes from the engine's own table and is not drawn by hand, which is why it can be
/// trusted: a second, hand-drawn set of thirty-two would be thirty-two more chances to misstate
/// what an algorithm does. It is the same drawing the panel shows, at a size that fits a button and
/// with nothing on it to grab.
///
/// implements: CAP.UI.ALGORITHM.WIRE
/// uses: CAP.ENGINE.GRAPH.CONNECT
#[must_use]
pub(crate) fn draw_icon(
    algorithm: &Algorithm,
    with_feedback: [bool; OPERATORS],
    width: f64,
    height: f64,
) -> String {
    draw_at(
        algorithm,
        [true; OPERATORS],
        with_feedback,
        width,
        height,
        Purpose::ToChooseFrom,
    )
}

fn draw_at(
    algorithm: &Algorithm,
    present: [bool; OPERATORS],
    // One answer per operator: feedback is an amount on each operator here, so any number of them
    // can have some at once.
    with_feedback: [bool; OPERATORS],
    width: f64,
    height: f64,
    purpose: Purpose,
) -> String {
    let icon = purpose == Purpose::ToChooseFrom;
    let placed = layout_with(
        algorithm,
        present,
        width,
        height,
        if icon { PICTURE_GAPS } else { PANEL_GAPS },
    );
    let view = if icon {
        cropped(&placed, width, height)
    } else {
        (0.0, 0.0, width, height)
    };

    let mut svg = String::with_capacity(4_096);
    let _ = write!(
        svg,
        // One line: a raw string takes a trailing backslash literally, so wrapping it would put a
        // stray `\` inside the opening tag.
        // `YMax` aligns the picture to the bottom of its tile rather than centring it. The picture
        // is only as tall as the algorithm needs and its tile is fixed, so a shallow algorithm
        // leaves room over; centred, the bottom row, nearest the output, would float mid-panel.
        // The spare room goes to the top, where operators not yet added would go.
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.1} {:.1} {:.1} {:.1}" preserveAspectRatio="xMidYMax meet" class="{}">"#,
        view.0,
        view.1,
        view.2,
        view.3,
        if icon { "algo-icon" } else { "algorithm" }
    );

    // Connections first, so a box always sits on top of anything passing behind it.
    draw_connections(&mut svg, algorithm, present, &placed, purpose);

    // No feedback loop is drawn outside the boxes: feedback is a mark inside the operator's own
    // box, beside the speaker.
    for which in Operator::ALL {
        let Some(place) = placed_at(&placed, which) else {
            continue;
        };
        draw_box(
            &mut svg,
            &place,
            algorithm.is_carrier(which),
            with_feedback[which.index()],
            purpose,
        );
    }

    svg.push_str("</svg>");
    svg
}

/// One operator's box, wherever the layout put it.
///
/// Looked up rather than indexed. Only the operators present are placed, so a position in the list
/// is not an operator's number, and indexing by the number would draw every operator after the
/// first gap in the wrong place.
fn placed_at(placed: &[Placed], which: Operator) -> Option<Placed> {
    placed.iter().find(|p| p.which == which).copied()
}

/// The part of the drawing a small picture shows: its boxes and a narrow edge, as left, top, width
/// and height.
///
/// A small picture is cropped to what it draws. The layout places boxes at a fixed width inside the
/// space it is given, so an algorithm two operators wide drawn in a six-wide space would be two
/// small boxes in a mostly empty button. Cropping to the boxes makes every picture fill its button
/// whatever the algorithm's shape.
fn cropped(placed: &[Placed], width: f64, height: f64) -> (f64, f64, f64, f64) {
    let edge = 4.0;
    let left = placed.iter().map(|p| p.x).fold(f64::MAX, f64::min) - edge;
    // Nothing extends past a box's right edge: feedback is shown by a mark inside the box.
    let right = placed.iter().map(Placed::right).fold(f64::MIN, f64::max) + edge;
    let top = placed.iter().map(|p| p.y).fold(f64::MAX, f64::min) - edge;
    let bottom = placed.iter().map(|p| p.y + p.tall).fold(f64::MIN, f64::max) + edge;
    if left < right && top < bottom {
        (left, top, right - left, bottom - top)
    } else {
        (0.0, 0.0, width, height)
    }
}

/// Draw every connection between two operators present.
fn draw_connections(
    svg: &mut String,
    algorithm: &Algorithm,
    present: [bool; OPERATORS],
    placed: &[Placed],
    purpose: Purpose,
) {
    let here = |op: Operator| present[op.index()];
    for from in Operator::ALL {
        for to in Operator::ALL {
            if !algorithm.modulates(from, to) || !here(from) || !here(to) {
                continue;
            }
            let (Some(a), Some(b)) = (placed_at(placed, from), placed_at(placed, to)) else {
                continue;
            };
            let (x1, y1) = (a.centre_x(), a.y + a.tall);
            let (x2, y2) = (b.centre_x(), b.y);
            // Down, across, and down again: a modulator directly over its target gets a plain
            // vertical line, and one off to the side gets a corner. Not a curve: with the rows
            // packed, a curve has only about twelve units of height, and between two boxes side by
            // side it would come out as a flat wedge that reads as a torn corner.
            let midway = f64::midpoint(y1, y2);
            // Two paths per connection: one to see, one to hit. Between six stacked operators a
            // connection is a few units long, and the drawing is then scaled down to fit the
            // panel, so what the player has to hit is a handful of screen pixels. The answer is a
            // target wider than the line, not a taller panel or smaller boxes.
            //
            // The hit path is invisible and carries no ink; the boxes are drawn after it, so where
            // they overlap the boxes take the click, which stops a wide target swallowing the
            // drags that start a connection.
            let path = format!(
                "M{x1:.1} {y1:.1} L{x1:.1} {midway:.1} L{x2:.1} {midway:.1} L{x2:.1} {y2:.1}"
            );
            if purpose == Purpose::ToChooseFrom {
                let _ = write!(svg, r#"<path class="wire-line" d="{path}"/>"#);
            } else {
                let _ = write!(
                    svg,
                    r#"<g class="wire" data-modulates="{}-{}"><path class="wire-grab" d="{path}"/><path class="wire-line" d="{path}"/></g>"#,
                    from.get(),
                    to.get()
                );
            }
        }
    }
}

/// Draw one operator's box, with what it shows inside: whether it is a carrier and whether it has
/// feedback.
fn draw_box(svg: &mut String, place: &Placed, carrier: bool, has_feedback: bool, purpose: Purpose) {
    // `data-feedback` states feedback in the picture itself, as `data-carrier` states a carrier:
    // an icon drawn only by a class on a path cannot be read back, so whether what is drawn is
    // what is playing could not be checked for feedback.
    let _ = write!(
        svg,
        r#"<g class="op" data-op="{}"{}{}>"#,
        place.which,
        if carrier {
            r#" data-carrier="yes""#
        } else {
            ""
        },
        if has_feedback {
            r#" data-feedback="yes""#
        } else {
            ""
        }
    );
    let _ = write!(
        svg,
        r#"<rect class="op-box" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" rx="4"/>"#,
        place.x, place.y, place.wide, place.tall
    );
    // Inside the box: the feedback mark and the speaker, which also switches the carrier, and
    // nothing else, since only those differ from box to box. The operator's number is in the
    // tooltip.
    if purpose == Purpose::ToChooseFrom {
        draw_dots(svg, place, carrier, has_feedback);
    } else {
        let _ = write!(
            svg,
            "<title>Op {}{}</title>",
            place.which,
            if carrier { ", carrier" } else { "" }
        );
        let icons = Icons::in_box(place);
        draw_feedback_mark(svg, place, &icons, has_feedback);
        draw_speaker(svg, place, &icons, carrier);
    }
    svg.push_str("</g>");
}

/// The two dots inside a box in a small picture: magenta for feedback, yellow for a carrier.
///
/// Drawn only where they are on: a picture this size has no room for a faint one. As large as the
/// box will hold without reaching its edge; much smaller and they read as specks.
fn draw_dots(svg: &mut String, place: &Placed, carrier: bool, has_feedback: bool) {
    let middle_y = place.y + place.tall / 2.0;
    // The two dots and the gap between them have to fit across the box, so the width limits them
    // before the height does on algorithms whose boxes are narrow.
    let dot = (place.tall * 0.34).min(place.wide * 0.19).max(1.2);
    // Each keeps its own position whether the other is drawn or not, where the feedback mark and
    // the speaker sit in the panel's box: feedback on the left, carrier on the right.
    let gap = dot * 1.3;
    for (on, class, at) in [
        (has_feedback, "op-dot-feedback", -gap),
        (carrier, "op-dot-carrier", gap),
    ] {
        if !on {
            continue;
        }
        let _ = write!(
            svg,
            r#"<circle class="{class}" cx="{:.1}" cy="{middle_y:.1}" r="{dot:.1}"/>"#,
            place.centre_x() + at,
        );
    }
}

/// Where the two icons inside a box on the panel sit, and how large they are drawn.
///
/// Feedback as a circular arrow in magenta, and the carrier as a speaker in yellow.
///
/// Both are drawn whether on or off, faint when off. That makes the speaker a switch rather than a
/// label (an icon that appears only once something is true cannot be pressed to make it true), and
/// the feedback mark has the same treatment so the two read as a pair.
///
/// Each has a hit area the height of the box behind it, because each is a dozen pixels across in a
/// drawing the window then scales down, as every connection has.
struct Icons {
    /// The middle of the box, down.
    middle_y: f64,
    /// The icon size, from which both icons are drawn.
    glyph: f64,
    /// Half the height of the speaker's body, from which the speaker and the ring are drawn.
    box_half: f64,
    /// The centre of the feedback mark, across.
    feedback_x: f64,
    /// The centre of the speaker, across.
    speaker_x: f64,
}

impl Icons {
    /// The icons inside `place`.
    fn in_box(place: &Placed) -> Self {
        let glyph = (place.tall * 0.34).clamp(5.0, 11.0);
        // How far apart the two icons sit, measured from the box rather than from the icons, so
        // they stand well apart; a box is more than twice as wide as it is tall, so the room is
        // there. Held off the box's own edges by an icon's width, so that a squeezed box does not
        // push either icon through the side.
        let apart = (place.wide * 0.24)
            .max(glyph * 1.35)
            .min((place.wide / 2.0 - glyph * 1.15).max(glyph * 1.15));
        Self {
            middle_y: place.y + place.tall / 2.0,
            glyph,
            box_half: glyph * 2.0 / 3.8,
            feedback_x: place.centre_x() - apart,
            speaker_x: place.centre_x() + apart,
        }
    }
}

/// The feedback mark inside a box on the panel, bright where the operator has feedback and faint
/// where it has none.
fn draw_feedback_mark(svg: &mut String, place: &Placed, icons: &Icons, on: bool) {
    let Icons {
        middle_y,
        glyph,
        box_half,
        feedback_x,
        ..
    } = *icons;
    // A hit area that does nothing of its own: pressing anywhere inside a box is pressing that box,
    // and feedback is set by the operator's Feedback dial, not from the box.
    let _ = write!(
        svg,
        r#"<rect class="op-mark-hit" data-op="{}" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}"/>"#,
        place.which,
        feedback_x - glyph,
        place.y,
        glyph * 2.0,
        place.tall,
    );
    // A ring with a gap at the top and an arrowhead on the gap's right end, pointing into the gap,
    // turning anticlockwise.
    //
    // Every point is worked out from the centre, and the ring is drawn as three arcs of a third of
    // a turn each, which no pair of arc flags can read two ways. Two endpoints and a radius
    // describe two possible circles, and leaving the choice to the renderer can put the ring off
    // centre. Large and thick, because at an icon this size a hairline reads as a smudge.
    let radius = box_half * 1.9;
    let at_angle = |degrees: f64| {
        let turn = degrees.to_radians();
        (
            feedback_x + radius * turn.cos(),
            middle_y - radius * turn.sin(),
        )
    };
    // From 120 degrees round to 60, the long way: down the left, along the bottom and up the
    // right, which is anticlockwise on screen. The gap is the 60 degrees across the top.
    let (start_x, start_y) = at_angle(120.0);
    let mut ring = format!("M{start_x:.1} {start_y:.1}");
    for degrees in [180.0, 300.0, 60.0] {
        let (x, y) = at_angle(degrees);
        let _ = write!(ring, " A {radius:.1} {radius:.1} 0 0 0 {x:.1} {y:.1}");
    }
    let faint = if on { "" } else { " off" };
    let _ = write!(svg, r#"<path class="op-feedback{faint}" d="{ring}"/>"#);
    // The arrowhead sits on the end of the ring and points in the direction of travel. Its
    // direction is the tangent there, computed rather than guessed, so it cannot end up pointing
    // backwards if the gap moves.
    let (tip_from_x, tip_from_y) = at_angle(60.0);
    let head = radius * 1.05;
    // The tangent where the ring ends, in the direction it is travelling: for an angle rising
    // anticlockwise on the screen that is minus the sine and minus the cosine.
    let ending = 60.0_f64.to_radians();
    let (along_x, along_y) = (-ending.sin(), -ending.cos());
    let (across_x, across_y) = (-along_y, along_x);
    let _ = write!(
        svg,
        r#"<path class="op-feedback-head{faint}" d="M{:.1} {:.1} L{:.1} {:.1} L{:.1} {:.1} Z"/>"#,
        tip_from_x + along_x * head,
        tip_from_y + along_y * head,
        tip_from_x + across_x * head * 0.55,
        tip_from_y + across_y * head * 0.55,
        tip_from_x - across_x * head * 0.55,
        tip_from_y - across_y * head * 0.55,
    );
}

/// The speaker inside a box on the panel, with the hit area that makes it the carrier switch:
/// bright where the operator is a carrier and faint where it is not.
fn draw_speaker(svg: &mut String, place: &Placed, icons: &Icons, on: bool) {
    let Icons {
        middle_y,
        glyph,
        box_half,
        speaker_x,
        ..
    } = *icons;
    let faint = if on { "" } else { " off" };
    let _ = write!(
        svg,
        r#"<rect class="op-speaker-hit" data-speaker="{}" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}"/>"#,
        place.which,
        speaker_x - glyph,
        place.y,
        glyph * 2.0,
        place.tall,
    );
    let _ = write!(
        svg,
        r#"<path class="op-speaker{faint}" data-speaker="{}" d="M{:.1} {:.1} h{:.1} l{:.1} {:.1} v{:.1} l{:.1} {:.1} h{:.1} Z"/>"#,
        place.which,
        speaker_x - box_half * 1.5,
        middle_y - box_half,
        box_half,
        box_half * 1.2,
        -box_half * 0.9,
        box_half * 3.8,
        -box_half * 1.2,
        -box_half * 0.9,
        -box_half,
    );
    // Two arcs, so it reads as a speaker rather than as a triangle, as the mod wheel's speaker
    // does.
    for (reach, sweep) in [(1.35_f64, 1.0_f64), (2.15, 1.7)] {
        let out = speaker_x + box_half * reach;
        let _ = write!(
            svg,
            r#"<path class="op-speaker-wave{faint}" data-speaker="{}" d="M{:.1} {:.1} A {:.1} {:.1} 0 0 1 {:.1} {:.1}"/>"#,
            place.which,
            out,
            middle_y - box_half * sweep,
            box_half * sweep * 1.25,
            box_half * sweep * 1.25,
            out,
            middle_y + box_half * sweep,
        );
    }
}
