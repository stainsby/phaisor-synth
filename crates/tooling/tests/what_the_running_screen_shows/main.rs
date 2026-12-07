//! What the running interface draws, read from the screen and checked.
//!
//! The tests cover `CAP.UI.LAYOUT`, that the screen is on the grid it promises, and behaviour the
//! page decides, including `CAP.UI.LIBRARY.PATCHES` (nothing unsaved is discarded without asking),
//! `CAP.UI.LIBRARY.SEARCH` and `CAP.UI.LIBRARY.BANKS` (typing in a search box plays nothing, a
//! search survives a change of bank, and the bank manager asks before anything is deleted), and
//! that every control has a role and an accessible name and every dial answers the keys. They
//! are one test program, with a module for each subject, because they are readings of one set of
//! running instruments on one virtual display; separate programs would each start a display and
//! take longer.
//!
//! Layout faults, such as a row of four buttons wrapped three and one, a column overhanging its
//! panel, shapes drawn as slivers or a popup clipped to a black rectangle, are visible to a person
//! in a screenshot and to no test. These read numbers instead.
//!
//! The interface measures and these tests judge. The page reports where every panel, group, tile,
//! button and dial ended up, because what laid the screen out is the only thing that knows; nothing
//! here is measured by this side and nothing there decides whether a number is right. That
//! separation is the point: a measurer that also judged could agree with itself.
//!
//! The readings start a virtual display of their own, requested from the X server
//! (`VirtualDisplay`), so they never share one with another test or another run of the suite.
//!
//! Every test needs the release build of the interface and `Xvfb`, and is ignored unless asked for
//! with `--ignored`. Asked for, a test fails where either is missing, as it does where a reading
//! fails or times out; the few that need more say so in their own `ignore` reason. The one
//! exception is the test of how a reading's file is read,
//! `readings::a_run_that_stopped_short_is_not_read`, which reads only files it writes and runs
//! every time.

#[path = "../screen/mod.rs"]
mod screen;

mod readings;
mod seeding;

mod accessible;
mod controls;
mod layout;
mod library;
mod patch_actions;
mod patch_panel;
mod scaling;
mod settings_menu;

/// The size of one tile at a factor of one, and the padding inside it, in pixels.
///
/// Structural numbers, not tolerances, which is why they are here rather than in the table below:
/// they say what this layout is. They are `scaling::TILE` and `scaling::PADDING` in
/// `crates/ui/src/scaling.rs`, and a second copy is accepted here because these tests exist to
/// check the screen against them from outside.
const TILE: f64 = 96.0;
const PADDING: f64 = 6.0;

/// What these tests allow, and where each figure came from.
///
/// Every one is a measurement written after the run that produced it, and every one is stated with
/// the margin it leaves.
mod allowed {
    /// How far a measured length may be from a whole number of tiles, in pixels.
    ///
    /// Measured on 2026-08-30: every tile on the screen within 0.00. A browser reports fractional
    /// pixels once a scaling factor other than 1 applies, so this is not zero; it is small enough
    /// that half a tile could never pass for a whole one.
    pub const OFF_THE_GRID: f64 = 0.5;

    /// How far a length at a factor of two may be from twice the same length at a factor of one, in
    /// pixels.
    ///
    /// Measured on 2026-09-04: the worst is 7 px, on the height of the Sound panel. A border is one
    /// device pixel at every factor and does not double, deliberately and as the specification
    /// states, so a box below several borders accumulates them. Set at 14, twice the worst
    /// measured.
    pub const SIZE_AT_TWICE: f64 = 14.0;

    /// How far the width of a wrapped run of text at a factor of two may be from twice its width at
    /// a factor of one, in pixels.
    ///
    /// Text needs its own bound and no other control does. Everything else on this screen is
    /// placed: its width comes from the grid, and doubling the factor doubles it exactly. A
    /// paragraph's width comes from where its lines break, at whole words, so a paragraph 449 px
    /// wide at a factor of one is not 898 px wide at a factor of two but however wide the last word
    /// that still fits leaves it. The remainder is a property of the sentence, not a layout fault.
    ///
    /// Measured on 2026-09-05: the worst is 14.01, on the question before something unsaved is
    /// discarded, whose longest word decides where its last line ends. Set at 28, twice the worst
    /// measured, on the same principle as the two bounds above.
    ///
    /// This does not weaken the check. The text's height is held to `SIZE_AT_TWICE` like everything
    /// else, and height is what the fault this check exists for changes: lettering drawn 18 px tall
    /// at both factors, as the question's is when the factor does not reach it. A bound on width
    /// alone cannot hide that.
    pub const WRAPPED_WIDTH_AT_TWICE: f64 = 28.0;

    /// How far a position at a factor of two may be from twice the same position at a factor of
    /// one, in pixels.
    ///
    /// Measured on 2026-09-04: the worst is 11 px, on the pitch envelope's dials near the bottom of
    /// the Sound panel, which are below every unscaled border above them. Set at 22, twice the
    /// worst measured, for the reason above.
    pub const PLACE_AT_TWICE: f64 = 22.0;

    /// How many drawn controls may be outside any tile.
    ///
    /// Measured on 2026-09-09: two, the minimise and close buttons the page draws in its own title
    /// bar, which belongs to the window rather than to the grid. This is a ratchet, not an
    /// allowance: it exists so that a control falling out of a tile is caught, and it comes down
    /// whenever the count comes down.
    pub const OUTSIDE_ANY_TILE: usize = 2;

    /// The least width a connection in the algorithm diagram is drawn at on screen, in pixels.
    ///
    /// Measured on 2026-11-21: 2.13 px. Two pixels is a line seen at a glance, where one less than a
    /// pixel wide is too thin to see. The margin is 0.13.
    pub const WIRE_LINE_LEAST: f64 = 2.0;

    /// The least width of the band around a connection that responds to a click, on screen, in
    /// pixels.
    ///
    /// Measured on 2026-11-21: 14.51 px. Set at 12, which leaves a margin of 2.51.
    pub const WIRE_BAND_LEAST: f64 = 12.0;
}
