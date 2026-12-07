//! The frame the three small graphs are drawn in: the operator's envelope, the pitch envelope and
//! the operator's keyboard level scaling.
//!
//! The three sit in one column of the screen and read as one kind of graph because they share
//! everything here: the margin, the room under the picture for axis labels, the SVG document they
//! are written into, and how a line, a gridline and an axis label are written. Each graph supplies
//! only what is its own: what it plots, and where its axis is marked.

use std::fmt::Write as _;

#[cfg(test)]
mod tests;

/// How far a graph's picture keeps clear of its box on every side, in pixels.
const MARGIN: f64 = 8.0;

/// How much of a graph's height is left under the picture for the axis labels, in pixels.
const AXIS_ROOM: f64 = 11.0;

/// A graph's box, and the picture inside it.
///
/// The picture is the box less [`MARGIN`] on every side and [`AXIS_ROOM`] along the bottom. Every
/// coordinate below is in pixels from the box's top left corner, and every point placed through
/// [`Frame::across`], [`Frame::up`] or [`Frame::either_way`] is held inside the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    /// The box's width, in the SVG's own units; the page stretches the box to the space it has.
    width: f64,
    /// The box's height.
    height: f64,
    /// The picture's left-hand edge.
    left: f64,
    /// The picture's right-hand edge.
    right: f64,
    /// The picture's top edge.
    top: f64,
    /// The picture's bottom edge, above the room for the axis labels.
    bottom: f64,
}

/// Which part of an axis label sits at its point on the axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Anchor {
    /// Its first letter: for a label at the left-hand end, which would otherwise overhang it.
    Start,
    /// Its middle.
    Middle,
    /// Its last letter: for a label at the right-hand end.
    End,
}

impl Anchor {
    /// The anchor as SVG's `text-anchor` names it.
    const fn svg(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Middle => "middle",
            Self::End => "end",
        }
    }
}

/// What a line does where its last point falls short of the picture's right-hand edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ending {
    /// It stops at its last point.
    Stops,
    /// It runs on to the edge, flat at its last point's height: the line of something that holds
    /// its last value from then on.
    HeldToEdge,
}

impl Frame {
    /// The frame of a box `width` by `height`.
    ///
    /// A box too small for the margins still gets a picture one pixel wide and one high. Edges
    /// that crossed would draw the graph mirrored.
    #[must_use]
    pub(crate) fn inside(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            left: MARGIN,
            right: (width - MARGIN).max(MARGIN + 1.0),
            top: MARGIN,
            bottom: (height - MARGIN - AXIS_ROOM).max(MARGIN + 1.0),
        }
    }

    /// The picture's left-hand edge.
    #[must_use]
    pub(crate) const fn left(&self) -> f64 {
        self.left
    }

    /// The picture's right-hand edge.
    #[must_use]
    pub(crate) const fn right(&self) -> f64 {
        self.right
    }

    /// The picture's top edge.
    #[must_use]
    pub(crate) const fn top(&self) -> f64 {
        self.top
    }

    /// Halfway down the picture: where a graph that goes both ways draws no change.
    #[must_use]
    pub(crate) fn middle(&self) -> f64 {
        f64::midpoint(self.top, self.bottom)
    }

    /// The x of a point `fraction` of the way across, from 0 at the left-hand edge to 1 at the
    /// right.
    #[must_use]
    pub(crate) fn across(&self, fraction: f64) -> f64 {
        self.left + (self.right - self.left) * fraction.clamp(0.0, 1.0)
    }

    /// The y of a point `fraction` of the way up, from 0 at the bottom to 1 at the top.
    #[must_use]
    pub(crate) fn up(&self, fraction: f64) -> f64 {
        self.bottom - (self.bottom - self.top) * fraction.clamp(0.0, 1.0)
    }

    /// The y of a point in a graph that goes both ways from the middle: `fraction` from −1 at the
    /// bottom, through 0 at the middle, to 1 at the top.
    #[must_use]
    pub(crate) fn either_way(&self, fraction: f64) -> f64 {
        let middle = self.middle();
        middle - (middle - self.top) * fraction.clamp(-1.0, 1.0)
    }

    /// The start of the graph's SVG document: the box, stretched by the page to whatever space it
    /// is given, with `class` for the page's styles. The caller closes it with `</svg>`.
    #[must_use]
    pub(crate) fn open(&self, class: &str) -> String {
        // Room for the longest of the three, a line of a few hundred points with its axis, so the
        // string is allocated once.
        let mut svg = String::with_capacity(8_192);
        let _ = write!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {:.0} {:.0}" preserveAspectRatio="none" class="{class}">"#,
            self.width, self.height
        );
        svg
    }

    /// A vertical line from the top of the picture to the bottom at `x`: a gridline, or a moment
    /// or a key marked.
    pub(crate) fn vertical(&self, svg: &mut String, class: &str, x: f64) {
        let _ = write!(
            svg,
            r#"<path class="{class}" d="M{x:.1} {:.1} L{x:.1} {:.1}"/>"#,
            self.top, self.bottom
        );
    }

    /// The horizontal line along the middle that a graph going both ways is read against.
    pub(crate) fn resting_line(&self, svg: &mut String) {
        let middle = self.middle();
        let _ = write!(
            svg,
            r#"<path class="resting" d="M{:.1} {middle:.1} L{:.1} {middle:.1}"/>"#,
            self.left, self.right
        );
    }

    /// An axis label under the picture at `x`, its text placed at `x` as `anchor` says.
    pub(crate) fn axis_label(&self, svg: &mut String, x: f64, anchor: Anchor, text: &str) {
        // The baseline sits two pixels above the foot of the room left for labels.
        let _ = write!(
            svg,
            r#"<text class="axis" x="{x:.1}" y="{:.1}" text-anchor="{}">{text}</text>"#,
            self.bottom + AXIS_ROOM - 2.0,
            anchor.svg()
        );
    }

    /// A line through `points`, in order, as an SVG path of class `class`, ended as `ending` says.
    pub(crate) fn line(
        &self,
        svg: &mut String,
        class: &str,
        points: impl IntoIterator<Item = (f64, f64)>,
        ending: Ending,
    ) {
        let _ = write!(svg, r#"<path class="{class}" d=""#);
        let mut last = None;
        for (x, y) in points {
            let command = if last.is_none() { "M" } else { " L" };
            let _ = write!(svg, "{command}{x:.2} {y:.2}");
            last = Some((x, y));
        }
        if let (Ending::HeldToEdge, Some((x, y))) = (ending, last) {
            // A line within a twentieth of a pixel of the edge already reaches it; a point there
            // would draw nothing.
            if x < self.right - 0.05 {
                let _ = write!(svg, " L{:.2} {y:.2}", self.right);
            }
        }
        svg.push_str(r#""/>"#);
    }
}
