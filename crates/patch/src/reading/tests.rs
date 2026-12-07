//! What quantising an imported patch to the screen's display steps costs it, measured.

use phaisor_engine::graph::OPERATORS;
use phaisor_engine::op::{ModulationIndex, Tuning, Velocity, VelocitySensitivity};
use phaisor_engine::render::Level;
use phaisor_engine::wave::MOST_LIKE_A_SINE;

use super::{
    SINE_ON_THE_DIALS, coarse_steps, cycles_on_the_reading, level_on_the_reading, level_reading,
    ratio_on_the_rings,
};
use crate::dx7::{self, UnpackedOperator, VOICES};
use crate::tests::support::{exactly_zero, the_dx7_collection, varied_bank};

/// The tolerance table: each bound with the measurement or reasoning it came from. The only place
/// these numbers are written.
mod bound {
    /// The most an imported frequency may move, in cents. A chosen limit, not a measurement: the
    /// measured worst over every setting the DX7 can hold is 0.00863 cents for a ratio and 0.00639
    /// cents for a fixed frequency, printed by the test.
    pub const PITCH_CENTS: f64 = 0.01;
    /// The most any of an imported operator's four waveform controls may move, as a fraction of the
    /// control's range. Measured on 2026-11-03: 6.42e-8, the second control.
    pub const SHAPE: f64 = 6.5e-8;
    /// The most an imported operator's Level may move, in dB: half the 0.1 dB the Level dial reads
    /// to.
    pub const LEVEL_DECIBELS: f64 = 0.05;
    /// The most an imported operator's Modulation or Feedback may move: half the 0.0001 each reads
    /// to. Reasoned rather than measured: an amount raised by what Vel sens added is quantised to
    /// that step, which moves it by at most half a step. The measured worst is printed by
    /// `an_imported_operator_plays_as_the_dx7_played_it_at_every_velocity`.
    pub const AMOUNT: f64 = 0.000_05;
    /// Floating-point error left once the steps are accounted for: the raise and this instrument's
    /// gain multiplied, rather than the DX7's gain taken whole, a few units in the last place.
    /// Reasoned, not measured.
    pub const ROUNDING: f64 = 1e-12;
}

/// The interval between two frequencies, in cents.
fn cents_between(a: f64, b: f64) -> f64 {
    (1200.0 * (a / b).log2()).abs()
}

/// How far an operator's imported frequency is from the DX7's, in cents.
fn moved_by(from: &UnpackedOperator, tuning: Tuning) -> f64 {
    match tuning {
        Tuning::Ratio { ratio, .. } => cents_between(ratio.get(), dx7::ratio_of(from)),
        Tuning::Fixed { at, .. } => cents_between(at.get(), dx7::fixed_pitch_of(from).get()),
    }
}

/// An imported frequency moves by no more than its bound, over every coarse and fine setting and
/// every fixed-frequency setting the DX7 can hold.
#[test]
fn an_imported_pitch_moves_by_no_more_than_its_bound() {
    let mut worst_ratio = 0.0_f64;
    for coarse in 0..32_u8 {
        for fine in 0..100_u8 {
            let exact =
                if coarse == 0 { 0.5 } else { f64::from(coarse) } * (1.0 + f64::from(fine) / 100.0);
            worst_ratio = worst_ratio.max(cents_between(ratio_on_the_rings(exact), exact));
        }
    }
    let mut worst_fixed = 0.0_f64;
    for hundredths in 0..400_u16 {
        let exact = 10.0_f64.powf(f64::from(hundredths) / 100.0);
        worst_fixed = worst_fixed.max(cents_between(cycles_on_the_reading(exact), exact));
    }
    println!(
        "every setting: a ratio moves by at most {worst_ratio:.5} cents, a fixed pitch by at most \
         {worst_fixed:.5}"
    );
    assert!(worst_ratio <= bound::PITCH_CENTS && worst_fixed <= bound::PITCH_CENTS);
}

/// An imported frequency moves by no more than its bound over every operator of every voice in the
/// DX7 bank collection, as imported.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn an_imported_pitch_from_the_dx7_collection_moves_by_no_more_than_its_bound() {
    let banks = the_dx7_collection();
    let (mut sounds, mut operators, mut moved, mut worst) = (0, 0, 0, 0.0_f64);
    let mut worst_at = String::new();
    for bank in &banks {
        let Ok(bytes) = std::fs::read(bank) else {
            continue;
        };
        for voice in 1..=VOICES {
            let (Ok(unpacked), Ok(patch)) =
                (dx7::unpack(&bytes, voice), dx7::import(&bytes, voice))
            else {
                continue;
            };
            sounds += 1;
            for (stored, from) in unpacked.operators.iter().enumerate() {
                let cents = moved_by(from, patch.operators[OPERATORS - stored - 1].tuning);
                operators += 1;
                if cents > 0.0 {
                    moved += 1;
                }
                if cents > worst {
                    worst = cents;
                    worst_at =
                        format!("{} voice {voice} op {}", bank.display(), OPERATORS - stored);
                }
            }
        }
    }
    println!(
        "{sounds} sounds in {} banks, {operators} operators: {moved} pitches moved, the largest by \
         {worst:.6} cents ({worst_at})",
        banks.len()
    );
    assert!(
        worst <= bound::PITCH_CENTS,
        "an imported pitch moved by {worst} cents, past the bound of {}",
        bound::PITCH_CENTS
    );
}

/// Every operator of every voice of a bank file plays [`SINE_ON_THE_DIALS`] once imported; returns
/// how many operators were checked. `name` names the bank in a failure.
fn every_operator_plays_the_sine_on_the_dials(name: &str, bank: &[u8]) -> usize {
    let mut operators = 0;
    for voice in 1..=VOICES {
        let Ok(patch) = dx7::import(bank, voice) else {
            continue;
        };
        for operator in &patch.operators {
            let controls = operator.controls;
            let played = [
                controls.interior.get(),
                controls.shape[0].get(),
                controls.shape[1].get(),
                controls.shape[2].get(),
            ];
            assert!(
                played == SINE_ON_THE_DIALS,
                "{name} voice {voice} plays {played:?}"
            );
            operators += 1;
        }
    }
    operators
}

/// An imported waveform moves by no more than its bound: `SINE_ON_THE_DIALS` is within the bound
/// of the most sine-like waveform, which stands for the DX7's sine, and every operator of a bank
/// with every parameter varied over its range plays `SINE_ON_THE_DIALS`.
#[test]
fn an_imported_shape_moves_by_no_more_than_its_bound() {
    let worst = SINE_ON_THE_DIALS
        .iter()
        .zip(MOST_LIKE_A_SINE)
        .map(|(on, raw)| (on - raw).abs())
        .fold(0.0_f64, f64::max);
    println!("the largest move of a shape control: {worst:.3e} of its range");
    assert!(worst <= bound::SHAPE, "a shape control moved by {worst}");

    let operators = every_operator_plays_the_sine_on_the_dials("the varied bank", &varied_bank());
    assert_eq!(operators, VOICES * OPERATORS, "every operator was imported");
}

/// Every operator of every voice in the DX7 bank collection plays `SINE_ON_THE_DIALS` once
/// imported.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn an_imported_shape_from_the_dx7_collection_is_the_sine_on_the_dials() {
    let mut operators = 0;
    for bank in the_dx7_collection() {
        let Ok(bytes) = std::fs::read(&bank) else {
            continue;
        };
        operators +=
            every_operator_plays_the_sine_on_the_dials(&bank.display().to_string(), &bytes);
    }
    assert!(operators > 0, "the collection holds operators to check");
    println!("{operators} imported operators across the collection, every one on the dials");
}

/// The coarse steps run from 1/8 to 32 in strictly ascending order, which splitting a ratio onto
/// them relies on.
#[test]
fn the_coarse_steps_rise_from_an_eighth_to_thirty_two() {
    let steps = coarse_steps();
    assert!(steps.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(steps.first() == Some(&0.125) && steps.last() == Some(&32.0));
}

/// An imported Level moves by no more than 0.05 dB, over all hundred of the DX7's output levels at
/// all eight Vel sens settings, reads at or below the top of the dial, and lands on a step the
/// Level dial reads, so its reading types back exactly. Output level 0 stays silent. What is
/// quantised is the output level raised by what its Vel sens added at maximum velocity, read in dB
/// below the maximum an operator can have.
#[test]
fn an_imported_level_moves_by_no_more_than_a_twentieth_of_a_decibel() {
    let mut worst = 0.0_f64;
    for output in 0..=99_u8 {
        for setting in 0..=7_u8 {
            let velocity = VelocitySensitivity::new(setting).expect("0 to 7 are the settings");
            let exact = dx7::loudness_of(output) * velocity.dx7_gain_at(Velocity::MAX);
            let mut operator = crate::OperatorSetting::unused();
            operator.level =
                Level::new(dx7::loudness_of(output)).expect("a DX7 output level is a level");
            operator.velocity = velocity;
            let held = dx7::raised_to_full_velocity(operator).level.get();
            if output == 0 {
                exactly_zero(held, "level 0 is silent");
                continue;
            }
            let moved = (20.0 * (held / exact).log10()).abs();
            worst = worst.max(moved);
            let decibels = level_reading(held).expect("an imported level above silence reads");
            assert!(decibels <= 0.0, "nothing reads above the top of the dial");
            let typed_back =
                level_on_the_reading(Level::LOUDEST.get() * 10.0_f64.powf(decibels / 20.0));
            assert!(
                typed_back.to_bits() == held.to_bits(),
                "output level {output} at Vel sens {setting} reads {decibels} dB and must type \
                 back exactly: {typed_back} is not {held}"
            );
        }
    }
    println!("an imported Level moves by at most {worst:.4} dB");
    assert!(worst <= bound::LEVEL_DECIBELS);
}

/// What [`plays_as_the_dx7_played_it`] found across one or more banks.
#[derive(Debug, Default)]
struct AtEveryVelocity {
    /// Voices compared.
    sounds: usize,
    /// Operators with a Vel sens above 0, which the import raises.
    raised: usize,
    /// The largest distance between the two Levels at any velocity, in dB.
    worst_level: f64,
    /// The largest distance between the two Modulations or Feedbacks at any velocity.
    worst_amount: f64,
}

impl AtEveryVelocity {
    /// Asserts what holds once every bank is compared, and prints the measurements.
    fn holds(&self) {
        println!(
            "{} sounds, {} operators raised by their Vel sens; at every velocity the Level is \
             within {:.4} dB of the import under the DX7's rule, and Modulation and Feedback \
             within {:.3e}",
            self.sounds, self.raised, self.worst_level, self.worst_amount
        );
        assert!(self.raised > 0, "the voices reach the raise");
        // The import under the DX7's rule holds a Level within 0.05 dB of the DX7's; quantising
        // the raised Level is a second such step, at most 0.05 dB more.
        assert!(
            self.worst_level <= 2.0 * bound::LEVEL_DECIBELS + bound::ROUNDING,
            "an imported Level moved by {} dB from the DX7's at some velocity",
            self.worst_level
        );
    }
}

/// Every operator of every voice of a bank file, imported, plays as the DX7 played it at every
/// velocity from 1 to 127, within the bounds; adds what it found to `found`. `name` names the bank
/// in a failure.
fn plays_as_the_dx7_played_it(name: &str, bank: &[u8], found: &mut AtEveryVelocity) {
    for voice in 1..=VOICES {
        let Ok(unpacked) = dx7::unpack(bank, voice) else {
            continue;
        };
        let (Ok(dx7), Ok(ours)) = (
            dx7::under_the_dx7s_rule(&unpacked),
            dx7::into_patch(&unpacked),
        ) else {
            continue;
        };
        found.sounds += 1;
        assert_eq!(dx7.algorithm, ours.algorithm);
        for (was, now) in dx7.operators.iter().zip(&ours.operators) {
            assert_eq!(
                crate::OperatorSetting {
                    level: Level::SILENT,
                    amount: ModulationIndex::NONE,
                    feedback: ModulationIndex::NONE,
                    ..*was
                },
                crate::OperatorSetting {
                    level: Level::SILENT,
                    amount: ModulationIndex::NONE,
                    feedback: ModulationIndex::NONE,
                    ..*now
                },
                "{name} voice {voice}: nothing but Level, Modulation and Feedback moves"
            );
            if was.velocity.get() > 0 {
                found.raised += 1;
            }
            for how_hard in 1..=127_u8 {
                let velocity = Velocity::new(how_hard).expect("a real velocity");
                let dx7_gain = was.velocity.dx7_gain_at(velocity);
                let gain = now.velocity.gain_at(velocity);
                let (dx7_level, level) = (was.level.get(), now.level.get());
                if dx7_level > 0.0 {
                    let apart = (20.0 * (level * gain / (dx7_level * dx7_gain)).log10()).abs();
                    found.worst_level = found.worst_level.max(apart);
                } else {
                    exactly_zero(level, "a silent operator stays silent");
                }
                // Each side is within half a step of the DX7's own figure: the import under the
                // DX7's rule quantises that figure, and the import quantises the raised one, so the
                // two differ by at most half a step plus half a step raised.
                let by = was.velocity.dx7_gain_at(Velocity::MAX);
                let allowed = bound::AMOUNT * (1.0 + by) * gain + bound::ROUNDING;
                for (dx7_amount, amount) in [
                    (was.amount.get(), now.amount.get()),
                    (was.feedback.get(), now.feedback.get()),
                ] {
                    let apart = (amount * gain - dx7_amount * dx7_gain).abs();
                    assert!(
                        apart <= allowed,
                        "{name} voice {voice}: a Modulation or Feedback of {dx7_amount} on the \
                         DX7 is {amount} here and moved by {apart} at velocity {how_hard}"
                    );
                    found.worst_amount = found.worst_amount.max(apart);
                }
            }
        }
    }
}

/// An imported operator plays as the DX7's velocity rule plays it, at every velocity.
/// For every operator of every voice of a bank with every parameter varied over its range, at
/// every velocity from 1 to 127, its Level, Modulation and Feedback times this instrument's gain
/// at that velocity are compared with the import under the DX7's rule times the DX7's gain. Both
/// are quantised to the screen's steps from the DX7's own figure, so they differ only by the
/// quantising: the Level by at most 0.1 dB, each side being within 0.05 dB of the DX7's;
/// Modulation and Feedback by at most half a step plus half a step raised. Nothing else about the
/// operator moves, the keyboard level scaling headroom included, so an operator at full output
/// with keyboard level scaling that would raise it is raised no further than on the DX7.
#[test]
fn an_imported_operator_plays_as_the_dx7_played_it_at_every_velocity() {
    let mut found = AtEveryVelocity::default();
    plays_as_the_dx7_played_it("the varied bank", &varied_bank(), &mut found);
    assert_eq!(found.sounds, VOICES, "every voice was compared");
    found.holds();
}

/// [`an_imported_operator_plays_as_the_dx7_played_it_at_every_velocity`], over every voice in the
/// DX7 bank collection.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn an_imported_operator_from_the_dx7_collection_plays_as_the_dx7_played_it_at_every_velocity() {
    let mut found = AtEveryVelocity::default();
    for bank in the_dx7_collection() {
        let Ok(bytes) = std::fs::read(&bank) else {
            continue;
        };
        plays_as_the_dx7_played_it(&bank.display().to_string(), &bytes, &mut found);
    }
    found.holds();
}
