//! Every patch plays at every velocity as the DX7's own velocity rule plays it, while velocity
//! sensitivity only ever reduces level (`ST.PLAY.01`, `ST.PATCH.03`).
//!
//! What is compared: a patch as this instrument holds it, as the import gives it, played through
//! the instrument's own player, against the same patch played by the DX7's rule: every operator's
//! Level, Modulation and Feedback multiplied by the DX7's own velocity gain
//! ([`VelocitySensitivity::dx7_gain_at`]), with the Level first clamped at the DX7's full output
//! level. That is the same arithmetic done in another order. Velocities 1, 64, 100 and 127, at
//! three keys.
//!
//! Why not sample for sample: the two orders of multiplication differ in the last place, and two
//! things in the engine turn a last-place difference into a different waveform: a feedback loop
//! past the point where it settles, which is chaotic by design, and an envelope stage at the floor,
//! where a level either is the floor or is not. Measured on 2026-11-14, one unit in the last place
//! of one operator's feedback moved a cello patch's output by 0.74 % of its peak. So what is
//! compared is what a listener hears and what the library-wide comparison measures: level, tone and
//! shape (the amplitude envelope), each in dB, with the bounds in [`bound`].
//!
//! Less what the divisor moves: the carriers are divided by the total of their Levels over one
//! carrier at full Level, the top of the Level dial, never by less than one.
//! So the two sides are divided by different amounts wherever their carriers' Levels total more
//! than one full carrier: the import carries the velocity compensation in its Levels, and the
//! import under the DX7's rule carries the velocity gain in them. The level compared is
//! therefore each side's less its own divisor, computed here from its settings ([`divisor_of`]);
//! tone and shape are compared at matched level and are unaffected.
//!
//! The DX7's factory banks are not part of this project. The tests that play them are named for
//! `the_dx7_collection`, are run deliberately, with `PHAISOR_DX7_COLLECTION` naming the folder of
//! banks, and fail where it names none:
//!
//! ```text
//! PHAISOR_DX7_COLLECTION=<folder> cargo test -p phaisor-tooling \
//!     --test velocity_only_takes_level_away -- --ignored the_dx7_collection
//! ```
//!
//! The test of operators raised across the keyboard has a twin that plays patches built here, and
//! runs every time.

use phaisor_engine::graph::Operator;
use phaisor_engine::op::{ModulationIndex, Velocity, VelocitySensitivity};
use phaisor_engine::render::Level;
use phaisor_patch::Patch;
use phaisor_patch::dx7;
use phaisor_tooling::character::character;
use phaisor_tooling::convert::count_to_f64;
use phaisor_tooling::level::{amplitude_db, energy, power_db};

mod dx7_voice;
mod playing;
use playing::{RATE, one_note};

/// The bounds, each with the largest figure the tests here measure under it. The only place these
/// numbers are written.
///
/// Measured on 2026-12-05 by the three tests in this file, each of which prints its largest figures
/// and where it found them: the factory bank's, and the two that raise a voice across the keyboard,
/// one a factory voice and one built here.
mod bound {
    /// How far apart the whole note's level may be, in dB. Reasoned on 2026-11-14: a Level raised
    /// by the velocity compensation and held on the Level dial's steps is within 0.1 dB of the
    /// Level under the DX7's rule, held on the same steps, each being within 0.05 dB of the same
    /// figure. Measured: at most 0.0949 dB, in the factory bank (voice 24 at velocity 127, key 60);
    /// 0.0711 dB and 0.0423 dB in the sounds raised across the keyboard.
    pub const LOUDNESS_DB: f64 = 0.1;
    /// How far apart the tone may be, in dB, as the library-wide comparison measures it, for the
    /// factory bank. Measured: at most 0.0366 dB (voice 10 at velocity 100, key 36). The bound is
    /// 0.1 dB, the precision that comparison states its figures to, so the import and the DX7's
    /// rule are held to agree within what it can show; the largest measured is about a third of it.
    pub const TONE_DB: f64 = 0.1;
    /// How far apart the tone may be for the sounds raised across the keyboard, which are held to
    /// this rather than to [`TONE_DB`]. Measured: at most 0.2021 dB (the eleventh factory voice at
    /// output 99 and Vel sens 7, velocity 127, key 36), and 0.0666 dB for the voice built here. The
    /// bound is about 1.2 times the largest.
    pub const TONE_ACROSS_THE_KEYBOARD_DB: f64 = 0.25;
    /// How far apart the shape (the amplitude envelope) may be, in dB, as the library-wide
    /// comparison measures it. Measured: at most 0.2055 dB, in the same note of the same sound as
    /// the largest tone figure across the keyboard; 0.0291 dB in the factory bank and 0.0174 dB for
    /// the voice built here. The bound is about 1.5 times the largest.
    pub const SHAPE_DB: f64 = 0.3;
}

/// How far apart two renders of one note are: level, tone and shape, each in dB, with where each
/// was found.
#[derive(Debug, Clone, Default)]
struct Apart {
    loudness: (f64, String),
    tone: (f64, String),
    shape: (f64, String),
}

impl Apart {
    /// The larger of each figure, and where it was found.
    fn worst(mut self, other: Self) -> Self {
        for (mine, theirs) in [
            (&mut self.loudness, other.loudness),
            (&mut self.tone, other.tone),
            (&mut self.shape, other.shape),
        ] {
            if theirs.0 > mine.0 {
                *mine = theirs;
            }
        }
        self
    }

    /// Whether every figure is within its bound, with the tone bound the test gives.
    fn within_the_bounds(&self, tone_db: f64) -> bool {
        self.loudness.0 <= bound::LOUDNESS_DB
            && self.tone.0 <= tone_db
            && self.shape.0 <= bound::SHAPE_DB
    }

    fn said(&self) -> String {
        format!(
            "loudness {:.4} dB ({}), tone {:.4} dB ({}), shape {:.4} dB ({})",
            self.loudness.0, self.loudness.1, self.tone.0, self.tone.1, self.shape.0, self.shape.1
        )
    }
}

/// The whole render's level, as its RMS, in dB.
fn loudness_db(samples: &[f64]) -> f64 {
    power_db(energy(samples) / count_to_f64(samples.len()))
}

/// The velocities every patch is played at: the softest, the middle, a firm velocity, and the
/// hardest.
const VELOCITIES: [u8; 4] = [1, 64, 100, 127];

/// The keys: low, middle and high, so that keyboard level scaling and its ceiling are exercised.
const KEYS: [u8; 3] = [36, 60, 84];

/// How long a note is held, and how long it is rendered, in seconds.
const HELD: f64 = 0.3;
const SECONDS: f64 = 0.5;

/// The DX7's first factory bank, in the collection.
const FACTORY_BANK: &str = "ROM1/ROM1A.syx";

/// The first factory bank, or a failure naming where it was looked for: a test that needs it fails
/// rather than passing having played nothing.
fn factory_bank() -> Vec<u8> {
    let bank = phaisor_test_support::dx7_collection().join(FACTORY_BANK);
    std::fs::read(&bank).unwrap_or_else(|why| panic!("{}: {why}", bank.display()))
}

/// A patch as the DX7's rule plays it, at one velocity: every operator's Level,
/// Modulation and Feedback multiplied by the DX7's own gain at that velocity, the Level first
/// clamped at the DX7's full output level, and the operator's velocity sensitivity then set to
/// none.
fn as_the_dx7s_rule_plays_it(written: &Patch, velocity: u8) -> Patch {
    let velocity = Velocity::new(velocity).expect("a real strike");
    let mut played = *written;
    for operator in &mut played.operators {
        let gain = operator.velocity.dx7_gain_at(velocity);
        let times = |amount: ModulationIndex| {
            ModulationIndex::new(amount.get() * gain).expect("a real amount")
        };
        operator.level = Level::nearest(operator.level.get().clamp(0.0, 1.0) * gain);
        operator.amount = times(operator.amount);
        operator.feedback = times(operator.feedback);
        operator.velocity = VelocitySensitivity::NONE;
    }
    played
}

/// What the engine divides a patch's carriers by: the total of their Levels over one carrier at
/// full Level, the top of the Level dial, never less than one. Computed here from the patch's own
/// settings rather than asked of the engine, so that the engine's rule is checked rather than
/// repeated.
fn divisor_of(patch: &Patch) -> f64 {
    let total: f64 = (1..=6_u8)
        .filter(|which| Operator::new(*which).is_some_and(|op| patch.algorithm.is_carrier(op)))
        .map(|which| patch.operators[usize::from(which - 1)].level.get())
        .sum();
    (total / Level::LOUDEST.get()).max(1.0)
}

/// How much louder the import is than the same patch played by the DX7's rule, in dB, from the
/// divisor alone: the rule's divisor over the import's.
fn divided_db(imported: &Patch, played: &Patch) -> f64 {
    amplitude_db(divisor_of(played) / divisor_of(imported))
}

/// The most the divisor alone moves any of these patches at any velocity, in dB, for the printed
/// record.
fn largest_divided_db(pairs: &[(String, Patch, Patch)]) -> f64 {
    pairs
        .iter()
        .flat_map(|(_, imported, under_the_rule)| {
            VELOCITIES.map(|velocity| {
                divided_db(
                    imported,
                    &as_the_dx7s_rule_plays_it(under_the_rule, velocity),
                )
                .abs()
            })
        })
        .fold(0.0, f64::max)
}

/// How far apart one note is, played from the import and by the DX7's rule, less the `divided` dB
/// the divisor alone moves it by. Two silent renders are not apart at all.
fn apart(named: &str, ours: &[f64], theirs: &[f64], divided: f64) -> Apart {
    if theirs.iter().all(|sample| *sample == 0.0) && ours.iter().all(|sample| *sample == 0.0) {
        return Apart::default();
    }
    let compared = character(theirs, ours, RATE).unwrap_or_else(|why| panic!("{named}: {why}"));
    Apart {
        loudness: (
            (loudness_db(ours) - loudness_db(theirs) - divided).abs(),
            named.to_owned(),
        ),
        tone: (compared.tone_db, named.to_owned()),
        shape: (compared.shape_db, named.to_owned()),
    }
}

/// Plays `imported`, and `under_the_rule` by the DX7's rule, at every velocity and key, and returns
/// the largest of each figure and where it was found.
fn worst_between(named: &str, imported: &Patch, under_the_rule: &Patch) -> Apart {
    let mut worst = Apart::default();
    for velocity in VELOCITIES {
        let played = as_the_dx7s_rule_plays_it(under_the_rule, velocity);
        let divided = divided_db(imported, &played);
        for key in KEYS {
            let ours = one_note(imported, key, velocity, HELD, SECONDS);
            let theirs = one_note(&played, key, velocity, HELD, SECONDS);
            worst = worst.worst(apart(
                &format!("{named} at velocity {velocity}, key {key}"),
                &ours,
                &theirs,
                divided,
            ));
        }
    }
    worst
}

/// The largest over many patches, each pair played on its own thread.
fn worst_of(pairs: &[(String, Patch, Patch)]) -> Apart {
    std::thread::scope(|scope| {
        let each: Vec<_> = pairs
            .iter()
            .map(|(named, imported, under_the_rule)| {
                scope.spawn(move || worst_between(named, imported, under_the_rule))
            })
            .collect();
        each.into_iter()
            .map(|one| {
                one.join()
                    .unwrap_or_else(|failure| std::panic::resume_unwind(failure))
            })
            .fold(Apart::default(), Apart::worst)
    })
}

/// How many present, velocity-sensitive operators these patches have, so a comparison cannot pass
/// by having nothing to compensate.
fn raised_operators(pairs: &[(String, Patch, Patch)]) -> usize {
    pairs
        .iter()
        .map(|(_, _, under_the_rule)| {
            under_the_rule
                .operators
                .iter()
                .zip(under_the_rule.present)
                .filter(|(operator, present)| {
                    *present && operator.velocity != VelocitySensitivity::NONE
                })
                .count()
        })
        .sum()
}

/// Every voice of the DX7's first factory bank, imported, plays at every velocity as the DX7's
/// velocity rule plays it.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn every_factory_sound_of_the_dx7_collection_plays_as_the_dx7s_velocity_rule_plays_it() {
    let bank = factory_bank();
    let pairs: Vec<(String, Patch, Patch)> = (1..=32)
        .map(|voice| {
            let unpacked = dx7::unpack(&bank, voice).expect("a factory voice unpacks");
            (
                format!("ROM1A voice {voice}"),
                dx7::into_patch(&unpacked).expect("a factory voice imports"),
                dx7::under_the_dx7s_rule(&unpacked).expect("a factory voice imports"),
            )
        })
        .collect();
    let raised = raised_operators(&pairs);
    let worst = worst_of(&pairs);
    println!(
        "32 factory sounds, {raised} of their operators following the strike, at 4 strikes and 3 \
         keys, apart from the DX7's velocity rule by at most: {}; the divisor alone moved them by \
         up to {:.4} dB",
        worst.said(),
        largest_divided_db(&pairs)
    );
    assert!(raised > 0, "the bank reaches the raise");
    assert!(
        worst.within_the_bounds(bound::TONE_DB),
        "an imported sound plays differently from the DX7's velocity rule: {}",
        worst.said()
    );
}

/// Every operator of `sound` set to the given output level and Vel sens, with both sides of the
/// keyboard at the deepest raising curves: imported, and the import under the DX7's rule.
fn raised_across_the_keyboard(sound: &dx7::Unpacked) -> Vec<(String, Patch, Patch)> {
    let mut pairs = Vec::new();
    for (output, velocity) in [(99_u8, 7_u8), (99, 3), (99, 0), (90, 7), (60, 5)] {
        let mut sound = *sound;
        for operator in &mut sound.operators {
            operator.output = output;
            operator.velocity = velocity;
            operator.break_point = 27;
            operator.left_depth = 99;
            operator.left_curve = 2;
            operator.right_depth = 99;
            operator.right_curve = 3;
        }
        let imported = dx7::into_patch(&sound).expect("imports");
        let under_the_rule = dx7::under_the_dx7s_rule(&sound).expect("imports");
        for (ours, theirs) in imported.operators.iter().zip(&under_the_rule.operators) {
            assert_eq!(
                ours.level_scaling, theirs.level_scaling,
                "output {output} at Vel sens {velocity}: the room above is the DX7's"
            );
            assert_eq!(
                dx7::headroom_for(ours.level.get(), ours.velocity),
                ours.level_scaling.headroom,
                "output {output} at Vel sens {velocity}: the screen works out the same room"
            );
        }
        pairs.push((
            format!("output {output} at Vel sens {velocity}"),
            imported,
            under_the_rule,
        ));
    }
    pairs
}

/// Plays the sounds raised across the keyboard, and holds them to their bound.
fn raised_plays_as_the_dx7s_rule_plays_it(pairs: &[(String, Patch, Patch)]) {
    let worst = worst_of(pairs);
    println!(
        "five sounds raised across the keyboard on both sides, at 4 strikes and 3 keys, apart from \
         the DX7's velocity rule by at most: {}; the divisor alone moved them by up to {:.4} dB",
        worst.said(),
        largest_divided_db(pairs)
    );
    assert!(
        worst.within_the_bounds(bound::TONE_ACROSS_THE_KEYBOARD_DB),
        "a sound raised across the keyboard plays differently from the DX7's velocity rule: {}",
        worst.said()
    );
}

/// A DX7 voice built here: algorithm 5, three carriers each with one modulator at ratios 1 to 3,
/// every envelope held at full level until the key is released.
///
/// Held at full level because at velocity 1 and Vel sens 7 the strike takes most of the level
/// away, and an envelope that also decays leaves a render near the engine's floor, where tone and
/// shape measure the floor rather than the sound. Measured on 2026-12-02: with the envelope levels
/// at 99, 90, 80 and 0, output 90 at Vel sens 7, struck at velocity 1 on key 36, rendered at
/// -121 dB and measured 3.6 dB apart in tone and 12.6 dB in shape; held at 99, every note measured
/// within 0.07 dB in tone and 0.02 dB in shape.
fn a_built_voice() -> dx7::Unpacked {
    let operators = std::array::from_fn(|stored| {
        let coarse = u8::try_from(stored % 3 + 1).expect("one to three");
        dx7_voice::held_operator([95, 60, 40, 70], 90, coarse)
    });
    dx7_voice::voice(5, 3, operators, *b"RAISED    ")
}

/// An operator at full output level, with keyboard level scaling that would raise it, is raised no
/// further than the DX7's ceiling.
///
/// The DX7 clamps output level plus keyboard level scaling at its ceiling before velocity is
/// applied, and in this instrument an operator's Level carries the velocity compensation, so a
/// ceiling taken from the Level alone would let it go louder. Every operator of a voice built here
/// is set to the given output level and Vel sens, with both sides of the keyboard at the deepest
/// raising curves, imported, and played beside the import under the DX7's rule. The headroom above
/// each operator must be the DX7's, and the screen's own calculation of it must agree.
#[test]
fn an_operator_raised_across_the_keyboard_stops_at_the_dx7s_ceiling() {
    raised_plays_as_the_dx7s_rule_plays_it(&raised_across_the_keyboard(&a_built_voice()));
}

/// The same, on the eleventh voice of the DX7's first factory bank.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn an_operator_of_the_dx7_collection_raised_across_the_keyboard_stops_at_the_dx7s_ceiling() {
    let sound = dx7::unpack(&factory_bank(), 11).expect("a factory voice unpacks");
    raised_plays_as_the_dx7s_rule_plays_it(&raised_across_the_keyboard(&sound));
}
