//! A save never loses what was there: not when it fails, not when it would replace a patch nobody
//! asked to replace, and not when another save or a move lands at the same moment.

use std::collections::BTreeMap;
use std::path::Path;

use super::support::{held_back, hold, names_in, semitones};
use super::{a_patch, scratch};
use crate::arranging::{self, Refusal};
use crate::flushing::watching::watch_refusing;
use crate::{Error, banks, load, save, save_replacing};

/// A save that fails leaves no part-written file and leaves the patch already in the directory
/// loadable and unchanged.
///
/// The failure is caused by saving onto a directory, which cannot be written over. This is a
/// failed save beside an existing patch; a save over one that fails part-way is
/// `a_replacing_save_that_fails_part_way_leaves_the_patch_as_it_was`.
#[test]
fn a_failed_save_beside_a_patch_leaves_it_as_it_was() {
    let directory = scratch("interrupted");
    let file = directory.join("keeper.phaisor");
    let patch = a_patch();
    save(&patch, &file, None, None).expect("the first save works");

    // A directory where the patch would go: writing over it cannot succeed.
    let blocked = directory.join("blocked.phaisor");
    std::fs::create_dir_all(&blocked).expect("a directory can be made");
    let fault = save(&patch, &blocked, None, None).expect_err("writing over a directory must fail");
    println!("the refusal a person would see: {fault}");
    assert!(
        matches!(fault, Error::FolderInTheWay { .. }),
        "refused as a folder in the way: {fault:?}"
    );
    assert_eq!(
        fault.to_string(),
        format!(
            "{} could not be saved: a folder of that name is in its place",
            blocked.display()
        ),
        "the refusal says what is in the way, and claims no file that is not there"
    );

    // The patch already in the directory is unchanged.
    assert_eq!(load(&file).expect("the keeper still loads"), patch);
    let left: Vec<String> = names_in(&directory)
        .into_iter()
        .filter(|name| name.ends_with(".writing"))
        .collect();
    assert_eq!(
        left,
        Vec::<String>::new(),
        "no part-written file may be left behind"
    );
}

/// A save over an existing patch that fails part-way, once the new file is written beside it and
/// before it is put in its place, leaves the patch byte for byte as it was and nothing beside it.
///
/// The failure is the disk refusing to flush the new file's data, the last step before the new file
/// takes the patch's name, which a full disk or a failing one gives.
#[test]
fn a_replacing_save_that_fails_part_way_leaves_the_patch_as_it_was() {
    let directory = scratch("replacing cut short");
    let file = directory.join("keeper.phaisor");
    save(&a_patch(), &file, Some("Keeper"), None).expect("the first save works");
    let before = std::fs::read(&file).expect("the patch is there");

    let mut changed = a_patch();
    changed.transpose = semitones(7);
    let (saved, flushes) =
        watch_refusing(0, || save_replacing(&changed, &file, Some("Keeper"), None));
    let fault = saved.expect_err("a save whose data the disk will not flush is refused");
    println!("the refusal a person would see: {fault}");
    assert!(matches!(fault, Error::NotWritten { .. }), "{fault:?}");
    assert_eq!(
        flushes.len(),
        1,
        "the save stops at the refused flush, before the new file takes the name: {flushes:?}"
    );
    assert!(
        std::fs::read(&file).expect("the patch is still there") == before,
        "the patch must be byte for byte as it was"
    );
    assert_eq!(
        names_in(&directory),
        ["keeper.phaisor"],
        "nothing is left beside it"
    );
}

/// Saving never writes over an existing patch unless replacing is asked for.
///
/// `CAP.PATCH.SAVE`: replacing a patch always asks first. The screen asks; this ensures that no
/// route which did not ask can replace one, because the ordinary save refuses, leaving the file
/// byte for byte as it was, and only [`save_replacing`] writes over it.
#[test]
fn saving_never_writes_over_a_patch_unless_replacing_is_asked_for() {
    let directory = scratch("not-replaced");
    let file = directory.join("Distorted Piano.phaisor");
    let first = a_patch();
    save(&first, &file, Some("Distorted Piano"), None).expect("a new file is written");
    let before = std::fs::read(&file).expect("the first patch is there");

    let mut second = first;
    second.transpose = semitones(5);
    let fault = save(&second, &file, Some("Distorted Piano"), None)
        .expect_err("saving over a patch without asking to replace it must be refused");
    println!("the refusal: {fault}");
    assert!(
        matches!(fault, Error::AlreadyThere { .. }),
        "refused as already there, not as a write that failed: {fault:?}"
    );
    assert_eq!(
        std::fs::read(&file).expect("still there"),
        before,
        "the patch that was there is untouched, byte for byte"
    );
    assert!(
        !directory.join("Distorted Piano.writing").exists(),
        "nothing part-written is left beside it"
    );

    save_replacing(&second, &file, Some("Distorted Piano"), None)
        .expect("asking to replace writes over it");
    assert_eq!(
        load(&file).expect("it loads"),
        second,
        "the new patch is there"
    );
}

/// Of two saves of one new name at the same moment, one succeeds and the other is refused, and the
/// file holds the one that succeeded; nothing part-written is left beside it. Two instruments open
/// on one patch directory can save under one name together, so the ordinary save's refusal of an
/// existing file must hold when the file is moved into place, not only when the save begins.
#[test]
fn two_saves_of_one_new_name_at_once_never_both_succeed() {
    let directory = scratch("saved-at-once");
    let first = a_patch();
    let mut second = first;
    second.transpose = semitones(5);
    for round in 0..200 {
        let file = directory.join(format!("round {round}.phaisor"));
        let starting = std::sync::Barrier::new(2);
        let saved = std::thread::scope(|running| {
            let one = running.spawn(|| {
                starting.wait();
                save(&first, &file, None, None)
            });
            let other = running.spawn(|| {
                starting.wait();
                save(&second, &file, None, None)
            });
            [one, other].map(|saving| saving.join().expect("a save does not panic"))
        });
        let kept = load(&file).expect("one of the two is saved");
        match &saved {
            [Ok(()), Err(Error::AlreadyThere { .. })] => {
                assert_eq!(kept, first, "round {round}: the first succeeded");
            }
            [Err(Error::AlreadyThere { .. }), Ok(())] => {
                assert_eq!(kept, second, "round {round}: the second succeeded");
            }
            outcome => {
                panic!("round {round}: one save succeeds and the other is refused, not {outcome:?}")
            }
        }
    }
    let beside: Vec<String> = names_in(&directory)
        .into_iter()
        .filter(|name| !name.ends_with(".phaisor"))
        .collect();
    assert_eq!(beside, Vec::<String>::new(), "nothing part-written is left");
}

/// Each round, a patch saved into bank Left is moved to bank Right while a changed patch is saved,
/// replacing, under the same name in `saved_into`, on two threads started together and held back
/// as [`held_back`] says, as two instruments open on one patch directory can do. Returns how many
/// rounds ended each way, described by what Left holds under the name, what Right holds under it
/// and under it numbered, and whether the move was done; and the first refusal.
fn a_move_raced_by_a_save(
    named: &str,
    saved_into: &str,
    rounds: u64,
) -> (BTreeMap<String, usize>, Option<Refusal>) {
    let directory = scratch(named);
    banks::prepare(&directory).expect("the sound directory is prepared");
    banks::create(&directory, "Left").expect("a bank can be made");
    banks::create(&directory, "Right").expect("a bank can be made");
    let first = a_patch();
    let mut changed = first;
    changed.transpose = semitones(5);
    let what = |file: &Path| match load(file).ok() {
        None => "nothing",
        Some(patch) if patch == changed => "the changed patch",
        Some(patch) if patch == first => "the patch first saved",
        Some(_) => "another patch",
    };
    let mut outcomes = BTreeMap::<String, usize>::new();
    let mut first_refusal = None;
    for round in 0..rounds {
        let sound = format!("S{round}");
        let file = |bank: &str, stem: &str| directory.join(bank).join(format!("{stem}.phaisor"));
        let (left, right) = (file("Left", &sound), file("Right", &sound));
        let numbered = file("Right", &format!("{sound} (2)"));
        let saving = file(saved_into, &sound);
        save(&first, &left, None, None).expect("the sound is saved");
        let (move_held, save_held) = held_back(round);
        let starting = std::sync::Barrier::new(2);
        let sounds = vec![sound];
        let refused = std::thread::scope(|running| {
            let moving = running.spawn(|| {
                starting.wait();
                hold(move_held);
                arranging::move_to(&directory, &sounds, "Left", "Right").refused
            });
            running.spawn(|| {
                starting.wait();
                hold(save_held);
                save_replacing(&changed, &saving, None, None).expect("the save succeeds");
            });
            moving.join().expect("the move does not panic")
        });
        let outcome = format!(
            "Left holds {}, Right holds {} and numbered {}, the move {}",
            what(&left),
            what(&right),
            what(&numbered),
            if refused.is_some() { "refused" } else { "done" }
        );
        *outcomes.entry(outcome).or_default() += 1;
        if first_refusal.is_none() {
            first_refusal = refused;
        }
        // Each round's files are removed, so the banks a move reads stay small.
        for each in [&left, &right, &numbered] {
            let _ = std::fs::remove_file(each);
        }
    }
    println!("of {rounds} rounds: {outcomes:#?}; the first refusal: {first_refusal:?}");
    (outcomes, first_refusal)
}

/// A move never removes a patch saved over it at the same moment, and is never refused for it.
/// Each round a patch in bank Left is moved to bank Right and saved over in Left at once.
/// Whichever lands first, the changed patch is kept: saved first, it is the one moved, so Right
/// holds it and Left nothing; moved first, the save makes a new file in Left, which holds the
/// changed patch while Right holds the one moved. A move made as a link under the new name
/// followed by removal of the old one lost 10 to 12 changed patches in 3,000 rounds, and was
/// refused 60 to 365 times (measured on 2026-11-14).
#[test]
fn a_move_never_removes_a_patch_saved_over_it_at_the_same_moment() {
    let rounds = 1000;
    let (outcomes, first_refusal) = a_move_raced_by_a_save("moved-and-saved-over", "Left", rounds);
    let kept = [
        "Left holds nothing, Right holds the changed patch and numbered nothing, the move done",
        "Left holds the changed patch, Right holds the patch first saved and numbered nothing, the \
         move done",
    ];
    let faults: usize = outcomes
        .iter()
        .filter(|(outcome, _)| !kept.contains(&outcome.as_str()))
        .map(|(_, count)| count)
        .sum();
    assert_eq!(
        faults, 0,
        "of {rounds} rounds, {faults} lost the changed patch or refused the move: {outcomes:#?}; \
         the first refusal: {first_refusal:?}"
    );
}

/// A move never replaces a patch saved under its new name at the same moment. Each round a patch
/// in bank Left is moved to bank Right while a patch is saved, replacing, into Right under the
/// same name, which was free. The saved patch is kept: saved first, it takes the name and the
/// moved patch arrives numbered; moved first, the save replaces the moved patch, which is what
/// replacing asks.
/// A move made by renaming onto a claim of its new name replaced the saved patch in 149 to 225
/// rounds of 1,000 (measured on 2026-11-21).
#[test]
fn a_move_never_replaces_a_patch_saved_under_its_new_name_at_the_same_moment() {
    let rounds = 1000;
    let (outcomes, first_refusal) =
        a_move_raced_by_a_save("moved-and-saved-under", "Right", rounds);
    let kept = [
        "Left holds nothing, Right holds the changed patch and numbered the patch first saved, the \
         move done",
        "Left holds nothing, Right holds the changed patch and numbered nothing, the move done",
    ];
    let faults: usize = outcomes
        .iter()
        .filter(|(outcome, _)| !kept.contains(&outcome.as_str()))
        .map(|(_, count)| count)
        .sum();
    assert_eq!(
        faults, 0,
        "of {rounds} rounds, {faults} lost the saved patch or refused the move: {outcomes:#?}; \
         the first refusal: {first_refusal:?}"
    );
}
