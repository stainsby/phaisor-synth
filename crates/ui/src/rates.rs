//! Show what the engine is actually running at.
//!
//! Capability `CAP.UI.SETUP.RATES`.
//!
//! The output sample rate after decimation from the oversampled rate, and what each oversampling
//! setting is for. The oversampling factor the settings menu shows beside the rate is drawn from
//! its own list of settings.
//!
//! The rate shown is the rate the device granted, never the rate requested: the two can differ,
//! and a silent fallback to 48 kHz would play every note at the wrong pitch into a device running
//! at another rate, with nothing on screen to say so.

use crate::steps::whole_step;
use crate::words::grouped;
use phaisor_engine::render::Quality;

#[cfg(test)]
mod tests;

/// The output sample rate the engine is running at, as text for the screen: the rate the device
/// granted.
///
/// `granted` is `None` before an output is open, and what is shown then says so rather than
/// guessing a rate.
///
/// implements: CAP.UI.SETUP.RATES
#[must_use]
pub(crate) fn running(granted: Option<f64>) -> String {
    match granted {
        None => "no output open".to_owned(),
        // An audio device reports its rate as a `u32`, so that range holds any rate there is to
        // show. The digits are grouped by a narrow no-break space: 48 000 rather than 48000.
        Some(rate) => format!(
            "{} Hz",
            grouped(whole_step(rate, 0..=u32::MAX, 0), '\u{202f}')
        ),
    }
}

/// What an oversampling setting is for, in one line, which its button's hover text gives after the
/// setting's name. It does not repeat the name: the lowest's hover text already begins
/// "Oversampling off".
///
/// The lowest is described as a choice of character, not as the bottom of a quality scale: at a
/// factor of one a bright tone audibly aliases, and wanting that is legitimate.
pub(crate) const fn purpose(quality: Quality) -> &'static str {
    match quality {
        Quality::Raw => "aliasing and all — the character of a 1980s digital synthesiser",
        Quality::Light => "cheap, and enough for gentle tones",
        Quality::Balanced => {
            "clean enough for most playing, at a cost most machines will not notice"
        }
        Quality::Fine => "for bright, heavily modulated patches",
        Quality::Finest => "for when nothing but the cleanest will do, and there is time to spare",
    }
}
