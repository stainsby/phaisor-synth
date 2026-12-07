//! The algorithm drawing read back as data, for tests.
//!
//! The specification's guarantee is that what is drawn is what is playing, and a test that asked
//! the drawing code what it thought it had drawn would prove nothing. These read the picture itself.

use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};

/// What the drawing shows, read back out of it.
///
/// For a test, and the reason the drawing is written as it is. The specification's guarantee is
/// that what is drawn is what is playing; a test that asked this module what it thought it had
/// drawn would prove nothing. This reads the picture itself.
#[must_use]
pub(crate) fn read_back(svg: &str) -> Algorithm {
    let mut algorithm = Algorithm::empty();
    for piece in svg.split(r#"data-modulates=""#).skip(1) {
        let Some(pair) = piece.split('"').next() else {
            continue;
        };
        let mut parts = pair.split('-');
        let (Some(from), Some(to)) = (parts.next(), parts.next()) else {
            continue;
        };
        let (Ok(from), Ok(to)) = (from.parse::<u8>(), to.parse::<u8>()) else {
            continue;
        };
        let (Some(from), Some(to)) = (Operator::new(from), Operator::new(to)) else {
            continue;
        };
        if let Ok(next) = algorithm.connect(from, to) {
            algorithm = next;
        }
    }
    for which in Operator::ALL {
        // A box is drawn as `<g class="op…" data-op="N" data-carrier="yes">` when it is a carrier,
        // and without the last attribute when it is not.
        let marker = format!(r#"data-op="{}" data-carrier="yes""#, which.get());
        algorithm = algorithm.set_carrier(which, svg.contains(&marker));
    }
    algorithm
}

/// Which operators the picture shows with feedback, read back out of the drawing.
///
/// The other half of reading the picture as data. `read_back` gives the connections and the
/// carriers; this gives the third thing a box states about itself. A box is drawn as
/// `<g class="op…" data-op="N" … data-feedback="yes">` when it has feedback, and without the
/// last attribute when it does not.
#[must_use]
pub(crate) fn operators_with_feedback(svg: &str) -> [bool; OPERATORS] {
    std::array::from_fn(|index| {
        let marker = format!(r#"data-op="{}""#, index + 1);
        svg.split(&marker).nth(1).is_some_and(|rest| {
            rest.starts_with(r#" data-carrier="yes" data-feedback="yes""#)
                || rest.starts_with(r#" data-feedback="yes""#)
        })
    })
}
