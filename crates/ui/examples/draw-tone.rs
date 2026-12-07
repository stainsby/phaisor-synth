//! Write an SVG drawing of one operator's waveform, for inspection. The four optional arguments are
//! the four waveform controls' positions, 0 to 1, in the engine's order (see
//! `phaisor_ui::controls`).
//!
//! Run deliberately: rendering a picture to an image costs seconds, so producing one is a program
//! and only judging it is a test.
//!
//! ```text
//! cargo run -p phaisor-ui --example draw-tone -- /where/to/write.svg [c0 c1 c2 c3]
//! ```
//!
//! It carries no `implements:` marker: it is an entry point that runs `CAP.UI.OPERATOR.SHOW`,
//! which is marked where it is implemented, in `crates/ui/src/show.rs`.

use std::path::PathBuf;
use std::process::ExitCode;

use phaisor_ui::controls::{HOW_MANY, Panel};
use phaisor_ui::show::draw;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let to: PathBuf = args.next().unwrap_or_else(|| "tone.svg".to_owned()).into();

    let mut panel = Panel::default();
    for (which, text) in args.take(HOW_MANY).enumerate() {
        match text.parse::<f64>() {
            Ok(value) => {
                panel.set(which, value);
            }
            Err(fault) => {
                eprintln!(
                    "control {which} must be a number from 0 to 1, and {text:?} is not: {fault}"
                );
                return ExitCode::FAILURE;
            }
        }
    }

    let drawing = match draw(&panel, 900, 300) {
        Ok(drawing) => drawing,
        Err(fault) => {
            eprintln!("could not draw: {fault}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(fault) = std::fs::write(&to, drawing.svg.as_bytes()) {
        eprintln!("could not write {}: {fault}", to.display());
        return ExitCode::FAILURE;
    }
    println!("wrote {} for controls {:?}", to.display(), panel.values());
    ExitCode::SUCCESS
}
