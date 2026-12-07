//! Whether the instrument's output reproduces the waveform that was designed.
//!
//! Capability `CAP.TOOLING.ANALYSIS.REPRODUCE`.
//!
//! Other measurements are taken inside the engine: the waveform layer's own arithmetic, or the
//! renderer's aliasing. This one compares the waveform a player designs with what the instrument
//! actually outputs for it, through the whole signal path, so that a waveform designed smooth that
//! comes out harsh is caught by a test.
//!
//! The comparison is exact. A designed waveform repeats once per cycle, so all of its energy sits
//! at harmonics of the note and nowhere else. If the pitch lands exactly on a bin, every harmonic
//! lands exactly on a bin too, and the comparison is a direct reading of one number against
//! another with no leakage to argue about. A key's pitch is fixed by the keyboard, so the sample
//! rate is adjusted instead: a device grants a rate rather than being told one, so a rate near but
//! not exactly 48 kHz is an ordinary rate for this code to run at.

use std::num::NonZeroUsize;

use phaisor_engine::op::{Key, ModulationIndex};
use phaisor_engine::render::{Quality, SampleRate};
use phaisor_engine::wave::{Controls, Phase, Unit, Waveform, prepare};
use phaisor_io::audio::as_the_device_receives_it;
use phaisor_io::notes::{Message, frequency_of};
use phaisor_io::sound::Sound;

pub use phaisor_io::audio::SampleFormat;

use crate::DEVICE_BLOCK;
use crate::convert::{count_to_f64, to_count};
use crate::spectrum::{Block, Taper, spectrum, unrelated};
use crate::{level, offline};

#[cfg(test)]
mod tests;

/// The FFT size of each measurement. A power of two, as the spectrum requires.
pub const WINDOW: usize = 16_384;

/// The number of points at which one cycle of the designed waveform is evaluated.
///
/// Sets how many of the design's harmonics can be known: half this many. Far more than the
/// comparison uses, so that the target is never the limiting side.
pub const CYCLE_POINTS: usize = 4_096;

/// How far below the design's strongest harmonic, in dB, a designed harmonic is still held to its
/// level.
///
/// A harmonic designed further down than this is too weak to hear beside the strongest, and what
/// is produced in its place is set by whatever else lands there, the device's quantisation noise
/// and any aliasing, rather than by the design, so a disagreement there says nothing about whether
/// the design is reproduced.
pub const HELD_TO_DESIGN_DB: f64 = -80.0;

/// The number of harmonics compared.
///
/// Enough to cover the part of the spectrum heard as the waveform's character. Beyond this the
/// designed waveform's own energy is far below audibility.
pub const HARMONICS: usize = 48;

/// The sample rate to run near, in Hz.
pub const NEAR_RATE: f64 = 48_000.0;

/// The block the instrument fills at a time: the block it requests from an audio device, so that
/// the measurement runs the signal path as a player's device runs it.
const BLOCK: NonZeroUsize = DEVICE_BLOCK;

/// The waveform of the modulator in the modulated case: all four waveform controls at one half.
///
/// A carrier alone makes almost no aliasing at the measured note, so a measurement that separates
/// aliasing from error in the waveform has nothing to separate. The modulated case adds this
/// modulator, at [`MODULATOR_RATIO`] and [`MODULATOR_AMOUNT`], and with it partials the carrier
/// alone does not make, some of them beyond the Nyquist frequency. These values change only if
/// that case is redefined.
const MODULATOR_CONTROLS: Controls = Controls {
    interior: Unit::HALF,
    shape: [Unit::HALF; 3],
};
/// The frequency ratio of that modulator.
const MODULATOR_RATIO: f64 = 2.0;
/// The modulation index of that modulator.
const MODULATOR_AMOUNT: f64 = 1.5;

/// Each design's name and its four control values, in the order the interface shows them: the
/// interior point, then the three that choose the shape. See [`designs`].
const DESIGNS: [(&str, [f64; 4]); 6] = [
    ("almost the note alone", [1.0, 0.125, 0.0, 0.75]),
    ("the note well clear", [0.125, 0.25, 0.375, 0.75]),
    ("the note just ahead", [0.75, 0.25, 0.625, 0.125]),
    ("the note and its octave level", [0.25, 0.5, 0.875, 0.875]),
    ("the octave ahead", [0.375, 0.25, 1.0, 0.25]),
    ("the octave far ahead", [0.05, 0.9, 0.1, 0.6]),
];

/// A waveform designed with the interface's four waveform controls.
#[derive(Debug, Clone, Copy)]
pub struct Design {
    /// The name shown in a report.
    pub name: &'static str,
    /// The four waveform controls.
    pub controls: Controls,
}

impl Design {
    /// The four control values, in the order the interface shows them: the interior point, then
    /// the three that choose the shape.
    #[must_use]
    pub const fn values(&self) -> [f64; 4] {
        let [first, second, third] = self.controls.shape;
        [
            self.controls.interior.get(),
            first.get(),
            second.get(),
            third.get(),
        ]
    }
}

/// A range of designs, graded by how far the fundamental stands above every other harmonic.
///
/// Chosen by measurement, not by eye: settings picked by eye for looking smooth or rich can all be
/// dominated by their second harmonic, so the range spans nothing. A waveform crossing zero four
/// times per cycle is not a gentle waveform, whatever its name.
///
/// Each design is the setting a sweep of the whole control space found closest to a target
/// margin, where the margin is how far the fundamental stands above the strongest other harmonic.
/// The range runs from a waveform that is almost the fundamental alone to one whose fundamental is
/// 20 dB below its own second harmonic.
///
/// # Panics
///
/// Never: every control value in the table of designs is within 0 to 1.
#[must_use]
pub fn designs() -> [Design; 6] {
    let unit = |value: f64| Unit::new(value).expect("every design's controls are within 0 to 1");
    DESIGNS.map(|(name, [interior, first, second, third])| Design {
        name,
        controls: Controls {
            interior: unit(interior),
            shape: [unit(first), unit(second), unit(third)],
        },
    })
}

/// The engine's prepared waveform for a design.
///
/// implements: CAP.TOOLING.ANALYSIS.REPRODUCE
/// uses: CAP.ENGINE.WAVE.PREPARE
#[must_use]
pub fn shape_of(design: &Design) -> Waveform {
    prepare(design.controls)
}

/// The patch one measurement is taken of: the design alone as a carrier, or the design modulated
/// by the modulator [`MODULATOR_CONTROLS`] describes, at the oversampling setting asked for.
///
/// No envelope, deliberately. Every measurement in this module is of a waveform's spectrum, and an
/// envelope changing the level during the measured window would add its own sidebands.
fn sound_for(design: &Design, asked: Asked) -> Sound {
    let mut sound = if asked.modulated {
        Sound::two_operators(
            design.controls,
            MODULATOR_CONTROLS,
            MODULATOR_RATIO,
            ModulationIndex::new(MODULATOR_AMOUNT)
                .expect("the modulator's amount is a real amount"),
        )
    } else {
        Sound::one_operator(design.controls)
    };
    sound.quality = asked.quality;
    sound
}

/// The request made to the instrument for one measurement.
#[derive(Debug, Clone, Copy)]
pub struct Asked {
    /// The key.
    pub note: Key,
    /// The velocity.
    pub velocity: u8,
    /// The oversampling setting.
    pub quality: Quality,
    /// Whether the design is modulated, at ratio 2 and modulation index 1.5, by a modulator whose
    /// four waveform controls are all at one half: the case that gives aliasing something to
    /// measure, since a carrier alone makes almost none.
    pub modulated: bool,
    /// The audio device's sample format.
    pub format: SampleFormat,
}

impl Default for Asked {
    /// One note at maximum velocity, at the instrument's opening oversampling setting, into a
    /// device taking 16-bit integers.
    ///
    /// Not modulated: the carrier alone is what the interface draws, and what is held to the
    /// design.
    fn default() -> Self {
        Self {
            note: Key::new(57).expect("A3 is a key"),
            velocity: 127,
            quality: Quality::DEFAULT,
            modulated: false,
            format: SampleFormat::I16,
        }
    }
}

/// The instrument's output for one measurement.
#[derive(Debug, Clone)]
pub struct Heard {
    /// The samples the signal path produced, before the device's sample-format conversion.
    pub produced: Vec<f64>,
    /// The same samples as the device receives them, through the real conversion.
    pub received: Vec<f64>,
    /// The sample rate, in Hz.
    pub rate: f64,
    /// The note's fundamental, in Hz.
    pub pitch: f64,
    /// The bin the fundamental lands on.
    pub place: usize,
    /// The largest absolute sample value before conversion.
    pub peak: f64,
    /// The fraction of samples beyond full scale, and therefore clipped by the conversion.
    pub clipped: f64,
}

/// Plays one design through the instrument's own signal path and keeps the output.
///
/// This is the instrument, not a model of it. The samples come from `CMP.IO`'s block filler,
/// through the same headroom scaling, note handling and renderer a player hears, and are then put
/// through the sample-format conversion a real device applies. Only the audio hardware is absent.
///
/// The sample rate is chosen so that the note's pitch lands exactly on a bin; it is within a
/// fraction of a percent of 48 kHz.
///
/// implements: CAP.TOOLING.ANALYSIS.REPRODUCE
/// uses: CAP.IO.PLAY
/// uses: CAP.ENGINE.RENDER.SETTINGS
///
/// # Panics
///
/// Never: every key's pitch is above zero, and so is the rate set from it.
#[must_use]
pub fn play(design: &Design, asked: Asked) -> Heard {
    let pitch = frequency_of(asked.note).get();
    // The bin spacing is the sample rate divided by the FFT size, so the pitch lands exactly on
    // the bin below when the rate is set from it. The bin is chosen to put the rate as near
    // 48 kHz as an integer bin index allows.
    let place = (pitch * count_to_f64(WINDOW) / NEAR_RATE).round().max(1.0);
    let rate = pitch * count_to_f64(WINDOW) / place;

    let mut player = offline::player(
        &sound_for(design, asked),
        SampleRate::new(rate).expect("a rate near 48,000 is above zero"),
        BLOCK,
    );

    // The note starts with the first sample, and a whole window's worth is played and discarded
    // before the measured window, so that none of the note's onset is in it.
    let note_on = Message::NoteOn {
        note: asked.note,
        velocity: asked.velocity,
    };
    let mut produced = offline::play(&mut player, &[(0, note_on)], 2 * WINDOW);
    produced.drain(..WINDOW);

    let peak = level::peak(&produced);
    let outside = produced.iter().filter(|s| s.abs() > 1.0).count();
    let received = produced
        .iter()
        .map(|&s| as_the_device_receives_it(s, asked.format))
        .collect();

    Heard {
        produced,
        received,
        rate,
        pitch,
        place: to_count(place),
        peak,
        clipped: count_to_f64(outside) / count_to_f64(WINDOW),
    }
}

/// One harmonic, as designed and as produced.
#[derive(Debug, Clone, Copy)]
pub struct Harmonic {
    /// The harmonic number. 1 is the fundamental.
    pub which: usize,
    /// Its frequency, in Hz.
    pub frequency: f64,
    /// Its level in the designed waveform, in dB below the design's strongest harmonic.
    pub designed: f64,
    /// Its level in the output, in dB below the output's strongest harmonic.
    pub produced: f64,
    /// Whether the harmonic is below the Nyquist frequency. A harmonic above it cannot be
    /// reproduced by anything, and counting it as a failure would be misleading.
    pub representable: bool,
}

impl Harmonic {
    /// The produced level's departure from the designed level, in dB. Positive means stronger
    /// than designed.
    #[must_use]
    pub fn difference(&self) -> f64 {
        self.produced - self.designed
    }
}

/// The strongest single frequency in the output that is not a harmonic of the note.
///
/// The whistle a listener notices first, and the figure that tells aliasing, which folds a
/// harmonic to a frequency that follows from the note and the sample rate, from a fault in the
/// waveform itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffHarmonic {
    /// Its frequency, in Hz.
    pub frequency: f64,
    /// Its level against the strongest harmonic, in dB.
    pub decibels: f64,
}

/// The whole comparison for one design.
#[derive(Debug, Clone)]
pub struct Comparison {
    /// The design.
    pub design: Design,
    /// The request made to the instrument.
    pub asked: Asked,
    /// Each harmonic, designed against produced.
    pub harmonics: Vec<Harmonic>,
    /// Unrelated energy relative to the energy at the harmonics and one bin either side, in dB, as
    /// [`crate::spectrum::unrelated`] separates them. A periodic waveform cannot produce any, so
    /// all of it is a fault. Negative infinity where there is none.
    pub unrelated_decibels: f64,
    /// The strongest single frequency off the harmonics, or `None` where nothing arrives there.
    pub loudest_unrelated: Option<OffHarmonic>,
    /// The largest absolute sample value before the device's conversion. Above 1 the conversion
    /// clips it.
    pub peak: f64,
    /// The fraction of samples the conversion clipped.
    pub clipped: f64,
    /// The sample rate of the measurement, in Hz.
    pub rate: f64,
    /// The note's fundamental, in Hz.
    pub pitch: f64,
}

impl Comparison {
    /// The largest disagreement between designed and produced, across the harmonics below the
    /// Nyquist frequency, in dB.
    #[must_use]
    pub fn worst_difference(&self) -> f64 {
        self.harmonics
            .iter()
            .filter(|h| h.representable && h.designed > HELD_TO_DESIGN_DB)
            .fold(0.0_f64, |most, h| most.max(h.difference().abs()))
    }

    /// Whether the output is the designed waveform, within a given tolerance.
    ///
    /// The tolerance is the caller's, because what counts as reproducing a waveform is a judgement
    /// about listening and not a fact about arithmetic.
    #[must_use]
    pub fn reproduces_within(&self, decibels: f64) -> bool {
        self.worst_difference() <= decibels
    }
}

/// The designed waveform's own harmonics: the energy at each harmonic.
///
/// Computed from the waveform itself over exactly one cycle, so it is the design and not a render
/// of it.
///
/// implements: CAP.TOOLING.ANALYSIS.REPRODUCE
/// uses: CAP.ENGINE.WAVE.EVALUATE
/// uses: CAP.TOOLING.ANALYSIS.SPECTRUM
///
/// # Panics
///
/// If the cycle length is not a power of two, which it is by construction.
#[must_use]
pub fn designed_harmonics(shape: &Waveform) -> Vec<f64> {
    let cycle: Vec<f64> = (0..CYCLE_POINTS)
        .map(|index| {
            let along = count_to_f64(index) / count_to_f64(CYCLE_POINTS);
            let at = Phase::new(along).expect("a fraction below one is a position in the cycle");
            shape.evaluate(at)
        })
        .collect();
    let block = Block::new(&cycle).expect("a power of two of real samples");
    // The sample rate here is one cycle per second, which makes bin `h` exactly harmonic `h`.
    // Nothing else about the rate matters to a waveform.
    // Rectangular: this block is exactly one cycle of the waveform, so it repeats seamlessly, and
    // a window would only blur harmonics that already lie exactly on bins.
    spectrum(block, count_to_f64(CYCLE_POINTS), Taper::Rectangular)
        .energies()
        .to_vec()
}

/// Compares one design with the instrument's output for it.
///
/// implements: CAP.TOOLING.ANALYSIS.REPRODUCE
/// uses: CAP.TOOLING.ANALYSIS.SPECTRUM
///
/// # Panics
///
/// Never in practice: the window is a power of two by construction, and [`play`] sets the rate so
/// that the note's pitch lands exactly on a bin.
#[must_use]
pub fn compare(design: &Design, asked: Asked) -> Comparison {
    let heard = play(design, asked);
    let designed = designed_harmonics(&shape_of(design));

    let block = Block::new(&heard.received).expect("a power of two of samples");
    // Rectangular: `play` sets the sample rate so that the note's pitch lands exactly on a bin,
    // the same construction the aliasing table relies on.
    let produced = spectrum(block, heard.rate, Taper::Rectangular);
    let energies = produced.energies();

    let loudest_designed = designed
        .iter()
        .skip(1)
        .take(HARMONICS)
        .fold(0.0_f64, |most, &e| most.max(e));
    let mut loudest_produced = 0.0_f64;
    for which in 1..=HARMONICS {
        if let Some(&energy) = energies.get(which * heard.place) {
            loudest_produced = loudest_produced.max(energy);
        }
    }

    let nyquist = heard.rate / 2.0;
    let harmonics = (1..=HARMONICS)
        .map(|which| {
            let frequency = heard.pitch * count_to_f64(which);
            let designed_energy = designed.get(which).copied().unwrap_or(0.0);
            let produced_energy = energies.get(which * heard.place).copied().unwrap_or(0.0);
            Harmonic {
                which,
                frequency,
                designed: decibels(designed_energy, loudest_designed),
                produced: decibels(produced_energy, loudest_produced),
                representable: frequency < nyquist,
            }
        })
        .collect();

    // Everything more than one bin from a harmonic. A waveform repeating once per cycle can put
    // energy nowhere else, so all of this was added by the instrument.
    let note = produced
        .note_at(heard.pitch)
        .expect("the rate is set so that the pitch lands on a bin");
    let split = unrelated(&produced, note, 1);

    Comparison {
        design: *design,
        asked,
        harmonics,
        unrelated_decibels: split.decibels(),
        loudest_unrelated: split.loudest_unrelated_hz.map(|frequency| OffHarmonic {
            frequency,
            decibels: split.loudest_decibels(),
        }),
        peak: heard.peak,
        clipped: heard.clipped,
        rate: heard.rate,
        pitch: heard.pitch,
    }
}

/// One energy relative to another, in dB, by the convention [`crate::spectrum::Split::decibels`]
/// reports unrelated energy by: no energy against some is negative infinity, and anything against
/// none is positive infinity, rather than an arithmetic failure.
fn decibels(energy: f64, against: f64) -> f64 {
    if against <= 0.0 {
        return f64::INFINITY;
    }
    if energy <= 0.0 {
        return f64::NEG_INFINITY;
    }
    level::power_db(energy / against)
}
