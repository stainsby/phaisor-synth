//! The LFO: one for the whole instrument, restarted at a phrase or left running as LFO key sync
//! says, and moving nothing it should not when notes change or its controls are turned.

use phaisor_engine::lfo::{AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate};
use phaisor_engine::lfo::{LfoWaveform, PitchSensitivity};
use phaisor_engine::render::Quality;

use super::{
    BLOCK, RATE, SAMPLES_A_SECOND, blocks_in, note_off, note_on, ordinary_tone, peak, plain_tone,
    play, player_for, run_until, whole,
};
use crate::convert::count_to_f64;
use crate::events::Events;
use crate::notes::Message;
use crate::sound::{Cutoff, Sound};

/// One operator under deep, slow LFO amplitude modulation, so that where in the LFO's cycle a note
/// or a phrase lands shows plainly in its samples, with LFO key sync as given.
fn deep_slow_tremolo(key_sync: bool) -> Sound {
    let mut sound = Sound::one_operator(ordinary_tone());
    sound.lfo = Lfo {
        rate: LfoRate::new(20).expect("a real speed"),
        delay: LfoDelay::NONE,
        pitch_depth: LfoDepth::NONE,
        amp_depth: LfoDepth::LARGEST,
        pitch_sensitivity: PitchSensitivity::NONE,
        waveform: LfoWaveform::Triangle,
        key_sync,
    };
    for operator in &mut sound.operators {
        operator.amp_mod_sensitivity = AmpModSensitivity::STRONGEST;
    }
    sound
}

/// With a note held, a second key played half a second later lands at a different point of the
/// LFO's amplitude modulation from one played with the held note: the second note's own samples,
/// the held note's taken away, peak more than 5% apart between the two renderings.
///
/// The LFO is global, one per instrument. No comparison against the DX7 reference can show that:
/// every such comparison renders one note per run, so an instrument with one LFO per voice and one
/// with a single global LFO measure identically on all 3,936 of them: three notes for each of the
/// 1,312 patches in the collection of 41 DX7 banks, as run by `CAP.TOOLING.REFERENCE.SWEEP`.
///
/// The second note is isolated by rendering the held note alone along the same timeline and taking
/// it away, so that the held note, at a different point of its own life in the two renderings,
/// cannot make the difference: compared whole, the peaks differ with an LFO per voice as well.
/// With an LFO per voice the two isolated notes are the same note played the same way, and this
/// fails.
#[test]
fn the_slow_oscillator_is_shared_between_notes_rather_than_one_each() {
    let mut sound = deep_slow_tremolo(true);
    // Note cutoff off, so that the second note cannot shorten the first.
    sound.cutoff = Cutoff::OFF;

    // The four blocks from the second note-on, with or without the second note.
    let render_after = |wait: u64, second: bool| -> Vec<f64> {
        let mut player = player_for(&sound);
        let events = Events::new();
        // A first note, held throughout, so that the second joins an LFO already running rather
        // than restarting it.
        player.apply(note_on(60, 100), 0);
        let mut at = run_until(&mut player, &events, wait);
        if second {
            player.apply(note_on(72, 100), at);
        }
        let mut out = vec![0.0; BLOCK];
        let mut after = Vec::with_capacity(4 * BLOCK);
        for _ in 0..4 {
            player.fill(&mut out, at, &events);
            after.extend_from_slice(&out);
            at += BLOCK as u64;
        }
        after
    };
    let second_note = |wait: u64| -> Vec<f64> {
        render_after(wait, true)
            .iter()
            .zip(render_after(wait, false))
            .map(|(both, held)| both - held)
            .collect()
    };

    let early = peak(&second_note(0));
    let later = peak(&second_note((blocks_in(0.5) * BLOCK) as u64));
    println!(
        "the second note alone peaks at {early:.5} played at once and {later:.5} half a second on"
    );
    assert!(
        early > 0.0 && later > 0.0,
        "both renderings should make some sound: {early} and {later}"
    );
    assert!(
        (early - later).abs() > early * 0.05,
        "a note added half a second into a movement was as loud as one added at its start \
         ({early} against {later}), which is what a per-note oscillator would give"
    );
}

/// A phrase started later finds the LFO where it has run to, unless LFO key sync is on: with key
/// sync on, two phrases a second apart begin bit for bit the same; with it off, the peaks of their
/// first blocks differ by more than 5%.
///
/// With LFO key sync on, the LFO restarts at the first note of a phrase, so every phrase begins at
/// the same point of the LFO's cycle. With it off, the LFO runs free, so where a phrase begins in
/// the cycle depends on when it is played. The DX7 reference renderer restarts its LFO at every
/// note, so the free-running case has no reference to measure against, and the instrument is
/// measured against itself. Two phrases are played, one at the start and one a second later, each
/// with nothing sounding before it, so that each begins with the first note of a phrase.
#[test]
fn a_later_phrase_joins_the_slow_oscillator_where_it_has_run_to_unless_it_is_asked_to_restart() {
    let with_sync = |sync: bool| -> (Vec<f64>, Vec<f64>) {
        let sound = deep_slow_tremolo(sync);
        let phrase_at = |wait: u64| -> Vec<f64> {
            let mut player = player_for(&sound);
            let events = Events::new();
            // Nothing sounds while waiting, so the note-on below is the first note of a phrase
            // rather than a note joining one. That is the difference between this test and the
            // one above, which holds a note throughout.
            let at = run_until(&mut player, &events, wait);
            player.apply(note_on(60, 100), at);
            let mut first = vec![0.0; BLOCK];
            player.fill(&mut first, at, &events);
            first
        };
        (phrase_at(0), phrase_at((blocks_in(1.0) * BLOCK) as u64))
    };

    let (restart_early, restart_late) = with_sync(true);
    let (running_early, running_late) = with_sync(false);
    let (a, b) = (peak(&restart_early), peak(&restart_late));
    let (c, d) = (peak(&running_early), peak(&running_late));
    assert!(
        a > 0.0 && b > 0.0 && c > 0.0 && d > 0.0,
        "every phrase should make some sound: {a}, {b}, {c}, {d}"
    );

    // With key sync on, the two phrases are identical to the bit. A tolerance here would hide the
    // fault this checks, so the specification's word is what is asserted.
    assert_eq!(
        restart_early, restart_late,
        "asked to restart with each phrase, a phrase played a second later must find the movement \
         exactly where the first one found it"
    );

    // With it off, they are not. The wait is about 3.3 cycles at this LFO rate, so the later
    // phrase begins about a quarter of a cycle from the first; landing at the same point would
    // need a whole number of cycles.
    assert!(
        (c - d).abs() > c * 0.05,
        "left running regardless of the keyboard, a phrase played a second later should find the \
         movement somewhere else, and was as loud as the first ({c} against {d})"
    );
    println!(
        "restarting: {a:.4} then {b:.4}, identical. Left running: {c:.4} then {d:.4}, {:.1}% apart",
        (c - d).abs() / c * 100.0
    );
}

/// Changing notes adds nothing the notes themselves do not, with the LFO running: a note-off and
/// the next note-on in the same block render the sum of the two notes rendered separately, to
/// within a millionth of the peak.
///
/// With LFO key sync on, the LFO restarts at the first note of a phrase. A note whose key has come
/// up still sounds while its release runs, so the phrase has not ended, and restarting the LFO
/// under it would move its phase and jump every operator of that note at once: a pop that occurs
/// only when the previous note has not finished its release, and so depends on how fast the
/// player plays.
#[test]
fn changing_notes_does_not_pop_while_the_lfo_runs() {
    // A patch with LFO pitch modulation, which makes the jump audible; with no LFO modulation a
    // restart changes nothing and there is nothing to catch.
    let sound = Sound {
        lfo: Lfo {
            rate: LfoRate::new(35).expect("a real speed"),
            pitch_depth: LfoDepth::new(90).expect("a real depth"),
            pitch_sensitivity: PitchSensitivity::new(7).expect("the widest there is"),
            key_sync: true,
            ..Lfo::STILL
        },
        ..Sound::one_operator(plain_tone())
    };
    // The bar is the same two notes rendered separately and summed. A note's onset may be a
    // discontinuity, which is what an attack is, so a bound on the step alone would measure the
    // attack. What may not happen is the instrument producing something the notes themselves do
    // not, which is exactly what subtracting the sum from the whole tests, with a tolerance only
    // for rounding.
    let played = |keys: &[(usize, Message)]| {
        let mut player = player_for(&sound);
        play(&mut player, 80, |player, at| {
            for (block, message) in keys {
                if at == (block * BLOCK) as u64 {
                    player.apply(*message, at);
                }
            }
        })
    };
    // The note-off and the next note-on in the same block, as a player changing notes produces,
    // which is the case at risk.
    let up = note_off(67);
    let both = played(&[(2, note_on(67, 100)), (40, up), (40, note_on(60, 100))]);
    let old_alone = played(&[(2, note_on(67, 100)), (40, up)]);
    let new_alone = played(&[(40, note_on(60, 100))]);

    let mut worst = 0.0f64;
    let mut at = 0;
    for (index, ((both, old), new)) in both.iter().zip(&old_alone).zip(&new_alone).enumerate() {
        let apart = (both - (old + new)).abs();
        if apart > worst {
            worst = apart;
            at = index;
        }
    }
    let loudest = peak(&both);
    println!(
        "playing both notes differs from the two played separately and added by at most \
         {worst:.8}, at sample {at}, against a loudest sample of {loudest:.8}"
    );
    // A millionth of the peak: above rounding, and far below what the fault produces, 0.0286 on a
    // patch whose peak was 0.09, a third of the whole signal.
    assert!(
        worst < loudest / 1e6,
        "the instrument produced something the notes themselves do not: {worst} against a \
         loudest sample of {loudest}. Something belonging to the whole instrument is being moved \
         when one note ends and another begins"
    );
}

/// The block in which [`turning_the_lfo_while_a_note_holds_does_not_dip`] plays its note: a
/// second after the instrument starts.
const NOTE_ON_BLOCK: usize = SAMPLES_A_SECOND / BLOCK;

/// The block at which an LFO control begins to turn, two seconds into the note.
const TURNING_STARTS: usize = NOTE_ON_BLOCK + 2 * SAMPLES_A_SECOND / BLOCK;

/// How many blocks an LFO control turns for, a step each.
const TURNS: usize = 30;

/// An LFO control turned a step a block: the LFO at the `n`th step.
type Turned<'a> = &'a dyn Fn(usize) -> Lfo;

/// The vibrato [`turning_the_lfo_while_a_note_holds_does_not_dip`] holds a note under.
fn vibrato() -> Lfo {
    Lfo {
        rate: LfoRate::new(30).expect("a real speed"),
        pitch_depth: LfoDepth::new(30).expect("a real depth"),
        pitch_sensitivity: PitchSensitivity::new(3).expect("a real sensitivity"),
        waveform: LfoWaveform::Sine,
        ..Lfo::STILL
    }
}

/// The deepest dip of a held sine's level below its typical level, as a share of it, while an LFO
/// control is turned from `from` a step every block by `turned`.
///
/// The note is played a second after the instrument starts, part-way into a block, so the LFO's
/// two clocks, from the instrument's start and from the note, differ, and a change of Key sync
/// moves between them. The level is read at every sample from the sample and the two a quarter
/// of its cycle either side, exact for a sine at that frequency; the vibrato moves it a little,
/// and the case with nothing turned shows how much.
fn deepest_dip(from: Lfo, turned: Turned<'_>) -> f64 {
    // At the raw setting `player_for` builds at, so that each change of patch changes the LFO
    // and nothing else.
    let sound = |lfo: Lfo| Sound {
        lfo,
        quality: Quality::Raw,
        ..Sound::one_operator(plain_tone())
    };
    let mut player = player_for(&sound(from));
    let mut all = Vec::new();
    let mut block = vec![0.0; BLOCK];
    for index in 0..TURNING_STARTS + TURNS + 2 {
        let at = (index * BLOCK) as u64;
        if index == NOTE_ON_BLOCK {
            player.apply(note_on(60, 100), at + 137);
        }
        if (TURNING_STARTS..TURNING_STARTS + TURNS).contains(&index) {
            let changed = sound(turned(index - TURNING_STARTS + 1));
            player.change_sound(&changed, at);
        }
        player.fill_without_reading_messages(&mut block, at);
        all.extend_from_slice(&block);
    }
    let quarter = whole((RATE / (4.0 * 261.626)).round());
    let across = 2.0 * (std::f64::consts::TAU * 261.626 * count_to_f64(quarter) / RATE).sin();
    let mut level: Vec<f64> = (TURNING_STARTS * BLOCK..(TURNING_STARTS + TURNS) * BLOCK)
        .map(|i| {
            let slope = (all[i + quarter] - all[i - quarter]) / across;
            (all[i] * all[i] + slope * slope).sqrt()
        })
        .collect();
    level.sort_by(f64::total_cmp);
    let typical = level[level.len() / 2];
    1.0 - level[0] / typical
}

/// Turning the patch's LFO controls while a note holds does not dip its level: with Rate, Pitch
/// depth, Pitch sens or Key sync changed a step every block, the deepest dip below the held level
/// is no deeper than the vibrato alone moves the level reading, plus 0.02.
///
/// A new rate, depth or sensitivity would otherwise rescale the whole of the note's LFO pitch
/// modulation so far, a phase jump, and each change's crossfade would then blend two waveforms out
/// of phase, so the level would dip at every change, heard as crackling.
///
/// One sine with vibrato, held two seconds, then one setting turned a step every block, as a dial
/// sends a stream of changes, measured by [`deepest_dip`]. The 0.02 is for the reading, not the
/// signal: a change of rate or sensitivity moves the pitch at once, and a reading taken across
/// that moment is off by about 0.01 at these depths. Without the correction the dips were 0.5 to
/// 0.9 of the level.
#[test]
fn turning_the_lfo_while_a_note_holds_does_not_dip() {
    let step = |n: usize| u8::try_from(n).expect("a step under 99");
    // Each setting turned a step a block, with the step at which it reaches furthest: a deeper
    // vibrato moves the level reading further on its own, so the note held at that setting from the
    // start is the comparison as well as the note held where the turn began.
    let cases: [(&str, Turned<'_>, usize); 4] = [
        (
            "Rate",
            &|n| Lfo {
                rate: LfoRate::new(30 + step(n)).expect("a real speed"),
                ..vibrato()
            },
            TURNS,
        ),
        (
            "Pitch depth",
            &|n| Lfo {
                pitch_depth: LfoDepth::new(30 + 3 * step(n % 16)).expect("a real depth"),
                ..vibrato()
            },
            15,
        ),
        (
            "Pitch sens",
            &|n| Lfo {
                pitch_sensitivity: PitchSensitivity::new(3 + step(n.min(4)))
                    .expect("a real sensitivity"),
                ..vibrato()
            },
            4,
        ),
        // Key sync switched on and off, so the LFO changes clock at every block.
        (
            "Key sync",
            &|n| Lfo {
                key_sync: n % 2 == 1,
                ..vibrato()
            },
            1,
        ),
    ];
    let at_rest = deepest_dip(vibrato(), &|_| vibrato());
    for (what, turned, furthest) in cases {
        let still = at_rest.max(deepest_dip(turned(furthest), &|_| turned(furthest)));
        let turning = deepest_dip(vibrato(), turned);
        println!(
            "turning {what}: the level dips {:.1}% below the held level, against {:.1}% with \
             nothing turned",
            100.0 * turning,
            100.0 * still
        );
        assert!(
            turning <= still + 0.02,
            "turning {what} during a note dips the level {:.1}% below the held level, against \
             {:.1}% with nothing turned",
            100.0 * turning,
            100.0 * still
        );
    }
}

/// A held note whose LFO settings and mod wheel depth do not change is owed exactly nothing by the
/// LFO: across four notes, every slot's LFO phase correction is exactly 0 at every block.
///
/// The correction for a change is computed only where the patch's LFO or the mod wheel's depth
/// differs from the note's last block; where neither does, nothing is added and the note renders as
/// it would with no correction at all. Played the way that is easiest to get wrong: Key sync off,
/// so the LFO runs on the instrument's clock, and each note played part-way into a block, where the
/// note's own clock and the block's start differ.
#[test]
fn a_held_note_owes_the_lfo_nothing_while_nothing_changes() {
    let sound = Sound {
        lfo: Lfo {
            key_sync: false,
            ..vibrato()
        },
        ..Sound::one_operator(plain_tone())
    };
    let mut player = player_for(&sound);
    let mut block = vec![0.0; BLOCK];
    for index in 0..200u64 {
        let at = index * BLOCK as u64;
        if index % 50 == 3 {
            let note = 60 + u8::try_from(index / 50).expect("a few notes");
            player.apply(note_on(note, 100), at + 137);
        }
        player.fill_without_reading_messages(&mut block, at);
        for slot in player.remembered.slots() {
            assert!(
                slot.lfo_phase_offset().to_bits() == 0.0f64.to_bits(),
                "a held note was owed {} s by the LFO at block {index} with nothing changed",
                slot.lfo_phase_offset()
            );
        }
    }
    assert!(
        player
            .remembered
            .slots()
            .filter(|slot| slot.is_taken())
            .count()
            >= 4,
        "the notes were not all sounding, so this test saw nothing"
    );
}
