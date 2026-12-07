//! Write the deepest algorithm, all six operators in one chain, as an SVG picture of the routing,
//! to look at when its layout changes. The tests judge the layout; this only draws it.
//!
//! ```text
//! cargo run -p phaisor-ui --example six-in-a-column -- [/where/to/write.svg]
//! ```
//!
//! It carries no `implements:` marker: it is an entry point that runs `CAP.UI.ALGORITHM.WIRE`,
//! which is marked where it is implemented, in `crates/ui/src/wire/draw.rs`.

use std::path::PathBuf;
use std::process::ExitCode;

use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};
use phaisor_ui::run::ALGORITHM_HEIGHT;
use phaisor_ui::wire::draw;

/// How wide the picture is drawn, in pixels: wider than the screen draws it, to be read at ease.
const WIDTH: f64 = 1_120.0;

/// The page's own stylesheets for the picture: the colours `tokens.css` names, and the rules
/// `algorithm.css` draws the routing with. The page gives the drawing its size and colours, so a
/// drawing written to a file must carry both itself or it renders as a broken image; carrying the
/// page's rules rather than a copy of them keeps the picture the panel's. The colours are CSS
/// custom properties, which a browser resolves.
///
/// One rule is this program's own: the background. On the page it is the panel's, behind the
/// drawing, so the drawing carries none; here a rectangle is filled with the panel's colour.
const STYLE: &str = concat!(
    "<style><![CDATA[",
    include_str!("../ui/styles/tokens.css"),
    include_str!("../ui/styles/algorithm.css"),
    ".backdrop { fill: var(--panel); }",
    "]]></style>",
);

fn main() -> ExitCode {
    let to = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("six-in-a-column.svg"), PathBuf::from);

    // Each operator modulates the one numbered below it, and the first is the one carrier.
    let mut deepest = Algorithm::default();
    for pair in Operator::ALL.windows(2).rev() {
        deepest = deepest
            .connect(pair[1], pair[0])
            .expect("a chain closes no loop");
    }
    let deepest = deepest.set_carrier(Operator::ALL[0], true);

    let svg = draw(
        &deepest,
        [true; OPERATORS],
        [false; OPERATORS],
        WIDTH,
        ALGORITHM_HEIGHT,
    );
    // The size goes into the drawing's opening tag, and the style and the background straight
    // after it. A drawing that does not open with an `svg` tag is refused rather than written
    // without them.
    let Some((opening, inside)) = svg
        .split_once('>')
        .filter(|(opening, _)| opening.starts_with("<svg "))
    else {
        eprintln!("the drawing does not open with an svg tag, so it cannot be given a size");
        return ExitCode::FAILURE;
    };
    let standalone = format!(
        "{opening} width=\"{WIDTH}\" height=\"{ALGORITHM_HEIGHT}\">{STYLE}<rect class=\"backdrop\" \
         x=\"0\" y=\"0\" width=\"{WIDTH}\" height=\"{ALGORITHM_HEIGHT}\"/>{inside}"
    );

    match std::fs::write(&to, standalone) {
        Ok(()) => {
            println!("wrote {}", to.display());
            ExitCode::SUCCESS
        }
        Err(fault) => {
            eprintln!("could not write {}: {fault}", to.display());
            ExitCode::FAILURE
        }
    }
}
