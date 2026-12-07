//! The aliasing table: unrelated energy at every oversampling setting, for a fixed set of test
//! notes.
//!
//! Capability `CAP.TOOLING.ANALYSIS.ALIASING`.

use std::fmt::Write as _;

use phaisor_engine::graph::FeedbackState;
use phaisor_engine::lfo::LfoClock;
use phaisor_engine::op::{Frequency, FrequencyRatio, ModulationIndex, Moment};
use phaisor_engine::render::{Level, Quality, Renderer, SampleRate, Voice};
use phaisor_engine::wave::{Controls, Phase, Unit, Waveform, prepare};

use crate::convert::count_to_f64;
use crate::spectrum::{Block, Taper, spectrum, unrelated};

#[cfg(test)]
mod tests;

/// The full table's FFT size, in samples.
///
/// A power of two, because the transform needs one. Larger than strictly necessary, so that the
/// bins are close enough together for each test pitch to be chosen at an odd bin index: see
/// [`PLACES`].
pub const WINDOW: usize = 16_384;

/// The FFT size of the tests that run under the verification command.
///
/// A quarter of the full table's, because the full table takes a minute in an unoptimised build
/// and the verification command has to stay quick. The cost: the bins are four times wider, so the
/// figures are coarser than the table's. Every test pitch still lands exactly on a bin, at an odd
/// bin index.
pub const QUICK_WINDOW: usize = 4_096;

/// The bin indices of the two test notes the quick measurements use: one low, one high.
///
/// The extremes of the full set rather than the middle, because aliasing is worst at the extremes
/// and that is where faults have been found.
pub const QUICK_PLACES: [usize; 2] = [33, 257];

/// The sample rate of every measurement, in Hz.
pub const RATE: f64 = 48_000.0;

/// The bin index of each test note's fundamental.
///
/// Each is chosen so that aliased energy lands clear of the note's harmonics; that is the design
/// of this table. A pitch has to land exactly on a bin, so its bin index is an integer. A harmonic
/// aliased `k` times around the sample rate lands `(k × window) mod place` bins from one of the
/// note's harmonics; if that is within [`GUARD`], the measurement counts the alias as part of the
/// note and reports the output cleaner than it is. An odd index is necessary but not sufficient:
/// 129 fails, because 16,384 is one more than 127 × 129, so every harmonic aliased once lands
/// beside a harmonic. The rule each index here meets: every harmonic above Nyquist, up to
/// [`FOLDS_CHECKED`] times the sample rate, aliases back below Nyquist onto a bin more than
/// [`GUARD`] bins from every harmonic of the note. `no_test_pitch_lets_folding_land_on_a_harmonic`
/// checks it.
pub const PLACES: [usize; 4] = [35, 131, 513, 1025];

/// The highest multiple of the sample rate to which a test note's harmonics are followed when
/// checking where they alias.
///
/// Energy above four times the sample rate is not followed. This is reasoned, not measured: a
/// harmonic that high is far quieter than those aliasing nearer.
pub const FOLDS_CHECKED: usize = 4;

/// The modulation indices measured, from none to very bright.
pub const AMOUNTS: [f64; 3] = [0.0, 1.0, 4.0];

/// The number of bins either side of each harmonic that count as part of the note.
pub const GUARD: usize = 1;

/// One measurement: one test note at one oversampling setting.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    /// The oversampling setting.
    pub quality: Quality,
    /// The note's fundamental, in Hz.
    pub pitch: f64,
    /// The modulation index.
    pub amount: f64,
    /// Total unrelated energy relative to the note's harmonics, in dB, summed across the whole
    /// spectrum. More negative is cleaner.
    pub decibels: f64,
    /// The strongest unrelated bin relative to the strongest harmonic, in dB. This is the figure
    /// closest to what a listener notices.
    pub loudest_decibels: f64,
    /// The guard width the measurement used, in bins.
    pub guard: usize,
}

/// The waveform every measurement uses.
///
/// Bright rather than gentle: the interior control sits near the end of its travel, where the
/// waveform carries the most high-frequency energy and therefore aliases the worst. A table
/// measured on a gentle waveform would be reassuring and useless.
#[must_use]
pub fn test_waveform() -> Waveform {
    prepare(test_controls())
}

/// The same waveform, before it is prepared.
///
/// # Panics
///
/// Never: the four figures below are within 0 to 1.
#[must_use]
pub fn test_controls() -> Controls {
    let unit = |v: f64| Unit::new(v).expect("these control values are within 0 to 1");
    Controls {
        interior: unit(0.05),
        shape: [unit(0.9), unit(0.1), unit(0.6)],
    }
}

/// One window of output from a modulator driving a carrier, ready to be measured.
///
/// The window starts one second into the note rather than at note-on, so that the renderer's
/// decimation filter has signal on both sides rather than the silence before the note. Measuring
/// the start of a note would measure the onset transient, not the aliasing.
///
/// # Panics
///
/// Where `place` is 0, or `amount` is negative or not finite, as [`sound_at_window`].
#[must_use]
pub fn sound_at(quality: Quality, place: usize, amount: f64) -> Vec<f64> {
    sound_at_window(quality, place, amount, WINDOW)
}

/// The same, at a given window length.
///
/// Separate so that the tests under the verification command can use a shorter window than the
/// full table, without the two drifting into two different definitions of the same test note.
///
/// # Panics
///
/// Where `place` is 0, which is no pitch, or `amount` is negative or not finite, which is no
/// modulation index. Every bin index and amount this crate passes is a positive constant.
#[must_use]
pub fn sound_at_window(quality: Quality, place: usize, amount: f64, window: usize) -> Vec<f64> {
    let shape = test_waveform();
    let pitch_hz = pitch_of_window(place, window);
    let start = Phase::new(0.0).expect("zero is a position within the cycle");
    let one_second = Moment::new(1.0).expect("one second is a moment");
    // The modulator is at ratio 1, so every sideband it adds is a harmonic of the note. Anything
    // off a harmonic therefore comes from aliasing alone, which makes this table a measurement of
    // aliasing rather than of the patch's brightness.
    let voice = Voice::carrier_and_modulator(
        &shape,
        Frequency::new(pitch_hz).expect("every test pitch is above zero"),
        start,
        Level::DX7_FULL,
        &shape,
        FrequencyRatio::ONE,
        ModulationIndex::new(amount).expect("every test amount is finite and not negative"),
    );

    let mut samples = vec![0.0; window];
    let mut renderer = Renderer::new(quality, window);
    renderer.render(
        &voice,
        SampleRate::new(RATE).expect("the rate is above zero"),
        one_second,
        LfoClock::alone(one_second),
        &mut FeedbackState::new(),
        &mut samples,
    );
    samples
}

/// The frequency of a bin index in the full table, in Hz.
#[must_use]
pub fn pitch_of(place: usize) -> f64 {
    pitch_of_window(place, WINDOW)
}

/// The frequency of a bin index at a given window length, in Hz.
#[must_use]
pub fn pitch_of_window(place: usize, window: usize) -> f64 {
    count_to_f64(place) * RATE / count_to_f64(window)
}

/// The whole table: every test note at every oversampling setting.
///
/// It takes no arguments deliberately. The set of test notes is part of the capability's
/// definition: varying it between runs would make two tables incomparable.
///
/// It measures and does not judge. How low unrelated energy must be before it stops mattering is
/// a question of hearing, and that bar is set by listening, from this table's figures.
///
/// # Panics
///
/// Never: the window is a power of two and every test pitch lands exactly on a bin, by
/// construction of [`WINDOW`] and [`PLACES`].
///
/// implements: CAP.TOOLING.ANALYSIS.ALIASING
/// uses: CAP.ENGINE.RENDER.SETTINGS
/// uses: CAP.ENGINE.RENDER.BLOCK
#[must_use]
pub fn table() -> Vec<Row> {
    let mut rows = Vec::new();
    for &place in &PLACES {
        for &amount in &AMOUNTS {
            for quality in Quality::ALL {
                let samples = sound_at(quality, place, amount);
                let block = Block::new(&samples).expect("the window is a power of two");
                // Rectangular, which is correct here: the test pitch lands on a bin by
                // construction, so the block holds a whole number of cycles and joins its own
                // repetition smoothly. `note_at` below refuses a pitch that does not, which
                // enforces it.
                let measured = spectrum(block, RATE, Taper::Rectangular);
                let note = measured
                    .note_at(pitch_of(place))
                    .expect("every test pitch is a whole number of places by construction");
                let split = unrelated(&measured, note, GUARD);
                rows.push(Row {
                    quality,
                    pitch: pitch_of(place),
                    amount,
                    decibels: split.decibels(),
                    loudest_decibels: split.loudest_decibels(),
                    guard: GUARD,
                });
            }
        }
    }
    rows
}

/// The table as a Markdown table, in a fixed layout so that two runs compare line by line.
#[must_use]
pub fn table_as_text(rows: &[Row]) -> String {
    let mut out = String::from(
        "| Pitch (cycles/s) | Modulation | Setting | Oversampling | Unrelated energy, total (dB) | Loudest unwanted tone (dB) |\n\
         |---|---|---|---|---|---|\n",
    );
    for row in rows {
        // Writing to a `String` cannot fail.
        let _ = writeln!(
            out,
            "| {:.2} | {:.1} | {} | {} | {:.1} | {:.1} |",
            row.pitch,
            row.amount,
            row.quality.name(),
            row.quality.factor(),
            row.decibels,
            row.loudest_decibels
        );
    }
    out
}
