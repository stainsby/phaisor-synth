//! Every saved patch this project can find plays the same once it is shown on the narrowed
//! waveform dials with the Invert and Reverse switches.
//!
//! What is compared: a patch as its file holds it, against the same patch with every operator's
//! waveform folded onto the narrowed dials and the switches that folding needs
//! (`CAP.ENGINE.WAVE.FOLD`), which is what the screen shows and what the patch becomes as soon as
//! a dial or switch on that operator is touched. Both are played through the instrument's own
//! player at three keys, and the largest sample difference is the figure.
//!
//! The patches: HOME's fourteen presets and the starting patch.
//!
//! The patches in the patch directory of whoever runs it are the second test, outside the
//! verification command and run deliberately:
//!
//! ```text
//! cargo test -p phaisor-tooling --test every_saved_sound_plays_the_same_on_the_narrowed_dials \
//!     -- --ignored --show-output
//! ```
//!
//! That directory is not part of the project, so a test reading it would pass or fail by what
//! happens to be saved on the machine that runs it.

use std::path::{Path, PathBuf};

use phaisor_engine::wave::{Orientation, fold_oriented};
use phaisor_patch::Patch;

mod playing;
use playing::one_note;

mod saved_sounds;
use saved_sounds::sounds_under;

/// The largest sample difference allowed between a patch as written and the same patch on the
/// narrowed dials. Measured on 2026-11-04: 1.292e-14, over 34 patches at three keys, 45 of their
/// operators needing a switch.
const SAME_SOUND: f64 = 1e-12;

/// The same patch with every operator folded onto the narrowed dials, switches included, and the
/// number of present operators that need a switch.
fn on_the_narrowed_dials(patch: &Patch) -> (Patch, usize) {
    let mut folded = *patch;
    let mut switched = 0;
    for (place, setting) in folded.operators.iter_mut().enumerate() {
        let (controls, orientation) = fold_oriented(setting.controls, setting.orientation);
        if patch.present[place] && orientation != Orientation::AS_IS {
            switched += 1;
        }
        setting.controls = controls;
        setting.orientation = orientation;
    }
    (folded, switched)
}

/// One file played at three keys as written and on the narrowed dials: how many of its operators
/// need a switch, the largest sample difference, and where. `None` where the file does not load as
/// a patch.
fn played_both_ways(file: &Path) -> Option<(usize, f64, String)> {
    let patch = phaisor_patch::load(file).ok()?;
    let (folded, switched) = on_the_narrowed_dials(&patch);
    let mut worst = 0.0_f64;
    let mut worst_where = String::new();
    for note in [36, 60, 84] {
        let written = one_note(&patch, note, 100, 0.6, 0.8);
        let shown = one_note(&folded, note, 100, 0.6, 0.8);
        for (a, b) in written.iter().zip(shown.iter()) {
            let apart = (a - b).abs();
            if apart > worst {
                worst = apart;
                worst_where = format!("{} at key {note}", file.display());
            }
        }
    }
    Some((switched, worst, worst_where))
}

/// What playing a set of files both ways found.
struct Played {
    /// How many loaded as patches and were compared.
    compared: usize,
    /// How many did not load as patches.
    refused: usize,
    /// How many of their operators need a switch on.
    switched_operators: usize,
    /// The largest sample difference.
    worst: f64,
    /// Which file, at which key, or empty where nothing differed.
    worst_where: String,
}

impl Played {
    fn said(&self) -> String {
        format!(
            "{} saved sounds played at three keys as written and on the narrowed dials ({} files \
             did not load as sounds); {} of their operators need a switch on; largest difference \
             in any sample {:.3e}{}",
            self.compared,
            self.refused,
            self.switched_operators,
            self.worst,
            if self.worst_where.is_empty() {
                String::new()
            } else {
                format!(", in {}", self.worst_where)
            }
        )
    }
}

/// Every file played at three keys as written and on the narrowed dials.
fn play_each(files: &[PathBuf]) -> Played {
    // Each patch is played on its own thread and the results are taken in file order, so the
    // largest difference and where it is are the same however the threads finish.
    let each: Vec<Option<(usize, f64, String)>> = std::thread::scope(|scope| {
        let running: Vec<_> = files
            .iter()
            .map(|file| scope.spawn(move || played_both_ways(file)))
            .collect();
        running
            .into_iter()
            .map(|one| {
                one.join()
                    .unwrap_or_else(|failure| std::panic::resume_unwind(failure))
            })
            .collect()
    });
    let (mut compared, mut refused, mut switched_operators) = (0, 0, 0);
    let mut worst = 0.0_f64;
    let mut worst_where = String::new();
    for result in each {
        let Some((switched, apart, at)) = result else {
            refused += 1;
            continue;
        };
        switched_operators += switched;
        if apart > worst {
            worst = apart;
            worst_where = at;
        }
        compared += 1;
    }
    Played {
        compared,
        refused,
        switched_operators,
        worst,
        worst_where,
    }
}

#[test]
fn every_saved_sound_plays_the_same_on_the_narrowed_dials() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for place in ["crates/patch/home", "crates/ui/src/run/library"] {
        sounds_under(&root.join(place), &mut files);
    }
    let found = play_each(&files);
    println!("{}", found.said());
    // At least HOME's fourteen presets and the starting patch, and every file the project keeps.
    assert!(
        found.compared >= 15,
        "only {} sounds were found to play",
        found.compared
    );
    assert_eq!(
        found.refused, 0,
        "a sound file the project keeps does not load"
    );
    assert!(
        found.worst <= SAME_SOUND,
        "a saved sound plays differently on the narrowed dials, by {} in {}",
        found.worst,
        found.worst_where
    );
}

/// Every patch in the patch directory of whoever runs this plays the same on the narrowed dials.
///
/// Outside the verification command, because that directory is not part of the project: there the
/// result would depend on what happens to be saved on the machine. The same comparison and bound
/// as the test above. It fails when no patch in the directory loads, since it would then have
/// compared nothing; files there that do not load are counted, not failed, because a file saved by
/// an earlier version of the instrument need not load.
#[test]
#[ignore = "reads the sound directory of whoever runs it, which is not part of the project; run it deliberately"]
fn every_sound_in_your_own_sound_directory_plays_the_same_on_the_narrowed_dials() {
    let directory = phaisor_patch::default_patch_directory();
    let mut files = Vec::new();
    sounds_under(&directory, &mut files);
    let found = play_each(&files);
    println!("{}: {}", directory.display(), found.said());
    assert!(
        found.compared > 0,
        "no sound in {} loads, so nothing was compared",
        directory.display()
    );
    assert!(
        found.worst <= SAME_SOUND,
        "a saved sound plays differently on the narrowed dials, by {} in {}",
        found.worst,
        found.worst_where
    );
}
