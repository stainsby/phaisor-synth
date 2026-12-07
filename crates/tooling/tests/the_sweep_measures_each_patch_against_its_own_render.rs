//! The library sweep measures each patch against the reference render made for it, and no other:
//! not one a previous patch left behind, and not one another sweep running at the same moment is
//! writing.
//!
//! The reference renderer is a separate program the sweep runs once per patch and note, telling it
//! where to write. These tests give the sweep a stand-in for it, a shell script that records where
//! it was told to write and writes only for the first patch, so the sweep's handling of that file
//! is seen directly.

use std::path::{Path, PathBuf};
use std::process::Command;

use phaisor_test_support::Scratch;
use phaisor_tooling::convert::count_to_f64;
use phaisor_tooling::soundfile;
use phaisor_tooling::sweep::RATE;

mod dx7_voice;

/// A DX7 bank of 32 identical voices, as [`dx7_voice::packed_bank`] writes them, so that a voice
/// measured against a render gives a reading rather than a refusal.
fn a_bank(into: &Path) -> PathBuf {
    let bank = dx7_voice::packed_bank(|_| *b"SINE      ");
    let library = into.join("library");
    std::fs::create_dir_all(&library).expect("the library can be made");
    std::fs::write(library.join("one.syx"), bank).expect("the bank can be written");
    library
}

/// Half a second of a middle C sine at the sweep's own sample rate, as a WAV file the sweep reads
/// as it reads the reference renderer's.
fn a_render(into: &Path) -> PathBuf {
    let samples: Vec<f64> = (0..22_050)
        .map(|at| (std::f64::consts::TAU * 261.63 * count_to_f64(at) / RATE).sin() * 0.5)
        .collect();
    let path = into.join("render.wav");
    soundfile::write(&samples, RATE, &path).expect("the render can be written");
    path
}

/// The stand-in for the reference renderer. Its seventh argument is the file to write. It records
/// that path, then copies the render there for patch 1, exits successfully having written nothing
/// for patch 2, and refuses every other patch.
fn a_renderer(into: &Path, render: &Path, log: &Path) -> PathBuf {
    let script = format!(
        "#!/bin/sh\n\
         echo \"$7\" >> '{log}'\n\
         case \"$2\" in\n\
         \x20 1) cp '{render}' \"$7\" ;;\n\
         \x20 2) ;;\n\
         \x20 *) exit 1 ;;\n\
         esac\n",
        log = log.display(),
        render = render.display(),
    );
    let path = into.join(format!(
        "renderer-{}.sh",
        log.file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
    ));
    std::fs::write(&path, script).expect("the stand-in can be written");
    let made = Command::new("chmod")
        .arg("+x")
        .arg(&path)
        .status()
        .expect("chmod runs");
    assert!(made.success(), "the stand-in can be made runnable");
    path
}

/// Starts one sweep of the library at middle C, one patch at a time, writing its report beside it.
fn a_sweep(renderer: &Path, library: &Path, report: &Path) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_sweep-corpus"))
        .arg(renderer)
        .arg(library)
        .args(["--notes=60", "--threads=1", "--held=0.25", "--total=0.5"])
        .arg(format!("--out={}", report.display()))
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the sweep starts")
}

/// A patch whose renderer exits successfully without writing is refused, not measured against the
/// render the patch before it left in the same file.
#[test]
fn a_patch_whose_render_was_not_written_is_refused_not_measured_against_the_last() {
    let here = Scratch::new("sweep-own-render-not-written");
    let library = a_bank(&here);
    let render = a_render(&here);
    let renderer = a_renderer(&here, &render, &here.join("told.log"));
    let report = here.join("report.md");
    let status = a_sweep(&renderer, &library, &report)
        .wait()
        .expect("the sweep finishes");
    assert!(status.success(), "the sweep must finish successfully");
    let text = std::fs::read_to_string(&report).expect("the sweep wrote its report");
    let summary = text
        .lines()
        .find(|line| line.starts_with("**1 banks"))
        .unwrap_or_default();
    println!("{summary}");
    assert_eq!(
        summary, "**1 banks, 32 sounds, 1 notes each: 1 measurements.** 31 could not be measured.",
        "only patch 1 was rendered, so only patch 1 may be measured, of the bank's 32 sounds"
    );
    assert!(
        text.contains("| one.syx | 2 |"),
        "patch 2, whose render was not written, must be listed as not measured"
    );
}

/// A sweep held to a baseline that measured a sound this sweep could not measure is refused, with
/// status 1, naming the sound, even though every figure it did measure is the baseline's own.
///
/// The baseline is the first sweep's report with patch 2 moved from what could not be measured to
/// what was measured: its row removed and its count lowered by one. A patch that stops being
/// measurable leaves the distributions, so only this list can show it; a guard reading the
/// distributions alone passes this sweep.
#[test]
fn a_sound_the_baseline_measured_and_this_sweep_could_not_refuses_the_sweep() {
    let here = Scratch::new("sweep-newly-unmeasured");
    let library = a_bank(&here);
    let render = a_render(&here);
    let renderer = a_renderer(&here, &render, &here.join("told.log"));
    let first = here.join("first.md");
    let status = a_sweep(&renderer, &library, &first)
        .wait()
        .expect("the first sweep finishes");
    assert!(
        status.success(),
        "the first sweep, with no baseline, passes"
    );

    let written = std::fs::read_to_string(&first).expect("the first sweep wrote its report");
    let without_patch_2: Vec<&str> = written
        .lines()
        .filter(|line| !line.starts_with("| one.syx | 2 |"))
        .collect();
    assert_eq!(
        without_patch_2.len() + 1,
        written.lines().count(),
        "the premise: patch 2 is listed once as not measured"
    );
    let baseline = without_patch_2
        .join("\n")
        .replace("31 could not be measured.", "30 could not be measured.");
    assert_ne!(
        baseline,
        without_patch_2.join("\n"),
        "the premise: the first sweep counted 31 patches it could not measure"
    );
    let baseline_path = here.join("baseline.md");
    std::fs::write(&baseline_path, baseline).expect("the baseline can be written");

    let again = Command::new(env!("CARGO_BIN_EXE_sweep-corpus"))
        .arg(&renderer)
        .arg(&library)
        .args(["--notes=60", "--threads=1", "--held=0.25", "--total=0.5"])
        .arg(format!("--against={}", baseline_path.display()))
        .arg(format!("--out={}", here.join("second.md").display()))
        .output()
        .expect("the second sweep runs");
    let said = String::from_utf8_lossy(&again.stderr);
    println!("{said}");
    assert_eq!(
        again.status.code(),
        Some(1),
        "a sweep that could not measure a patch its baseline measured is refused"
    );
    assert!(
        said.contains("one.syx sound 2"),
        "the refusal names the patch: {said}"
    );
}

/// Two sweeps running at the same moment are never told to write to the same file.
#[test]
fn two_sweeps_at_once_never_share_a_render_file() {
    let here = Scratch::new("sweep-own-render-at-once");
    let library = a_bank(&here);
    let render = a_render(&here);
    let logs = [here.join("first.log"), here.join("second.log")];
    let sweeps: Vec<_> = logs
        .iter()
        .enumerate()
        .map(|(which, log)| {
            let renderer = a_renderer(&here, &render, log);
            a_sweep(
                &renderer,
                &library,
                &here.join(format!("report-{which}.md")),
            )
        })
        .collect();
    for mut sweep in sweeps {
        assert!(
            sweep.wait().expect("a sweep finishes").success(),
            "each sweep must finish successfully"
        );
    }
    let told: Vec<std::collections::BTreeSet<String>> = logs
        .iter()
        .map(|log| {
            std::fs::read_to_string(log)
                .expect("each stand-in was run")
                .lines()
                .map(str::to_owned)
                .collect()
        })
        .collect();
    println!("told {:?} and {:?}", told[0], told[1]);
    assert!(
        told[0].is_disjoint(&told[1]),
        "two sweeps at once were told to write to the same file: {:?}",
        told[0].intersection(&told[1]).collect::<Vec<_>>()
    );
}
