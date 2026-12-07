//! What the readings open on: the patch directory seeded with banks and patches, a folder to
//! import, and settings files remembering devices.
//!
//! Everything is written under one directory of this run's own, so the user's own library and
//! settings are never read or written.

use std::path::{Path, PathBuf};

/// The instrument's starting patch, which every seeded patch is a copy of.
pub const STARTING: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../ui/src/run/library/starting.phaisor"
);

/// A directory to write measurements into, and an empty settings directory for the run to read.
///
/// The settings directory is empty deliberately. The instrument restores its last settings when it
/// opens, and a test that read the user's own would measure whatever was last left on screen.
///
/// # Errors
///
/// Where the directories cannot be made.
pub fn somewhere_to_work() -> Result<(PathBuf, PathBuf), String> {
    let into = std::env::temp_dir().join(format!("phaisor-screen-{}", std::process::id()));
    let settings = into.join("settings");
    std::fs::create_dir_all(&settings).map_err(|why| {
        format!("a directory to write the measurements into could not be made: {why}")
    })?;
    Ok((into, settings))
}

/// The patches written into MY SOUNDS before any instrument opens, by the name each holds.
///
/// Two contain "PAD" and one does not, so a search for it can be seen to apply to this bank; the
/// bank manager's right-hand column opens on MY SOUNDS, so it is the bank its Delete asks about.
pub const SEEDED: [&str; 3] = ["BELL PAD", "DEEP", "WARM PAD"];

/// Writes the seeded patches into the patch directory the runs will open, each a copy of the
/// instrument's starting patch under its own name.
///
/// A failure here fails every test: the file is in this repository and the directory is this
/// run's own, so neither can be missing on a machine that can run the rest.
///
/// The Algorithm group's Rename and Delete have a bank of their own, `SPARE_BANK`, so that no other
/// reading's list or count changes when they act on it.
pub fn seed_a_bank(into: &Path) {
    let bank = phaisor_patch::places::Places::under(&into.join("home"), |_| None)
        .patches()
        .join("MY SOUNDS");
    let starting =
        std::fs::read_to_string(STARTING).expect("the starting sound is in the repository");
    std::fs::create_dir_all(&bank).expect("the run's own sound directory can be made");
    for name in SEEDED {
        std::fs::write(
            bank.join(format!("{name}.phaisor")),
            seeded_sound(&starting, name),
        )
        .expect("a sound can be written");
    }
    let spare = bank.with_file_name(SPARE_BANK);
    std::fs::create_dir_all(&spare).expect("the spare bank can be made");
    for name in SPARE {
        std::fs::write(
            spare.join(format!("{name}.phaisor")),
            seeded_sound(&starting, name),
        )
        .expect("a sound can be written");
    }
    // A bank holding nothing, so the question before an empty bank is deleted can be seen.
    std::fs::create_dir_all(bank.with_file_name(EMPTY_BANK)).expect("an empty bank can be made");
    // A bank holding one file that is not a patch: a single line of text. In a bank of its own,
    // so no other reading's list or count changes.
    let damaged = bank.with_file_name(DAMAGED_BANK);
    std::fs::create_dir_all(&damaged).expect("a bank for the damaged patch can be made");
    std::fs::write(
        damaged.join(format!("{DAMAGED_PATCH}.phaisor")),
        "this is not a patch\n",
    )
    .expect("a damaged patch can be written");
}

/// A seeded patch's bytes: the starting patch, `starting`, under the name given.
pub fn seeded_sound(starting: &str, name: &str) -> String {
    starting.replace("name: \"Init\"", &format!("name: \"{name}\""))
}

/// A directory for the bank manager to import: one DX7 bank holding one voice, and twelve files
/// with long names that are not banks, so the report names five, counts the other seven and runs
/// past one line.
///
/// The bank is made here rather than taken from a cartridge, as the interface's own import tests
/// make theirs: a voice with every parameter at zero but transpose, named ORGAN, and the other
/// slots placeholders.
pub fn a_folder_to_import(into: &Path) -> PathBuf {
    let folder = into.join(IMPORTED_BANK);
    std::fs::create_dir_all(&folder).expect("the folder to import can be made");
    let mut bank = vec![0xf0, 0x43, 0x00, 0x09, 0x20, 0x00];
    for slot in 0..32 {
        let mut voice = [0_u8; 128];
        voice[117] = 24;
        voice[118..128].copy_from_slice(if slot == 0 {
            b"ORGAN     "
        } else {
            b"----------"
        });
        bank.extend_from_slice(&voice);
    }
    bank.extend([0, 0xf7]);
    std::fs::write(folder.join("good.syx"), bank).expect("a bank can be written");
    for number in 1..=UNREADABLE_IN_IT {
        std::fs::write(
            folder.join(format!("a cartridge that cannot be read {number:02}.syx")),
            "not a bank",
        )
        .expect("a file can be written");
    }
    folder
}

/// The directory the bank manager imports, which names the bank it makes, and how many files in it
/// cannot be read.
pub const IMPORTED_BANK: &str = "Messy";
pub const UNREADABLE_IN_IT: usize = 12;

/// The bank seeded empty.
pub const EMPTY_BANK: &str = "EMPTY";

/// The bank seeded with one damaged patch, and that patch's file name.
pub const DAMAGED_BANK: &str = "DAMAGED";
pub const DAMAGED_PATCH: &str = "Bell Pad (2)";

/// The bank seeded for the Algorithm group's Rename and Delete, and its patches, each a copy of the
/// starting patch under its own name.
///
/// One patch for each reading that changes one, since the readings run concurrently on one patch
/// directory: GONE is deleted, OLD renamed to OLDER, CLASH refused the name CLASHED, and KEPT is
/// only asked about and opened for renaming, by readings that change nothing.
pub const SPARE_BANK: &str = "SPARE";
pub const SPARE: [&str; 5] = ["CLASH", "CLASHED", "GONE", "KEPT", "OLD"];

/// The settings file for the reading that opens with a remembered keyboard gone.
///
/// Its audio output is ALSA's null output, by its bare name, which is found attached; its MIDI
/// input is one no machine has. The instrument opens, finds the input gone, starts on the null
/// output and the input the list shows, and says in the setup menu that the input is no longer
/// connected. The computer keyboard is on, so a machine with no MIDI input still starts. Only the
/// lines this needs are written; every line left out reads as a new instrument's.
const REMEMBERING_A_GONE_KEYBOARD: &str = "contents: 1\n\
    sound output: \"Discard all samples (playback) or generate zero samples (capture)\"\n\
    keyboard: \"a keyboard no machine has\"\n\
    computer keyboard: true\n";

/// The null output's own name, as ALSA gives it.
pub const DISCARD: &str = "Discard all samples (playback) or generate zero samples (capture)";

/// A settings directory remembering the null output and a MIDI input that is gone, or `None` where
/// this machine lists no null output.
///
/// `None` where it is not listed, because the instrument would then start on whatever output the
/// list starts on, which is a real audio interface. The reading is then not taken, and the test
/// that needs it fails, saying this machine lists no null output.
pub fn remembering_a_gone_keyboard(into: &Path) -> Option<PathBuf> {
    let listed = phaisor_io::audio::outputs();
    if !listed.iter().any(|label| label.starts_with(DISCARD)) {
        return None;
    }
    let settings = into.join("settings-remembering");
    std::fs::create_dir_all(&settings).expect("the run's own settings directory can be made");
    std::fs::write(settings.join("settings.yaml"), REMEMBERING_A_GONE_KEYBOARD)
        .expect("the settings file can be written");
    Some(settings)
}

/// The settings file for the three Defaults readings: the null output remembered, and nothing else.
const REMEMBERING_THE_NULL_OUTPUT: &str = "contents: 1\n\
    sound output: \"Discard all samples (playback) or generate zero samples (capture)\"\n";

/// A settings directory remembering the null output, for the three Defaults readings, or `None`
/// where this machine lists no null output.
///
/// Those readings compare the audio output the list shows across three instruments, and Defaults
/// must leave it. With nothing remembered, each instrument starts its list on the first output that
/// plays, and with every reading opening at once a hardware output that one instrument is asking
/// about can be missing from another's list, so the three could start on different outputs with
/// nothing changed. A remembered output that is listed is the one shown; the null output is always
/// listed and never busy. It is played into, which nobody hears. `None` leaves the readings on the
/// empty settings directory.
pub fn remembering_the_null_output(into: &Path) -> Option<PathBuf> {
    let listed = phaisor_io::audio::outputs();
    if !listed.iter().any(|label| label.starts_with(DISCARD)) {
        return None;
    }
    let settings = into.join("settings-defaults");
    std::fs::create_dir_all(&settings).expect("the run's own settings directory can be made");
    std::fs::write(settings.join("settings.yaml"), REMEMBERING_THE_NULL_OUTPUT)
        .expect("the settings file can be written");
    Some(settings)
}

/// A settings file in format 5, a format this version does not read, with Polyphony set away from
/// a new instrument's 16 voices, so that a file read rather than refused would show in the settings
/// popup.
const SETTINGS_IT_CANNOT_USE: &str = "contents: 5\npolyphony: 4\n";

/// A settings directory holding a settings file the instrument cannot use.
pub fn settings_it_cannot_use(into: &Path) -> PathBuf {
    let settings = into.join("settings-unusable");
    std::fs::create_dir_all(&settings).expect("the run's own settings directory can be made");
    std::fs::write(settings.join("settings.yaml"), SETTINGS_IT_CANNOT_USE)
        .expect("the settings file can be written");
    settings
}
