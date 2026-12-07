//! Tests for `CAP.UI.ALGORITHM.WIRE`.

use crate::convert::count_to_f64;
use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};

/// Every operator present, the case these tests were written for and the most common one.
/// Presence is a property of the screen: `only_the_operators_present_are_drawn` covers the other
/// case.
const ALL_PRESENT: [bool; OPERATORS] = [true; OPERATORS];
/// No operator with feedback, as in most of these drawings.
const NO_FEEDBACK: [bool; OPERATORS] = [false; OPERATORS];

use super::picture::read_back;
use super::{
    BOX_HEIGHT_LEAST, MARGIN, OUTPUT_ROOM, PANEL_GAPS, Placed, ROW_GAP_LEAST, draw, layout_with,
};

/// Where every operator sits on the panel: the layout [`draw`] uses there.
fn layout(
    algorithm: &Algorithm,
    present: [bool; OPERATORS],
    width: f64,
    height: f64,
) -> Vec<Placed> {
    layout_with(algorithm, present, width, height, PANEL_GAPS)
}

/// The vertical position of a box's connection point, which is the bottom edge of the box.
fn foot_of(placed: &Placed) -> f64 {
    placed.y + placed.tall
}

/// The least height the panel needs, in pixels.
///
/// The worst algorithm is all six operators in one stack, which is six rows. This is the height at
/// which those six fit with every box at least `BOX_HEIGHT_LEAST` tall and every row still far
/// enough from the next to tell a connection from a box. Below it the drawing still fits, with
/// boxes squeezed further rather than clipped, but it stops being comfortable.
///
/// It is checked against `run::ALGORITHM_HEIGHT`, the height of the coordinate space the drawing is
/// made in, not the panel's size on screen, into which the window scales the finished drawing. A
/// coordinate space too short for six rows would place the rows that do not fit outside the
/// drawing, where they are not shown.
fn least_height() -> f64 {
    count_to_f64(OPERATORS) * BOX_HEIGHT_LEAST
        + count_to_f64(OPERATORS - 1) * ROW_GAP_LEAST
        + 2.0 * MARGIN
        + OUTPUT_ROOM
}

const WIDTH: f64 = 1100.0;
const HEIGHT: f64 = 300.0;

fn op(which: u8) -> Operator {
    Operator::new(which).expect("six operators exist")
}

/// A chain of three operators: 3 modulates 2, which modulates 1.
fn a_chain() -> Algorithm {
    Algorithm::empty()
        .connect(op(3), op(2))
        .expect("a chain closes no loop")
        .connect(op(2), op(1))
        .expect("a chain closes no loop")
}

/// The routing drawn is the routing the audio thread is given: the guarantee
/// `CAP.UI.ALGORITHM.WIRE` exists for.
///
/// The drawing is read back as data rather than the drawing code being asked what it drew, which
/// would prove nothing.
#[test]
fn the_wiring_drawn_is_the_wiring_played() {
    let algorithms = [
        Algorithm::empty(),
        a_chain(),
        // Two modulators on operator 1, one of which, operator 4, is also a carrier.
        a_chain()
            .connect(op(4), op(1))
            .expect("a second modulator closes no loop")
            .set_carrier(op(4), true),
        // Every operator a carrier and none connected: six operators in parallel.
        Operator::ALL
            .into_iter()
            .fold(Algorithm::empty(), |so_far, which| {
                so_far.set_carrier(which, true)
            }),
    ];

    for algorithm in algorithms {
        let drawn = read_back(&draw(&algorithm, ALL_PRESENT, NO_FEEDBACK, WIDTH, HEIGHT));
        for from in Operator::ALL {
            for to in Operator::ALL {
                assert_eq!(
                    drawn.modulates(from, to),
                    algorithm.modulates(from, to),
                    "the picture says operator {} {} operator {}, and the engine says it {}",
                    from.get(),
                    if drawn.modulates(from, to) {
                        "modulates"
                    } else {
                        "does not modulate"
                    },
                    to.get(),
                    if algorithm.modulates(from, to) {
                        "does"
                    } else {
                        "does not"
                    }
                );
            }
        }
        for which in Operator::ALL {
            assert_eq!(
                drawn.is_carrier(which),
                algorithm.is_carrier(which),
                "the picture and the engine disagree about whether operator {} is heard",
                which.get()
            );
        }
        assert_eq!(
            drawn.order(),
            algorithm.order(),
            "the order the operators are worked out in did not survive being drawn and read back"
        );
    }
}

/// A connection that would close a loop is refused, the drawing is unchanged, and the refusal names
/// both operators.
#[test]
fn a_refused_connection_changes_nothing() {
    let algorithm = a_chain();
    let before = draw(&algorithm, ALL_PRESENT, NO_FEEDBACK, WIDTH, HEIGHT);

    // Operator 3 already reaches operator 1 through the chain, so connecting 1 to 3 closes a loop.
    let refusal = algorithm
        .connect(op(1), op(3))
        .expect_err("this should be refused");

    let after = draw(&algorithm, ALL_PRESENT, NO_FEEDBACK, WIDTH, HEIGHT);
    assert_eq!(
        before, after,
        "the picture changed after a refused connection"
    );

    let said = refusal.to_string();
    assert!(
        said.contains('1') && said.contains('3'),
        "a refusal should name both operators so a person can see the loop: it said {said:?}"
    );
    assert_eq!(
        refusal.from.get(),
        1,
        "the refusal should name the operator the connection came from"
    );
    assert_eq!(refusal.to.get(), 3);
}

/// A connection from an operator to itself is refused, as the shortest loop there is. Feedback is
/// set per operator, not drawn as a connection.
#[test]
fn an_operator_cannot_modulate_itself() {
    assert!(
        Algorithm::empty().connect(op(4), op(4)).is_err(),
        "an operator feeding itself is feedback, which is set per operator, not as a connection"
    );
}

/// Removing a connection and making it again restores exactly what was there.
///
/// This is why the interface has no undo, as `CMP.UI.ALGORITHM` says: a mistake costs one click,
/// because the algorithm comes back identical.
#[test]
fn removing_a_connection_and_making_it_again_restores_it() {
    let algorithm = a_chain();
    let removed = algorithm.disconnect(op(3), op(2));
    let restored = removed
        .connect(op(3), op(2))
        .expect("it was there a moment ago");
    assert_eq!(
        draw(&restored, ALL_PRESENT, NO_FEEDBACK, WIDTH, HEIGHT),
        draw(&algorithm, ALL_PRESENT, NO_FEEDBACK, WIDTH, HEIGHT),
        "putting a connection back did not restore the algorithm it came from"
    );
}

/// Every box is drawn inside the space it was given.
///
/// The same check `CAP.UI.OPERATOR.SHOW` makes, for the same reason: in a picture of the screen,
/// ink at the boundary reads as clipping.
#[test]
fn the_drawing_stays_inside_its_box() {
    let busiest = Operator::ALL
        .into_iter()
        .fold(a_chain(), |so_far, which| so_far.set_carrier(which, true))
        .connect(op(5), op(1))
        .expect("closes no loop")
        .connect(op(6), op(1))
        .expect("closes no loop");

    for (width, height) in [(1100.0, 300.0), (600.0, 240.0), (1600.0, 420.0)] {
        for placed in layout(&busiest, ALL_PRESENT, width, height) {
            assert!(
                placed.x >= 0.0 && placed.x + 104.0 <= width,
                "operator {} runs off the side: {} to {} in a width of {width}",
                placed.which,
                placed.x,
                placed.x + 104.0
            );
            assert!(
                placed.y >= 0.0 && foot_of(&placed) + 7.0 <= height,
                "operator {} runs off the bottom: its foot reaches {} in a height of {height}",
                placed.which,
                foot_of(&placed) + 7.0
            );
        }
    }
}

/// A modulator is drawn above what it modulates.
///
/// The drawing is read top to bottom, and a modulator drawn below its carrier would show the
/// signal flowing the wrong way.
#[test]
fn a_modulator_is_drawn_above_what_it_modulates() {
    let algorithm = a_chain();
    let placed = layout(&algorithm, ALL_PRESENT, WIDTH, HEIGHT);
    let at = |which: u8| placed[usize::from(which - 1)];

    assert!(
        at(3).y < at(2).y,
        "operator 3 modulates operator 2 and is drawn at or below it"
    );
    assert!(
        at(2).y < at(1).y,
        "operator 2 modulates operator 1 and is drawn at or below it"
    );
}

/// Making an operator a carrier changes that one setting and leaves the routing as it was.
#[test]
fn hearing_an_operator_changes_only_that() {
    let algorithm = a_chain();
    let carriers = algorithm.set_carrier(op(3), true);

    assert!(carriers.is_carrier(op(3)));
    for from in Operator::ALL {
        for to in Operator::ALL {
            assert_eq!(
                carriers.modulates(from, to),
                algorithm.modulates(from, to),
                "hearing an operator changed the wiring"
            );
        }
    }
}

// The operator boxes show no frequency ratio. The ratio is shown by the pitch dial's three rings
// and their readings, which `the_pitch_bands_stay_where_the_person_put_them` covers.

/// Every operator's box, and the circle at its foot, lies inside the panel it is drawn in.
///
/// A drawing that does not fit is squeezed, not clipped: with the row spacing held at a fixed
/// minimum whatever the panel's height, rows that do not fit would be drawn outside it, so the box
/// height gives way instead.
///
/// The deepest chain, all six operators in one column, is the worst case, and it is checked at the
/// panel's own height as well as at heights well below it.
#[test]
fn every_box_is_inside_the_panel() {
    // Six in one column: each modulates the next, so the chain is six rows deep.
    let mut deepest = Algorithm::default();
    for from in (2..=6).rev() {
        deepest = deepest
            .connect(op(from), op(from - 1))
            .expect("a chain closes no loop");
    }
    let deepest = deepest.set_carrier(op(1), true);

    let width = 1240.0;
    for algorithm in [Algorithm::default(), a_chain(), deepest] {
        // The panel's own least height, then the heights a window too short for it would give.
        for height in [least_height(), 190.0, 150.0, 120.0, 96.0, 260.0, 420.0] {
            let placed = layout(&algorithm, ALL_PRESENT, width, height);
            assert_eq!(placed.len(), OPERATORS, "every operator must be placed");

            let mut lowest_top = f64::MAX;
            let mut highest_foot = f64::MIN;
            for place in &placed {
                assert!(
                    place.y >= 0.0,
                    "a box was drawn above the panel: top {} at height {height}",
                    place.y
                );
                assert!(
                    foot_of(place) <= height,
                    "a box's foot fell below the panel: {} against a height of {height}",
                    foot_of(place)
                );
                assert!(
                    place.tall >= 20.0,
                    "a box was squeezed to {} pixels, too short to read its number",
                    place.tall
                );
                lowest_top = lowest_top.min(place.y);
                highest_foot = highest_foot.max(foot_of(place));
            }
            assert!(lowest_top >= 0.0 && highest_foot <= height);
        }
    }

    // At the height the panel asks for, the worst case is not only inside the panel but legible:
    // rows far enough apart to tell a connection from a box.
    let placed = layout(&deepest, ALL_PRESENT, width, least_height());
    let mut tops: Vec<f64> = placed.iter().map(|p| p.y).collect();
    tops.sort_by(|a, b| a.partial_cmp(b).expect("no positions are missing"));
    let tall = placed[0].tall;
    for pair in tops.windows(2) {
        let clear = pair[1] - pair[0] - tall;
        // 34 (2026-11-21): with less, the boxes stand too close together to tell a connection
        // from a box. Every pair of rows comes out exactly 34 apart (2026-12-05), so no margin is
        // left for rounding.
        assert!(
            clear >= 34.0,
            "only {clear} pixels of clear space between one row and the next, too little wire \
             showing to tell a connection from a box"
        );
    }
    println!(
        "six in a column at the panel's least height: boxes {:.1} pixels tall, {:.1} clear between rows",
        tall,
        tops[1] - tops[0] - tall
    );
}

/// Two hand-wired algorithms, as a player can make them, that the 32 DX7 algorithms do not reach.
///
/// The 32 DX7 algorithms alone cannot tell the two gaps apart: either gap alone at 28 makes them
/// pass, so narrowing the other would go unnoticed. In the first of these two, two boxes share a
/// row only through the side-by-side gap; in the second, the column gap decides whether the widest
/// row fits the drawing.
fn hand_wired() -> [Algorithm; 2] {
    let carriers_only = |algorithm: Algorithm, carriers: &[u8]| {
        Operator::ALL.into_iter().fold(algorithm, |so_far, which| {
            so_far.set_carrier(which, carriers.contains(&which.get()))
        })
    };
    let wired = |pairs: &[(u8, u8)]| {
        pairs.iter().fold(Algorithm::empty(), |so_far, (from, to)| {
            so_far
                .connect(op(*from), op(*to))
                .expect("no loop is closed")
        })
    };
    [
        carriers_only(
            wired(&[(6, 5), (6, 1), (4, 1), (4, 2), (4, 5)]),
            &[3, 4, 5, 6],
        ),
        carriers_only(wired(&[(6, 2)]), &[1]),
    ]
}

/// Two boxes side by side keep at least the column gap between them, and every box stays inside
/// the drawing, in each of the 32 DX7 algorithms and the two hand-wired ones, drawn at the size the
/// panel asks for.
///
/// Every pair of boxes sharing a row is measured edge to edge, which covers the gap between
/// columns, two boxes sharing a column's place, and a fan pushed apart from its neighbour. The
/// hand-wired two test each gap on its own (see [`hand_wired`]).
#[test]
fn boxes_side_by_side_keep_their_distance() {
    let width = crate::run::ALGORITHM_WIDTH;
    let mut closest = f64::MAX;
    let classic = (1..=u8::try_from(phaisor_engine::graph::CLASSIC_ALGORITHMS).unwrap_or(u8::MAX))
        .map(|number| {
            (
                format!("algorithm {number}"),
                phaisor_engine::graph::classic(number).expect("the engine holds it"),
            )
        });
    let wired = hand_wired()
        .into_iter()
        .enumerate()
        .map(|(at, algorithm)| (format!("hand-wired algorithm {}", at + 1), algorithm));
    for (name, algorithm) in classic.chain(wired) {
        let height = super::height_for(&algorithm, ALL_PRESENT, crate::run::ALGORITHM_HEIGHT);
        let placed = layout(&algorithm, ALL_PRESENT, width, height);
        for a in &placed {
            assert!(
                a.x >= 0.0 && a.right() <= width,
                "in {name}, operator {} runs from {:.1} to {:.1}, outside a picture {width} wide",
                a.which,
                a.x,
                a.right()
            );
        }
        for (at, a) in placed.iter().enumerate() {
            for b in &placed[at + 1..] {
                if (a.y - b.y).abs() > f64::EPSILON {
                    continue;
                }
                let clear = (b.x - a.right()).max(a.x - b.right());
                closest = closest.min(clear);
                // 28 (2026-11-21): with less, two stacks side by side read as one. The closest
                // pairs come out exactly 28 apart (2026-12-05), so no margin is left for rounding.
                assert!(
                    clear >= 28.0,
                    "in {name}, operators {} and {} stand {clear} apart",
                    a.which,
                    b.which
                );
            }
        }
    }
    println!("the closest two boxes side by side in any algorithm measured are {closest:.1} apart");
}

/// The drawing is made tall enough for the worst algorithm there can be.
///
/// The drawing is made in a fixed coordinate space and then scaled to the panel, so a larger panel
/// scales the same drawing and fits no more rows. The space must therefore hold six rows itself:
/// rows that do not fit would be placed outside it and never shown.
///
/// `layout` squeezes the boxes rather than placing any outside the space it is given, and this
/// asserts the space is tall enough that the squeezing never reaches its minimum.
#[test]
fn the_drawing_is_made_tall_enough_for_the_worst_algorithm() {
    let made_in = crate::run::ALGORITHM_HEIGHT;
    println!(
        "the drawing is made {made_in} units tall; the worst algorithm needs {}",
        least_height()
    );
    assert!(
        made_in >= least_height(),
        "the drawing is made {made_in} units tall but six operators in one chain need {}. What \
         happens below that figure is that boxes are squeezed past the point of being readable, or \
         placed outside the drawing and not shown at all",
        least_height()
    );
}

/// Every connection carries a click target far wider than its visible line.
///
/// Between stacked operators the visible line can be short and thin once the drawing is scaled to
/// the panel, too small to click reliably. An invisible band wider than the line makes it easy to
/// select without a taller panel or smaller boxes, since the band takes no room. This asserts the
/// band is drawn for every connection and follows the line's route; its width is a stylesheet
/// rule.
#[test]
fn every_wire_has_a_target_wider_than_itself() {
    let algorithm = a_chain();
    let drawn = draw(&algorithm, ALL_PRESENT, NO_FEEDBACK, WIDTH, HEIGHT);

    let wires = drawn.matches(r#"<g class="wire" data-modulates="#).count();
    assert_eq!(
        wires, 2,
        "the fixture has two wires, and each must be one group"
    );
    assert_eq!(
        drawn.matches(r#"class="wire-grab""#).count(),
        wires,
        "every wire must carry an invisible band to hit, or it can only be picked out by hitting \
         the line itself"
    );
    assert_eq!(
        drawn.matches(r#"class="wire-line""#).count(),
        wires,
        "every wire must carry a line to see"
    );

    // The two paths must trace the same route, or the target is somewhere the connection is not.
    for piece in drawn.split(r#"<g class="wire""#).skip(1) {
        let route = |class: &str| {
            piece
                .split(&format!(r#"class="{class}" d=""#))
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .map(str::to_owned)
        };
        assert_eq!(
            route("wire-grab"),
            route("wire-line"),
            "the band a person hits must follow the same route as the line they see"
        );
    }
}

/// Only the operators a patch marks as present are drawn.
///
/// Presence is a matter for the screen, not the engine. The engine always has six operators; one
/// that is not present is silent and connected to nothing, which the engine already handles.
/// Presence changes what is shown, so that a patch using two operators is not shown with four empty
/// boxes.
#[test]
fn only_the_operators_present_are_drawn() {
    let algorithm = a_chain();

    // Every box carries `data-op="N"`, so counting that marker counts the boxes drawn.
    let boxes_in = |drawing: &str| -> Vec<u8> {
        Operator::ALL
            .into_iter()
            .filter(|which| drawing.contains(&format!(r#"data-op="{}""#, which.get())))
            .map(Operator::get)
            .collect()
    };

    assert_eq!(
        boxes_in(&draw(&algorithm, ALL_PRESENT, NO_FEEDBACK, WIDTH, HEIGHT)),
        vec![1, 2, 3, 4, 5, 6],
        "with every operator present, every one must be drawn"
    );

    // Two present, four not: only the two appear, and nothing is drawn for the others.
    let two = [true, true, false, false, false, false];
    assert_eq!(
        boxes_in(&draw(&algorithm, two, NO_FEEDBACK, WIDTH, HEIGHT)),
        vec![1, 2],
        "an operator that is not present must not be drawn"
    );

    // A connection is drawn only where both ends are present, so an absent operator takes its
    // connections with it rather than leaving one with a loose end.
    let drawn = read_back(&draw(&algorithm, two, NO_FEEDBACK, WIDTH, HEIGHT));
    for from in Operator::ALL {
        for to in Operator::ALL {
            let both_present = two[usize::from(from.get() - 1)] && two[usize::from(to.get() - 1)];
            assert!(
                !drawn.modulates(from, to) || both_present,
                "a wire from operator {} to operator {} was drawn with one end not present",
                from.get(),
                to.get()
            );
        }
    }

    // One present on its own: the drawing is still made and holds exactly that one.
    let one = [true, false, false, false, false, false];
    assert_eq!(
        boxes_in(&draw(&algorithm, one, NO_FEEDBACK, WIDTH, HEIGHT)),
        vec![1],
        "a patch using one operator must be drawn as one operator"
    );
}
