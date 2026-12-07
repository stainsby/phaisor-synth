//! Start the instrument's interface.
//!
//! ```text
//! cargo run -p phaisor-ui --bin phaisor-ui
//! ```
//!
//! Anything starting this for a test must clear `WAYLAND_DISPLAY` and force the X11 backend, or
//! it silently attaches to the host's display and draws nothing on the virtual display.
//!
//! It carries no `implements:` marker: it is an entry point that runs `CAP.UI.RUN`, which is
//! marked where it is implemented, in `crates/ui/src/run.rs`.
fn main() -> std::process::ExitCode {
    phaisor_ui::run::run()
}
