//! Identifies which of several saved patches played each note in a recording of the running
//! instrument.
//!
//! A test of the running instrument drives it through its screen and records its output.
//! This finds each note in that recording, renders every candidate patch at that note with this
//! instrument's own engine, and compares the recorded note's character with each render. The
//! candidate with the smallest timbre difference is the one that played.
//!
//! ```text
//! which-sound-sounded <recording.wav> --notes=<note>[,<note>...] <sound.phaisor>
//!     [more.phaisor ...]
//! ```
//!
//! The notes are given in the order they were played, as MIDI note numbers (60 is middle C, shown
//! as C4 on this instrument's screen). The recording is a WAV file at 44,100 Hz, of 16-bit or
//! 32-bit floating-point samples; its first channel is read. It answers which, not how close: the
//! timbre figure is the one `compare-character` reports, and here it only ranks candidates against
//! one another.
//!
//! So every candidate is compared with the recording as the reference, and every candidate's figure
//! is weighted by the same spectrum, the recording's. The timbre figure weighs each band by the
//! reference's loudness in it, so with each candidate as its own reference, a candidate with few
//! partials is barely marked down for those the recording has and it lacks, and can be named over
//! the sound that played. Measured on 2026-12-05 on notes played through this instrument's player,
//! against the 32 sounds of the DX7's `ROM1A.syx`, at keys 48, 60 and 72 and velocities 32, 64,
//! 100 and 127: 332 of 384 notes named right this way, and 303 with each candidate as its own
//! reference.
//!
//! The figure is still asymmetric; this order moves the bias rather than removing it. A candidate
//! is marked down in full for what it lacks of the recording's spectrum, and barely for what it
//! adds where the recording has little, so the figure now favours a candidate richer than the
//! recording. Each candidate is rendered at velocity 99, and a note played much harder than that
//! is brighter than its own sound's render: that sound is marked down in full for the upper
//! partials its render lacks, and a richer candidate can be named over it. Of those 384, every
//! note played at velocity 100 was named right, 84 of 96 at 64 and 69 of 96 at 32, and 83 of 96 at
//! 127, against 89 with each candidate as its own reference: the one velocity at which this order
//! does worse.
//!
//! Six notes at velocity 127 were named right with each candidate as its own reference and wrongly
//! with the recording as the reference. Measured by spectral centroid, in each of the six the
//! note's own sound rendered duller than the note, by 4 to 16 semitones, and the sound named
//! rendered brighter than the note's own sound; in four of the six it was also brighter than the
//! note. The centroid is one figure for brightness: it does not show which partials the sound named
//! adds that the note lacks.
//!
//! implements: CAP.TOOLING.REFERENCE.CHARACTER
//! uses: CAP.PATCH.LOAD
//! uses: CAP.IO.PLAY

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use phaisor_engine::op::{Key, Moment, Span};
use phaisor_patch::Patch;
use phaisor_tooling::character::{CharacterError, character};
use phaisor_tooling::command_line::{self, CommandLine, Failure, Note, Program, in_full};
use phaisor_tooling::convert::{count_to_f64, samples_in};
use phaisor_tooling::level::peak;
use phaisor_tooling::sweep::{RATE, cell, read_reference, render_ours};

/// The length of each note's comparison, in seconds from its start in the recording.
const COMPARED: f64 = 1.0;

/// The fraction of the recording's peak below which a run of samples counts as silence.
const QUIET: f64 = 0.001;

/// The minimum length of silence before what follows counts as a new note, in seconds.
const GAP: f64 = 0.2;

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: which-sound-sounded <recording.wav> --notes=<note>[,<note>...] <sound.phaisor>
                           [more.phaisor ...]

Finds each note in the recording, in order, and says which saved sound it is closest to at the
key number given for it. The recording is a WAV file at 44,100 Hz; the key numbers are MIDI note
numbers, 60 being middle C, given in the order the notes were played.",
    values: &["notes"],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let recording_path = line.path(0, "recording")?;
    line.path(1, "sound")?;
    let notes: Vec<Key> = line
        .list::<Note>("notes")?
        .ok_or(command_line::Error::Missing("--notes=<note>,... option"))?
        .into_iter()
        .map(Note::get)
        .collect();
    let recording = read_reference(recording_path)
        .map_err(|why| format!("{}: {}", recording_path.display(), in_full(&why)))?;
    let sounds = line.positionals()[1..]
        .iter()
        .map(|path| load(Path::new(path)))
        .collect::<Result<Vec<_>, _>>()?;

    let starts = note_starts(&recording);
    if starts.len() != notes.len() {
        return Err(format!(
            "the recording holds {} notes and {} key numbers were given",
            starts.len(),
            notes.len()
        )
        .into());
    }
    print!("{}", table(&recording, &starts, &notes, &sounds));
    Ok(())
}

/// A saved sound, named by its file's stem.
fn load(path: &Path) -> Result<(String, Patch), String> {
    let sound = phaisor_patch::load(path)
        .map_err(|why| format!("cannot load {}: {why}", path.display()))?;
    let name = path.file_stem().map_or_else(
        || path.to_string_lossy().into_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    Ok((name, sound))
}

/// One row per note: each candidate's figure against it, and the closest.
fn table(recording: &[f64], starts: &[usize], notes: &[Key], sounds: &[(String, Patch)]) -> String {
    let length = samples_in(COMPARED, RATE);
    let compared = Span::new(COMPARED).expect("the comparison's length is a length of time");
    // Held to the end of the comparison: what is compared is the recording's held note.
    let held = Moment::new(COMPARED).expect("the comparison's length is a time after note-on");
    // A file's name is not this program's to choose, so each is escaped as a cell of the table, as a
    // refusal's reason is below.
    let names: Vec<String> = sounds.iter().map(|(name, _)| cell(name)).collect();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "| Note | Starts at | {} | Closest |",
        names.join(" | ")
    );
    let _ = writeln!(out, "|---|---|{}---|", "---|".repeat(sounds.len()));
    for (&start, &note) in starts.iter().zip(notes) {
        let end = (start + length).min(recording.len());
        let heard = &recording[start..end];
        let rendered: Vec<Vec<f64>> = sounds
            .iter()
            .map(|(_, patch)| render_ours(patch, note, compared, held))
            .collect();
        let (best, figures) = closest(heard, &rendered);
        let closest = best.map_or("none", |which| names[which].as_str());
        let shown: Vec<String> = figures
            .iter()
            .map(|figure| match figure {
                Ok(figure) => format!("{figure:.1} dB"),
                Err(why) => format!("not compared: {}", cell(&why.to_string())),
            })
            .collect();
        let _ = writeln!(
            out,
            "| {} | {:.2} s | {} | {closest} |",
            note.get(),
            count_to_f64(start) / RATE,
            shown.join(" | ")
        );
    }
    out
}

/// Each note's start: the first sample above the silence level after a silence of at least
/// [`GAP`].
fn note_starts(samples: &[f64]) -> Vec<usize> {
    let quiet = peak(samples) * QUIET;
    let gap = samples_in(GAP, RATE);
    let mut starts = Vec::new();
    let mut silent_for = gap;
    for (at, sample) in samples.iter().enumerate() {
        if sample.abs() > quiet {
            if silent_for >= gap {
                starts.push(at);
            }
            silent_for = 0;
        } else {
            silent_for += 1;
        }
    }
    starts
}

/// The candidate render closest to the recorded note by the timbre figure, with each candidate's
/// figure, or why the note cannot be compared with it. A candidate it cannot be compared with is
/// never the closest.
///
/// The recorded note is the reference of every comparison, so that every figure is weighted by
/// the same spectrum; why, and the bias that remains, are in this program's description above.
fn closest(
    heard: &[f64],
    candidates: &[Vec<f64>],
) -> (Option<usize>, Vec<Result<f64, CharacterError>>) {
    let figures: Vec<Result<f64, CharacterError>> = candidates
        .iter()
        .map(|rendered| character(heard, rendered, RATE).map(|compared| compared.tone_db))
        .collect();
    let best = figures
        .iter()
        .enumerate()
        .filter_map(|(which, figure)| figure.as_ref().ok().map(|figure| (which, *figure)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(which, _)| which);
    (best, figures)
}

#[cfg(test)]
mod tests {
    //! What this program owns: finding the notes in a recording, and choosing among candidates.
    //! The timbre figure itself is `CAP.TOOLING.REFERENCE.CHARACTER`'s and is tested there.

    use super::{GAP, RATE, closest, note_starts};
    use phaisor_tooling::convert::{count_to_f64, samples_in, to_count};

    /// One second of a tone with the given harmonic amplitudes.
    fn tone(hz: f64, harmonics: &[f64]) -> Vec<f64> {
        (0..to_count(RATE))
            .map(|n| {
                let turn = std::f64::consts::TAU * hz * count_to_f64(n) / RATE;
                harmonics
                    .iter()
                    .enumerate()
                    .map(|(k, strength)| strength * (count_to_f64(k + 1) * turn).sin())
                    .sum()
            })
            .collect()
    }

    /// Two notes separated by a silence longer than the gap are found as two notes, at their
    /// starts; a dip shorter than the gap does not start a third.
    #[test]
    fn notes_are_found_where_they_start() {
        let silence = vec![0.0; samples_in(GAP, RATE) + 10];
        let dip = vec![0.0; samples_in(GAP, RATE) / 4];
        let note = tone(262.0, &[1.0]);
        let mut recording = silence.clone();
        recording.extend(&note);
        recording.extend(&dip);
        recording.extend(&note);
        let second = recording.len() + silence.len();
        recording.extend(&silence);
        recording.extend(&note);
        let starts = note_starts(&recording);
        assert_eq!(starts.len(), 2, "found {starts:?}");
        assert!(
            starts[0].abs_diff(silence.len()) < 4,
            "first at {}",
            starts[0]
        );
        assert!(starts[1].abs_diff(second) < 4, "second at {}", starts[1]);
    }

    /// A bright note is identified as the bright candidate and a dull one as the dull candidate,
    /// in whichever order the candidates are given.
    #[test]
    fn the_closest_candidate_is_the_one_named() {
        let plain = tone(262.0, &[1.0]);
        let bright = tone(262.0, &[1.0, 0.7, 0.5, 0.35, 0.25]);
        let candidates = vec![plain.clone(), bright.clone()];
        assert_eq!(closest(&bright, &candidates).0, Some(1));
        assert_eq!(closest(&plain, &candidates).0, Some(0));
        let swapped = vec![bright.clone(), plain];
        assert_eq!(closest(&bright, &swapped).0, Some(0));
    }

    /// A note duller than its sound's render, as a note played softer than the candidates are
    /// rendered is, is named as that sound, not as a candidate with fewer partials that matches it
    /// no better.
    ///
    /// No candidate matches the note exactly here, as none does in a recording at another velocity.
    /// With each candidate the reference of its own figure, the sine would be marked down only for
    /// the share of the note's energy its one partial leaves out, and named; with the note the
    /// reference of every figure, the sine is marked down in full for the partials it lacks.
    #[test]
    fn a_note_duller_than_its_sound_is_not_named_as_a_sparser_one() {
        let heard = tone(262.0, &[1.0, 0.3, 0.15, 0.06, 0.03]);
        let its_sound = tone(262.0, &[1.0, 0.7, 0.5, 0.35, 0.25]);
        let sine = tone(262.0, &[1.0]);
        let (best, figures) = closest(&heard, &[sine, its_sound]);
        println!("the sine, then the note's own sound: {figures:?}");
        assert_eq!(
            best,
            Some(1),
            "the note's own sound is named, not the sine: {figures:?}"
        );
    }

    /// A note brighter than its sound's render, as a note played harder than the candidates are
    /// rendered is, can be named as a candidate richer than the note: a known limit, held here so
    /// that it is seen.
    ///
    /// With the note the reference of every figure, the note's own sound is marked down in full
    /// for the upper partials the note has and its render lacks, and the richer candidate almost
    /// only for the share of its energy that its added partials take, since the note has nothing
    /// in their bands. Against the note as its sound renders it, the same candidates name its
    /// sound, so the richer candidate is named only because the note is brighter. A figure that
    /// counted the energy a candidate adds would remove the limit and fail this test, and this
    /// program's description would change with it.
    #[test]
    fn a_note_brighter_than_its_sound_can_be_named_as_a_richer_one() {
        let its_sound = tone(262.0, &[1.0, 0.3, 0.15, 0.06, 0.03]);
        let brighter = tone(262.0, &[1.0, 0.7, 0.5, 0.35, 0.25]);
        // Five partials near the brighter note's, and seven above them that the note does not have.
        let partials = [
            1.0, 0.6, 0.45, 0.4, 0.3, 0.3, 0.25, 0.2, 0.2, 0.15, 0.15, 0.1,
        ];
        let richer = tone(262.0, &partials);
        let candidates = [its_sound.clone(), richer];

        let (best, figures) = closest(&its_sound, &candidates);
        println!("as its sound renders it; its sound, then the richer one: {figures:?}");
        assert_eq!(
            best,
            Some(0),
            "a note as its sound renders it is named as that sound: {figures:?}"
        );

        let (best, figures) = closest(&brighter, &candidates);
        println!("brighter; its sound, then the richer one: {figures:?}");
        assert_eq!(
            best,
            Some(1),
            "a note brighter than its sound's render is named as the richer candidate: {figures:?}"
        );
    }
}
