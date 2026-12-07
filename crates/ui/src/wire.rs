//! See and change how the six operators are routed.
//!
//! Capability `CAP.UI.ALGORITHM.WIRE`.
//!
//! The picture is drawn from the algorithm and from nothing else. No position is stored anywhere:
//! where a box sits is worked out from the routing, every time. That stops the boxes moving under
//! the player's hand for reasons they cannot see, and the drawing and the audio can never disagree
//! about the routing, because there is only one statement of it.
//!
//! The picture can be read back as data, because every box and every connection carries what it
//! stands for as an attribute. A test therefore asserts what is on screen against what the audio
//! path is playing, rather than against what this module says it drew: the difference between
//! checking the interface and taking its word.
//!
//! Refusals come from the engine, in the engine's own words. A connection that would create a
//! modulation loop is refused by `CAP.ENGINE.GRAPH.CONNECT`, and the player reads that refusal's
//! text. Two wordings for one rule would be two things to keep in step.

use crate::convert::count_to_f64;
use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};

mod draw;
#[cfg(test)]
pub(crate) mod picture;
#[cfg(test)]
mod tests;

pub use draw::draw;
pub(crate) use draw::draw_icon;

/// How wide an operator's box is drawn when there is room for it, in pixels.
///
/// An early drawing of the interface showed an operator as 76 by 32. This box takes that proportion
/// rather than that width, because it is taller, and 76 against 46 reads too narrow.
const BOX_WIDTH: f64 = BOX_HEIGHT * 76.0 / 32.0;

/// How tall an operator's box is drawn when there is room for it, in pixels.
const BOX_HEIGHT: f64 = 46.0;

/// The shortest an operator's box may be squeezed to, in pixels.
///
/// A box shrinks because six operators in one stack need six rows, and six rows at full height do
/// not fit the panel at the window's ordinary size. A drawing that does not fit is squeezed, never
/// clipped: rows that did not fit would otherwise be drawn off the top of the panel.
///
/// Boxes carry no text (see [`draw()`]); the operator's number is in the box's tooltip.
const BOX_HEIGHT_LEAST: f64 = 20.0;

/// The least clear space between one row of boxes and the next on the panel, in pixels.
///
/// All of it is connection line: too little makes a connection between stacked boxes hard to
/// select and delete. Asserted by `every_box_is_inside_the_panel`.
const ROW_GAP_LEAST: f64 = WIRE_SEEN_LEAST;

/// How much of the connection between two rows on the panel is visible, in pixels.
///
/// Long enough that stacked connections are easy to pick out and the boxes are not crowded. Most
/// of what makes a connection easy to hit is the invisible target around it, which costs no room;
/// this is the part that costs, and the drawing's own height, `run::ALGORITHM_HEIGHT`, is set with
/// it so the deepest stack still fits.
const WIRE_SEEN_LEAST: f64 = 34.0;

/// The least clear space between two boxes side by side on the panel, in pixels: between one column
/// and the next, and between two boxes sharing a row.
///
/// This stops two stacks reading as one: boxes drawn edge to edge would say the two stacks meet.
/// Asserted by `boxes_side_by_side_keep_their_distance`.
const COLUMN_GAP_LEAST: f64 = 28.0;

/// The clear space kept between boxes in the small picture of one algorithm inside the button that
/// chooses it, in pixels: between rows, between columns, and between two boxes sharing a row.
///
/// Narrower than the panel's, because wider gaps in the thirty-two small pictures would only make
/// every box in them smaller.
const PICTURE_GAPS: Gaps = Gaps {
    row: 25.0,
    column: 16.0,
    side_by_side: 5.0,
};

/// The clear space kept between boxes on the panel.
const PANEL_GAPS: Gaps = Gaps {
    row: ROW_GAP_LEAST,
    column: COLUMN_GAP_LEAST,
    side_by_side: COLUMN_GAP_LEAST,
};

/// The clear space kept between boxes, in pixels, which differs by what the picture is for.
#[derive(Debug, Clone, Copy)]
struct Gaps {
    /// Between one row and the next.
    row: f64,
    /// Between one column and the next, and between boxes sharing a column's place.
    column: f64,
    /// Between two boxes on one row pushed apart because they would overlap.
    side_by_side: f64,
}

/// The narrowest an operator's box may be squeezed to, in pixels.
///
/// Enough for the two icons inside it: the feedback mark and the speaker.
const BOX_WIDTH_LEAST: f64 = 34.0;

/// How far the drawing keeps clear of its own boundary, in pixels.
///
/// For the reason `CAP.UI.OPERATOR.SHOW` has one: in a picture of the screen, ink touching an outer
/// row or column reads as clipping.
const MARGIN: f64 = 10.0;

/// How much room is left at the foot of the drawing, in pixels.
///
/// No output symbol is drawn there, as it cluttered the panel; a little room is kept so the bottom
/// row is not against the edge.
const OUTPUT_ROOM: f64 = 10.0;

/// How tall to make the drawing for one algorithm, given the tallest it may be made.
///
/// Not simply the largest, because the finished drawing is scaled to fit the panel, so a
/// coordinate space taller than the algorithm needs is empty room that the scaling shrinks
/// everything to make space for. With one operator present, as the instrument opens, a space made
/// for six rows would draw a box a third of the size it could be, adrift in an empty panel.
///
/// The result is never more than `most`, so a deep algorithm is still squeezed by `layout` rather
/// than being given a space too tall to scale usefully into a short panel.
#[must_use]
pub(crate) fn height_for(algorithm: &Algorithm, present: [bool; OPERATORS], most: f64) -> f64 {
    let rows = count_to_f64(
        Operator::ALL
            .into_iter()
            .filter(|op| present[op.index()])
            .map(|op| depth_of(algorithm, op))
            .max()
            .map_or(1, |deepest| deepest + 1),
    );
    let wanted = rows * BOX_HEIGHT + (rows - 1.0) * ROW_GAP_LEAST + 2.0 * MARGIN + OUTPUT_ROOM;
    wanted.min(most)
}

/// Where one operator's box sits in the drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placed {
    /// Which operator.
    pub(crate) which: Operator,
    /// How far from the output it is: 0 for an operator that modulates nothing, one more for each
    /// level of modulation above that.
    pub(crate) depth: usize,
    /// How tall its box is drawn, in pixels. Not a constant: a stack deep enough to need more rows
    /// than the panel has room for is squeezed rather than drawn off the top of it.
    pub(crate) tall: f64,
    /// How wide its box is drawn, in pixels. Not a constant either, for the matching reason: an
    /// algorithm with six operators on its bottom row has six columns to fit into the same picture
    /// as one that has two, so the box is narrowed until they fit rather than being drawn over its
    /// neighbour.
    pub(crate) wide: f64,
    /// The left edge of its box, in pixels.
    pub(crate) x: f64,
    /// The top edge of its box, in pixels.
    pub(crate) y: f64,
}

impl Placed {
    /// The middle of the box, across.
    #[must_use]
    pub(crate) fn centre_x(&self) -> f64 {
        self.x + self.wide / 2.0
    }

    /// The right edge of its box, in pixels.
    #[must_use]
    pub(crate) fn right(&self) -> f64 {
        self.x + self.wide
    }
}

/// Where every operator sits, worked out from the routing alone.
///
/// Rows: an operator that modulates nothing sits on the bottom row, next to the output. Anything
/// modulating it sits one row above, and so on. With six operators a stack can be at most six deep
/// and six wide, so the worst case is known in advance and the drawing never has to scroll.
///
/// Columns: a stack stays in one column, above the bottom-row operator it modulates. Every
/// operator on the bottom row takes a column of its own, left to right in operator number order,
/// and everything modulating it, however many levels above, is drawn in that column. An operator
/// that reaches two bottom-row operators is centred between their columns, which draws a fan. This
/// gives short straight connections down tidy stacks, rather than boxes spread evenly across each
/// row with connections running diagonally between them.
///
/// `gaps` is the clear space kept between boxes: [`PANEL_GAPS`] on the panel, and the narrower
/// [`PICTURE_GAPS`] in the small pictures in the algorithm picker.
///
/// implements: CAP.UI.ALGORITHM.WIRE
fn layout_with(
    algorithm: &Algorithm,
    present: [bool; OPERATORS],
    width: f64,
    height: f64,
    gaps: Gaps,
) -> Vec<Placed> {
    let here = |op: &Operator| present[op.index()];
    let depths = Operator::ALL.map(|op| depth_of(algorithm, op));
    let deepest = Operator::ALL
        .into_iter()
        .filter(here)
        .map(|op| depths[op.index()])
        .max()
        .unwrap_or(0);
    let rows = Rows::fitted(deepest, height, gaps);

    // The columns: one for each bottom-row operator present, in operator number order, so the same
    // algorithm always draws the same way round.
    let columns: Vec<Operator> = Operator::ALL
        .into_iter()
        .filter(|op| here(op) && depths[op.index()] == 0)
        .collect();

    let mut wanted: Vec<Wanted> = Operator::ALL
        .into_iter()
        .filter(here)
        .map(|op| Wanted {
            which: op,
            depth: depths[op.index()],
            at: column_of(algorithm, op, &depths, &columns),
        })
        .collect();
    // Two operators can want the same place: both above one bottom-row operator at the same level.
    // They divide the column's share of the width rather than being drawn on top of one another,
    // and the largest such group decides how wide a box may be.
    let most_crowded = count_to_f64(
        wanted
            .iter()
            .map(|one| one.sharing(&wanted).count())
            .max()
            .unwrap_or(1)
            .max(1),
    );
    let across = Columns::fitted(
        width,
        count_to_f64(columns.len().max(1)),
        most_crowded,
        gaps,
    );

    wanted.sort_by(|a, b| {
        a.depth
            .cmp(&b.depth)
            .then(a.at.total_cmp(&b.at))
            .then(a.which.cmp(&b.which))
    });
    let mut placed: Vec<Placed> = wanted
        .iter()
        .map(|one| one.placed(&wanted, &rows, &across, deepest))
        .collect();
    part_the_rows(&mut placed, deepest, across.wide, gaps.side_by_side, width);
    placed.sort_by_key(|p| p.which);
    placed
}

/// Where an operator sits across, in columns: the mean of the columns of the bottom-row operators
/// it reaches, `columns` listing those operators in column order.
fn column_of(
    algorithm: &Algorithm,
    which: Operator,
    depths: &[usize],
    columns: &[Operator],
) -> f64 {
    let places: Vec<f64> = carriers_reached(algorithm, which, depths)
        .iter()
        .filter_map(|carrier| {
            columns
                .iter()
                .position(|listed| listed == carrier)
                .map(count_to_f64)
        })
        .collect();
    if places.is_empty() {
        // It reaches no bottom-row operator that has a column, so there is no column it belongs
        // above. The middle is the one place that claims no stack.
        (count_to_f64(columns.len().max(1)) - 1.0) / 2.0
    } else {
        places.iter().sum::<f64>() / count_to_f64(places.len())
    }
}

/// Where one operator wants to sit, before boxes sharing a place are set side by side.
struct Wanted {
    /// Which operator.
    which: Operator,
    /// Its row, counted up from the output.
    depth: usize,
    /// Its place across, in columns, counted from zero; a half where it sits between two.
    at: f64,
}

impl Wanted {
    /// Every operator in `wanted` that wants the same place as this one, itself included, in the
    /// order given.
    fn sharing<'a>(&self, wanted: &'a [Self]) -> impl Iterator<Item = &'a Self> {
        let (depth, at) = (self.depth, self.at);
        wanted
            .iter()
            .filter(move |other| other.depth == depth && (other.at - at).abs() < f64::EPSILON)
    }

    /// This operator's box: at the centre of its column, or, where others in `wanted` want the
    /// same place, at an equal share of the column each, in the order `wanted` gives.
    fn placed(&self, wanted: &[Self], rows: &Rows, across: &Columns, deepest: usize) -> Placed {
        let sharing = self.sharing(wanted).count();
        let beside = self
            .sharing(wanted)
            .position(|other| other.which == self.which)
            .unwrap_or(0);
        let centre = across.left_edge
            + across.step * (self.at + 0.5)
            + across.step * ((count_to_f64(beside) + 0.5) / count_to_f64(sharing) - 0.5);
        Placed {
            which: self.which,
            depth: self.depth,
            tall: rows.tall,
            wide: across.wide,
            x: centre - across.wide / 2.0,
            // The bottom row is nearest the output, so deeper operators are drawn higher up.
            y: rows.top + count_to_f64(deepest - self.depth) * rows.step,
        }
    }
}

/// How the rows of a drawing are fitted to its height.
struct Rows {
    /// How tall every box is drawn.
    tall: f64,
    /// From the top of one row to the top of the next.
    step: f64,
    /// The top of the highest row.
    top: f64,
}

impl Rows {
    /// The rows for a stack `deepest` levels above the bottom row, in a drawing `height` tall.
    ///
    /// The rows are fitted to the height given, never allowed to run past it. The box is drawn at
    /// full height wherever there is room; where there is not (six operators in one stack, which
    /// needs six rows) it is squeezed until the rows fit, down to the floor above. The rows are then
    /// spaced across the room there is, which leaves at least the row gap clear between them by
    /// construction: see `every_box_is_inside_the_panel`.
    fn fitted(deepest: usize, height: f64, gaps: Gaps) -> Self {
        let rows = deepest + 1;
        let usable_height = (height - 2.0 * MARGIN - OUTPUT_ROOM).max(BOX_HEIGHT_LEAST);
        let rows_across = count_to_f64(rows);
        let tall = BOX_HEIGHT
            .min((usable_height - (rows_across - 1.0) * gaps.row) / rows_across)
            .max(BOX_HEIGHT_LEAST);
        // One row sits directly under the next, with the connection's own room between them, and
        // no more, so that a stack reads as one. Spread evenly across the height given, four rows
        // in a picture sized for six would have half a box of empty space between each pair. The
        // panel's picture is already requested at exactly this height by `height_for`; this
        // matters for the pictures in the picker, which are all drawn at one size.
        let step = if rows > 1 {
            // Where the picture is shorter than the rows need (a window squeezed below the panel's
            // own least height), they are packed into the height there is.
            (tall + gaps.row).min((usable_height - tall) / (rows_across - 1.0).max(1.0))
        } else {
            0.0
        };
        // The bottom row is nearest the output, so it is drawn at the foot of the panel. Hung from
        // the top instead, an algorithm with no connections would sit in a line along the top with
        // the whole panel empty below it.
        let top = (height - MARGIN - OUTPUT_ROOM - tall - count_to_f64(deepest) * step).max(MARGIN);
        Self { tall, step, top }
    }
}

/// How the columns of a drawing are fitted to its width.
struct Columns {
    /// How wide every box is drawn.
    wide: f64,
    /// From the left of one column to the left of the next.
    step: f64,
    /// The left of the first column.
    left_edge: f64,
}

impl Columns {
    /// The columns for `how_many` stacks, the most crowded place in them shared by `most_crowded`
    /// boxes, in a drawing `width` wide.
    fn fitted(width: f64, how_many: f64, most_crowded: f64, gaps: Gaps) -> Self {
        let across = width - 2.0 * MARGIN;
        let share = across / how_many;
        let wide = BOX_WIDTH
            .min(share / most_crowded - gaps.column)
            .max(BOX_WIDTH_LEAST);
        // One column stands beside the next with a plain gap between them, and no more. Spread
        // across the whole width instead, an algorithm two columns wide in a picture sized for six
        // would put a third of the picture between its two stacks, as with the rows, one axis
        // over. The block of columns is then centred in the width there is.
        let step = (wide * most_crowded + gaps.column * most_crowded).min(share);
        let left_edge = MARGIN + (across - step * how_many).max(0.0) / 2.0;
        Self {
            wide,
            step,
            left_edge,
        }
    }
}

/// Push apart any two boxes on the same row that would be drawn over one another.
///
/// The overlap arises because an operator that reaches two bottom-row operators is drawn between
/// their two columns, and half a column is not always half a box away from what stands beside it:
/// in a three-over-two fan, two boxes can land a third of a box apart, one on the corner of the
/// other.
///
/// The row is walked left to right and each box is moved just far enough right to clear the one
/// before it; if that carries the row past the right-hand margin the whole row slides back, and it
/// is stopped at the left-hand margin, because a box drawn outside the picture is worse than two
/// drawn close. `apart` is the least clear space left between two boxes side by side.
fn part_the_rows(placed: &mut [Placed], deepest: usize, wide: f64, apart: f64, width: f64) {
    let step = wide + apart;
    for depth in 0..=deepest {
        let mut on_this_row: Vec<usize> = (0..placed.len())
            .filter(|at| placed[*at].depth == depth)
            .collect();
        on_this_row.sort_by(|a, b| placed[*a].x.total_cmp(&placed[*b].x));
        for pair in 1..on_this_row.len() {
            let before = placed[on_this_row[pair - 1]].x;
            let here = &mut placed[on_this_row[pair]];
            here.x = here.x.max(before + step);
        }
        let Some(last) = on_this_row.last() else {
            continue;
        };
        let over = (placed[*last].x + wide) - (width - MARGIN);
        if over > 0.0 {
            let room = placed[on_this_row[0]].x - MARGIN;
            let back = over.min(room.max(0.0));
            for at in &on_this_row {
                placed[*at].x -= back;
            }
        }
    }
}

/// Every operator that modulates nothing and that this one reaches, itself included where it
/// modulates nothing.
///
/// This decides which column a box is drawn in. An operator two levels above a bottom-row operator
/// belongs in that operator's column; one that reaches two belongs between them.
fn carriers_reached(algorithm: &Algorithm, which: Operator, depths: &[usize]) -> Vec<Operator> {
    if depths[which.index()] == 0 {
        return vec![which];
    }
    let mut found: Vec<Operator> = Vec::new();
    for target in Operator::ALL {
        if algorithm.modulates(which, target) {
            for carrier in carriers_reached(algorithm, target, depths) {
                if !found.contains(&carrier) {
                    found.push(carrier);
                }
            }
        }
    }
    found
}

/// How many levels of modulation this operator sits above the output.
///
/// Zero for an operator that modulates nothing; otherwise one more than the deepest operator it
/// modulates. The algorithm can contain no loop, so this always terminates.
fn depth_of(algorithm: &Algorithm, which: Operator) -> usize {
    let mut best = 0;
    for target in Operator::ALL {
        if algorithm.modulates(which, target) {
            best = best.max(1 + depth_of(algorithm, target));
        }
    }
    best
}
