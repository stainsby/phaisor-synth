//! Tests of the figures a sweep reports, read back from a report, and the guard that holds a later
//! sweep to them: `CAP.TOOLING.REFERENCE.SWEEP`.

use std::fmt::Write as _;

use phaisor_engine::op::Key;

use super::{
    BaselineError, Figures, HEARING_LINE, Movement, QUANTILE_ALLOWANCE_DB, SHARE_ALLOWANCE_POINTS,
    TAPER_LINE_HANN, UNMEASURED_HEADING, Unmeasured, WITHIN_BOUNDS, write_unmeasured,
};
use crate::bank::tests::voice_numbered;
use crate::sweep::tests::reading;
use crate::sweep::{MeasuredAt, Refusal, Sweep, Timing};

/// The settings every sweep in these tests is measured at: a sweep's own.
fn usual() -> MeasuredAt {
    MeasuredAt::default()
}

/// A report written by a sweep can be read back as the figures that wrote it.
///
/// This is what makes the regression guard possible. The baseline is a report written by an
/// earlier sweep; if reading it back does not recover the same figures, every comparison against
/// it measures the reader rather than the instrument.
#[test]
fn a_report_reads_back_as_the_figures_that_wrote_it() {
    let sweep = sweep_of(&[0.1, 0.4, 0.9, 1.5, 2.5, 12.0]);
    let read = Figures::read_from(&report_of(&sweep), &usual()).expect("the report is well formed");
    assert_eq!(
        read,
        Figures::of(&sweep),
        "reading a report back must recover it"
    );
}

/// The parts of a report a later sweep reads are written in the form stated here, as text rather
/// than taken from the writer.
///
/// The round trip above cannot see the writer and the reader changed together, and every report
/// written before such a change would stop reading as a baseline. A refused baseline must be taken
/// again, which resets the standard the guard holds the instrument to, so a change of form must be
/// a decision made here, not a side effect.
#[test]
fn a_report_is_written_in_the_form_a_later_sweep_reads() {
    let mut sweep = sweep_refusing(&[("B.syx", Some(4)), ("C.syx", None)], 1);
    sweep.banks = 2;
    let written = report_of(&sweep);
    for line in [
        "**2 banks, 64 sounds, 3 notes each: 1 measurements.** 2 could not be measured.",
        "**Measured at notes 36, 60, 84; velocity 99; released after 1 s; renders 2 s long.**",
        "**Measured with a raised-cosine fade on every block.**",
        "**Each band judged and counted by its loudness to the ear, on the A-weighting curve.**",
        "## The distribution of tone",
        "## The distribution of shape",
        "| Share of measurements | At or below |",
        "| best tenth | 0.5 dB |",
        "| all of them (the worst) | 0.5 dB |",
        "| Within | Measurements | Share |",
        "| 1 dB | 1 | 100.0% |",
        "| 20 dB | 1 | 100.0% |",
        "## What could not be measured",
        "| Bank | Sound number | Why |",
        "| B.syx | 4 | the reference renderer refused it |",
        "| C.syx | all of it | the reference renderer refused it |",
    ] {
        assert!(
            written.lines().any(|one| one.starts_with(line)),
            "a report carries `{line}`, as the reports before it did:\n{written}"
        );
    }
}

/// A baseline that cannot be read is refused, never treated as nothing to beat.
///
/// A guard whose baseline silently reads as zero passes everything, which is worse than no guard
/// because it reports success. Each case here is a way a baseline can be wrong: not a sweep report
/// at all, a report missing one of its rows, and a row whose figure is not a number.
#[test]
fn a_baseline_that_cannot_be_read_is_refused() {
    let complete = report_of(&sweep_of(&[0.1, 0.5, 2.0]));

    assert!(
        Figures::read_from("# Something else entirely\n\nnothing here.\n", &usual()).is_err(),
        "a document that is not a sweep report is refused"
    );

    let missing = complete.replace("| best quarter | 0.5 dB |\n", "");
    assert!(
        Figures::read_from(&missing, &usual()).is_err(),
        "a report missing one of its rows is refused"
    );

    let unreadable = complete.replace("| best tenth | 0.1 dB |", "| best tenth | most of it |");
    assert!(
        Figures::read_from(&unreadable, &usual()).is_err(),
        "a row whose figure is not a number is refused"
    );
}

/// A sweep no further away than its baseline is accepted; one that has drifted is refused.
///
/// Both directions are in one test deliberately. A guard tested only on the failing case can pass
/// by refusing everything, which is the same fault as a guard that accepts everything and is
/// harder to notice because it looks strict.
#[test]
fn drifting_further_from_the_reference_is_refused_and_improving_is_not() {
    let baseline = Figures::of(&sweep_of(&[0.1, 0.5, 0.9, 1.5, 2.5, 12.0]));

    let unchanged = Figures::of(&sweep_of(&[0.1, 0.5, 0.9, 1.5, 2.5, 12.0]));
    let moved = unchanged.against(&baseline).expect("the same rows");
    assert!(
        moved.iter().all(|one| !one.refused),
        "a sweep identical to its baseline must be accepted"
    );

    // Every patch closer than before: every figure improves and nothing may be refused.
    let better = Figures::of(&sweep_of(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6]));
    let moved = better.against(&baseline).expect("the same rows");
    assert!(
        moved.iter().all(|one| !one.refused),
        "a sweep closer to the reference than its baseline must be accepted"
    );
    assert!(
        moved.iter().any(|one| one.worse_by < 0.0),
        "an improvement is reported as an improvement, not as no movement"
    );

    // The median pushed well past the allowance.
    let worse = Figures::of(&sweep_of(&[0.1, 0.5, 4.0, 4.5, 5.0, 12.0]));
    let moved = worse.against(&baseline).expect("the same rows");
    let refused: Vec<&Movement> = moved.iter().filter(|one| one.refused).collect();
    assert!(
        !refused.is_empty(),
        "a sweep further from the reference must be refused"
    );
    assert!(
        refused.iter().any(|one| one.what.contains("half")),
        "the refusal names the figure that moved: {refused:?}"
    );
    assert!(
        moved[0].worse_by >= moved[moved.len() - 1].worse_by,
        "the worst movement is reported first"
    );
}

/// A movement inside the allowance is reported but does not refuse the sweep.
///
/// The allowance exists because a guard that refuses every small fluctuation gets switched off.
/// The share figures below move by no more than [`SHARE_ALLOWANCE_POINTS`], the cost measured on a
/// change that improved the sweep: raising the click bound to the DX7's own steepest envelope step.
#[test]
fn a_movement_inside_the_allowance_is_reported_but_does_not_refuse() {
    // Two measurements in two thousand crossing the bound is one printed step, 0.1 of a percentage
    // point, which is what raising the click bound cost at the 20 dB bound. The readings that move
    // are chosen so that no quantile straddles them, because the point here is a share falling on
    // its own.
    let mut close: Vec<f64> = (0..2000)
        .map(|which| if which < 1900 { 0.5 } else { 8.0 })
        .collect();
    let baseline = Figures::of(&sweep_of(&close));
    close[1899] = 8.0;
    close[1898] = 8.0;
    let after = Figures::of(&sweep_of(&close));

    let moved = after.against(&baseline).expect("the same rows");
    let slipped = moved
        .iter()
        .find(|one| one.what.contains("within 1 dB"))
        .expect("the share within 1 dB is reported");
    assert!(
        slipped.worse_by > 0.0,
        "the share did fall, and the report says so: {slipped:?}"
    );
    assert!(
        slipped.worse_by <= SHARE_ALLOWANCE_POINTS,
        "this much is what an improvement cost: {slipped:?}"
    );
    assert!(
        !slipped.refused,
        "a movement inside the allowance does not refuse the sweep"
    );
    assert!(
        moved.iter().all(|one| !one.refused),
        "and nothing else moved either, so the whole sweep stands: {moved:?}"
    );

    // Two printed steps exceed the allowance and are refused. Without this the test above would
    // pass for a guard that never refuses a share at all.
    close[1897] = 8.0;
    close[1896] = 8.0;
    let further = Figures::of(&sweep_of(&close));
    let moved = further.against(&baseline).expect("the same rows");
    let slipped = moved
        .iter()
        .find(|one| one.what.contains("within 1 dB"))
        .expect("the share within 1 dB is reported");
    assert!(
        slipped.refused,
        "twice the allowance is refused: {slipped:?}"
    );
}

/// The settings of a sweep at the given notes, release time and render length, in seconds.
fn at(notes: &[u8], held: f64, total: f64) -> MeasuredAt {
    MeasuredAt::new(
        notes
            .iter()
            .map(|note| Key::new(*note).expect("a MIDI key"))
            .collect(),
        Timing::new(held, total).expect("a release within the render"),
    )
}

/// A baseline taken at other notes, another release time, another render length or another
/// velocity is refused when it is read, before anything is measured, naming each setting that
/// differs; so is one that does not state its settings. Its rows are found by their labels: in
/// another order they read as the same figures, and one missing, or a share counted within another
/// bound, is refused rather than another row compared in its place.
///
/// Each setting moves every figure in the library at once, so a comparison across one would report
/// the change in what was measured as this instrument moving towards or away from the reference.
#[test]
fn a_baseline_measured_differently_cannot_be_compared() {
    let sweep = sweep_of(&[0.1, 0.5, 2.0]);
    let written = report_of(&sweep);
    assert_eq!(
        Figures::read_from(&written, &usual()),
        Ok(Figures::of(&sweep)),
        "the premise: a report reads back at the settings it states"
    );

    for (other, named) in [
        (
            at(&[96], 1.0, 2.0),
            "notes 36, 60, 84 in the baseline and 96 here",
        ),
        (
            at(&[36, 60, 84], 0.3, 2.0),
            "released after 1 s in the baseline and 0.3 s here",
        ),
        (
            at(&[36, 60, 84], 1.0, 1.5),
            "renders 2 s long in the baseline and 1.5 s here",
        ),
    ] {
        let refused = Figures::read_from(&written, &other)
            .expect_err("a baseline taken at other settings must be refused");
        assert_eq!(
            refused,
            BaselineError::OtherSettings {
                baseline: usual(),
                sweep: other,
            }
        );
        let said = refused.to_string();
        assert!(said.contains(named), "the refusal names {named}: {said}");
    }
    // No sweep strikes at another velocity, so the baseline's is changed by hand.
    let struck_harder = written.replace("; velocity 99;", "; velocity 100;");
    let said = Figures::read_from(&struck_harder, &usual())
        .expect_err("a baseline struck at another velocity must be refused")
        .to_string();
    assert!(
        said.contains("velocity 100 in the baseline and 99 here"),
        "the refusal names the velocity: {said}"
    );
    assert!(
        Figures::read_from(&written, &at(&[84, 36, 60], 1.0, 2.0)).is_ok(),
        "the same notes given in another order are the same notes"
    );

    // A report that does not state its settings.
    let unstated: String = written
        .lines()
        .filter(|line| !line.starts_with("**Measured at notes"))
        .flat_map(|line| [line, "\n"])
        .collect();
    assert_eq!(
        Figures::read_from(&unstated, &usual()),
        Err(BaselineError::NoSettings)
    );
    assert!(
        matches!(
            Figures::read_from(
                &written.replace("; velocity 99;", "; velocity loud;"),
                &usual()
            ),
            Err(BaselineError::Settings(_))
        ),
        "a statement of the settings that does not read is refused"
    );

    every_row_is_compared_with_its_own(&written, &sweep);
}

/// The rest of [`a_baseline_measured_differently_cannot_be_compared`]: a baseline's rows are found
/// by their labels, one missing or counted within another bound is refused naming it, and the
/// comparison itself refuses two distributions whose rows differ. The comparison pairs rows by
/// position, so one row short would otherwise shift every row after it.
fn every_row_is_compared_with_its_own(written: &str, sweep: &Sweep) {
    let row = |label: &str| {
        written
            .lines()
            .find(|line| line.starts_with(&format!("| {label} |")))
            .expect("the row is written")
            .to_owned()
    };
    let (tenth, quarter) = (row("best tenth"), row("best quarter"));
    let reordered = written
        .replacen(&tenth, "\u{0}", 1)
        .replacen(&quarter, &tenth, 1)
        .replacen('\u{0}', &quarter, 1);
    assert_ne!(reordered, written, "the premise: two rows changed places");
    assert_eq!(
        Figures::read_from(&reordered, &usual()),
        Ok(Figures::of(sweep)),
        "rows in another order are read by their labels"
    );
    assert!(
        matches!(
            Figures::read_from(&written.replacen(&format!("{quarter}\n"), "", 1), &usual()),
            Err(BaselineError::NoQuantile {
                label: "best quarter",
                ..
            })
        ),
        "a baseline missing a row is refused, naming the row"
    );

    let within_five = row("5 dB");
    for (changed, how) in [
        (
            written.replacen(&format!("{within_five}\n"), "", 1),
            "missing",
        ),
        (
            written.replacen(
                &within_five,
                &within_five.replacen("| 5 dB |", "| 4 dB |", 1),
                1,
            ),
            "counted within another bound",
        ),
    ] {
        assert_ne!(changed, written, "the premise: the share row was changed");
        assert!(
            matches!(
                Figures::read_from(&changed, &usual()),
                Err(BaselineError::NoShare { ref bound, .. }) if bound == "5 dB"
            ),
            "a baseline with a share row {how} is refused, naming the row"
        );
    }

    let figures = Figures::of(sweep);
    let mut short = figures.clone();
    short.tone.shares.pop();
    let mut swapped = figures.clone();
    swapped.tone.shares.swap(0, 1);
    let mut relabelled = figures.clone();
    relabelled.tone.quantiles.swap(0, 1);
    for (other, how) in [
        (short, "a share row short"),
        (swapped, "its share rows in another order"),
        (relabelled, "its quantile rows in another order"),
    ] {
        assert!(
            matches!(figures.against(&other), Err(BaselineError::OtherRows)),
            "figures with {how} are refused by the comparison, not compared row by row"
        );
    }
}

/// A baseline whose spectra were measured under another taper is refused when it is read, before
/// anything is measured.
///
/// Changing the taper moves every figure in the library at once, so a comparison across it would
/// report a change in the measurement as a change in the instrument. A report states the taper it
/// was measured under; one that does not state the comparison's own was measured under another.
#[test]
fn a_baseline_from_another_taper_is_refused() {
    let written = report_of(&sweep_of(&[0.1, 0.5, 2.0]));
    assert!(
        Figures::read_from(&written, &usual()).is_ok(),
        "a report measured under the comparison's own taper reads back"
    );

    let other = written.replace(
        TAPER_LINE_HANN,
        "Each spectrum was measured with no fade at all.",
    );
    let refused = Figures::read_from(&other, &usual())
        .expect_err("a baseline from another taper must be refused");
    assert_eq!(refused, BaselineError::OtherTaper);
    let said = refused.to_string();
    assert!(
        said.contains("raised-cosine fade") && said.contains("Retake the baseline"),
        "the refusal says how this sweep measured and what to do about it: {said}"
    );
}

/// The allowances are the numbers the report and the guard both quote.
///
/// A bare pinning test, so that changing either constant is a deliberate act with a failing test in
/// front of it rather than an unnoticed edit. Loosening one changes what this capability
/// guarantees, and is a weakening of this test like loosening any tolerance.
#[test]
fn the_allowances_are_what_they_are_recorded_as() {
    assert!(
        (QUANTILE_ALLOWANCE_DB - 0.1).abs() < f64::EPSILON,
        "one step of the precision a report prints to"
    );
    assert!(
        (SHARE_ALLOWANCE_POINTS - 0.1).abs() < f64::EPSILON,
        "measured on 2026-08-17: the one printed step that lifting the click limit cost"
    );
}

/// A baseline whose bands were counted unweighted, as a meter reads them, is refused when it is
/// read, as one from another taper is.
///
/// A report states that it counted bands by their loudness to the ear; one that does not state it
/// counted them the other way.
#[test]
fn a_baseline_counted_as_a_meter_reads_is_refused() {
    let written = report_of(&sweep_of(&[0.1, 0.5, 2.0]));
    assert!(
        Figures::read_from(&written, &usual()).is_ok(),
        "a report counted as this sweep counts reads back"
    );

    let metered = written.replace(HEARING_LINE, "");
    let refused = Figures::read_from(&metered, &usual())
        .expect_err("a baseline counted the other way must be refused");
    assert_eq!(refused, BaselineError::OtherHearing);
    let said = refused.to_string();
    assert!(
        said.contains("as a meter reads it") && said.contains("Retake the baseline"),
        "the refusal says which way this sweep counted and what to do: {said}"
    );
}

/// A sweep whose tone figures are unchanged and whose amplitude envelopes are further from the
/// reference is refused.
///
/// This is the case the shape figures exist for, and it occurs in the library: `WATER GDN`, sound
/// 25 of the DX7's `ROM2B.syx`, measured 0.5 dB in tone and 5.4 dB in shape at note 84 on
/// 2026-12-05, the right timbre with the wrong amplitude envelope (the measurement is given with
/// its command at [`Aspect::Shape`](crate::sweep::Aspect::Shape)). A guard reading only the tone
/// distribution would report a library-wide envelope drift as no movement.
#[test]
fn getting_worse_only_in_how_notes_grow_and_fade_is_still_refused() {
    let baseline = Figures::of(&sweep_of_shapes(
        &[0.1, 0.5, 0.9, 1.5, 2.5, 12.0],
        &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6],
    ));
    // Identical tone figures; every note's amplitude envelope is now much further from the
    // reference.
    let drifted = Figures::of(&sweep_of_shapes(
        &[0.1, 0.5, 0.9, 1.5, 2.5, 12.0],
        &[4.1, 4.2, 4.3, 4.4, 4.5, 4.6],
    ));

    let moved = drifted.against(&baseline).expect("the same rows");
    let refused: Vec<&Movement> = moved.iter().filter(|one| one.refused).collect();
    assert!(
        !refused.is_empty(),
        "a sweep whose notes move worse must be refused even though its tone is identical"
    );
    assert!(
        refused.iter().all(|one| one.what.contains("in shape")),
        "and everything refused must be a shape figure, since tone did not move: {refused:?}"
    );
    assert!(
        moved
            .iter()
            .any(|one| !one.what.contains("in shape") && !one.refused),
        "the tone figures must still be reported, and reported as unmoved"
    );
}

/// A baseline that carries no shape figures guards tone alone, and says so.
///
/// The absence of shape figures must not read as agreement. Such a report is still a usable
/// baseline for tone; what would be wrong is comparing against one and reporting that nothing
/// moved, when the amplitude envelopes were never compared.
#[test]
fn an_older_baseline_guards_tone_alone_rather_than_passing_shape_silently() {
    let sweep = sweep_of_shapes(&[0.1, 0.5, 2.0], &[0.1, 0.2, 0.3]);
    let figures = Figures::of(&sweep);
    let tone_alone = report_of(&sweep)
        .split("## The distribution of shape")
        .next()
        .expect("the tone half of the report")
        .to_owned();

    let baseline = Figures::read_from(&tone_alone, &usual())
        .expect("a report without shape is still a baseline");
    assert!(
        !baseline.compares_shape(),
        "a baseline with no shape section must say it cannot compare shape"
    );
    assert!(
        figures.compares_shape(),
        "a sweep taken today always carries shape"
    );

    // Amplitude envelopes far further off, against a baseline that cannot see it.
    let drifted = Figures::of(&sweep_of_shapes(&[0.1, 0.5, 2.0], &[9.1, 9.2, 9.3]));
    let moved = drifted
        .against(&baseline)
        .expect("the tone rows still line up");
    assert!(
        moved.iter().all(|one| !one.what.contains("in shape")),
        "no shape figure may be reported against a baseline that has none: {moved:?}"
    );
    assert!(
        moved.iter().all(|one| !one.refused),
        "and the comparison stands on tone, which did not move"
    );
}

/// A sweep of readings at the given distances, one patch each, all at middle C.
fn sweep_of(distances: &[f64]) -> Sweep {
    Sweep {
        readings: distances
            .iter()
            .enumerate()
            .map(|(which, tone)| reading("A", which + 1, 60, *tone))
            .collect(),
        ..Sweep::default()
    }
}

/// A sweep of readings at the given tone and shape distances, one patch each, all at middle C.
fn sweep_of_shapes(tones: &[f64], shapes: &[f64]) -> Sweep {
    Sweep {
        readings: tones
            .iter()
            .zip(shapes)
            .enumerate()
            .map(|(which, (tone, shape))| {
                let mut one = reading("A", which + 1, 60, *tone);
                one.shape_db = *shape;
                one
            })
            .collect(),
        ..Sweep::default()
    }
}

/// A report of `sweep` as `sweep-corpus` writes one, in every part a later sweep reads: its head,
/// its two distributions, and what could not be measured; with a table between them whose first
/// column could be mistaken for one of the rows above, if the reader were to look outside the
/// section it was told to read.
///
/// The parts a later sweep reads are written by the writers the program calls, so that what is
/// tested is the round trip a baseline makes. The prose between them is abbreviated, which is
/// itself worth testing: the reader must find its rows by their headings rather than by counting
/// lines.
fn report_of(sweep: &Sweep) -> String {
    let mut out = String::from("# How close this instrument is\n\nSome prose.\n\n");
    sweep.write_head(&mut out);
    Figures::of(sweep).write_distributions(&mut out);
    out.push_str("## The sounds furthest from the reference\n\n");
    out.push_str("| Sound | Bank | Tone |\n|---|---|---|\n");
    out.push_str("| best tenth | ROM1A.syx | 99.9 dB |\n");
    let _ = writeln!(out, "| {:.0} dB | ROM1A.syx | 99.9 dB |", WITHIN_BOUNDS[0]);
    out.push('\n');
    write_unmeasured(&mut out, &sweep.refusals);
    out
}

/// A sweep of one reading, and of a refusal for each of `refused`, a bank and a sound number or
/// `None` for the whole of it, at each of `notes`.
fn sweep_refusing(refused: &[(&str, Option<usize>)], notes: usize) -> Sweep {
    let mut sweep = sweep_of(&[0.5]);
    for (bank, number) in refused {
        for _ in 0..notes {
            sweep.refusals.push(Refusal {
                bank: (*bank).to_owned(),
                voice: number.map(voice_numbered),
                because: "the reference renderer refused it".to_owned(),
            });
        }
    }
    sweep
}

/// A sound the baseline measured and this sweep could not is named, once however many of its
/// notes failed, including one in a bank where the baseline could not measure another sound; a
/// sound the baseline could not measure either is not.
///
/// A sound that cannot be measured leaves the distributions, so one that stops being measurable
/// moves them, if at all, towards the reference: without this, a fault that made a sound
/// unmeasurable would pass the guard as an improvement. Sounds are told apart by bank and number,
/// not by bank alone, so a bank with one sound the baseline could not measure does not hide the
/// next.
#[test]
fn a_sound_the_baseline_measured_and_this_sweep_could_not_is_named() {
    let baseline = Figures::read_from(
        &report_of(&sweep_refusing(&[("B.syx", Some(4))], 3)),
        &usual(),
    )
    .expect("a report naming what it could not measure is a baseline");

    let now = Figures::of(&sweep_refusing(
        &[
            ("B.syx", Some(4)),
            ("B.syx", Some(5)),
            ("A.syx", Some(2)),
            ("/library/locked", None),
        ],
        3,
    ));
    assert_eq!(
        now.newly_unmeasured(&baseline),
        vec![
            Unmeasured {
                bank: "/library/locked".to_owned(),
                voice: None,
            },
            Unmeasured {
                bank: "A.syx".to_owned(),
                voice: Some(voice_numbered(2)),
            },
            Unmeasured {
                bank: "B.syx".to_owned(),
                voice: Some(voice_numbered(5)),
            },
        ],
        "the three sounds measured before are named, each once, and the one never measured is not"
    );

    let same = Figures::of(&sweep_refusing(&[("B.syx", Some(4))], 1));
    assert!(
        same.newly_unmeasured(&baseline).is_empty(),
        "a sound the baseline could not measure either is not held against this sweep"
    );
}

/// A baseline that does not count and name every measurement it could not make is refused when it
/// is read, as is a row that names no sound.
///
/// Without the whole list, a sound this sweep cannot measure could not be told from one the
/// baseline could not measure either, and the guard would pass it.
#[test]
fn a_baseline_that_does_not_name_all_it_could_not_measure_is_refused() {
    let written = report_of(&sweep_refusing(&[("B.syx", Some(4))], 1));
    assert!(
        Figures::read_from(&written, &usual()).is_ok(),
        "the premise"
    );

    assert_eq!(
        Figures::read_from(
            &written.replace("1 could not be measured.", "2 could not be measured."),
            &usual()
        ),
        Err(BaselineError::UnmeasuredNotNamed {
            named: 1,
            counted: 2
        })
    );
    assert_eq!(
        Figures::read_from(&written.replace(" could not be measured.", "."), &usual()),
        Err(BaselineError::NoUnmeasuredCount)
    );
    assert!(
        matches!(
            Figures::read_from(
                &written.replace("| B.syx | 4 |", "| B.syx | four |"),
                &usual()
            ),
            Err(BaselineError::UnmeasuredRow(_))
        ),
        "a row whose sound number is not a number names no sound"
    );
    for number in ["0", "33"] {
        assert!(
            matches!(
                Figures::read_from(
                    &written.replace("| B.syx | 4 |", &format!("| B.syx | {number} |")),
                    &usual()
                ),
                Err(BaselineError::UnmeasuredRow(_))
            ),
            "a row numbering sound {number} names no sound of a bank of 32"
        );
    }
    // A count with no table under it names none of what it counts.
    assert_eq!(
        Figures::read_from(
            &written.replace(UNMEASURED_HEADING, "## Something else"),
            &usual()
        ),
        Err(BaselineError::UnmeasuredNotNamed {
            named: 0,
            counted: 1
        }),
        "a baseline that counts what it could not measure and has no table of it"
    );
}

/// A refusal whose reason or bank name holds a `|`, a backslash or a line break is written so that
/// the report still reads back as a baseline, naming the same sounds.
///
/// The reason is what the reference renderer said, or an error naming a file, and the bank's name
/// is a file name: none of them is this program's to choose. Written as they are, a `|` would split
/// its row, and the program's own report would be refused as its next baseline.
#[test]
fn a_reason_or_a_name_holding_a_table_mark_still_reads_back() {
    let mut sweep = sweep_of(&[0.5]);
    for (bank, because) in [
        ("A|B.syx", "voice 2: option | value not understood"),
        ("C\\D.syx", "one line\nand another\r\nand a third"),
    ] {
        sweep.refusals.push(Refusal {
            bank: bank.to_owned(),
            voice: Some(voice_numbered(2)),
            because: because.to_owned(),
        });
    }
    let written = report_of(&sweep);
    let read = Figures::read_from(&written, &usual()).expect("the report is a baseline");
    assert_eq!(
        read.unmeasured(),
        Figures::of(&sweep).unmeasured(),
        "each sound is named as it was written"
    );
    assert!(
        written.contains("| A\\|B.syx | 2 | voice 2: option \\| value not understood |")
            && written.contains("| C\\\\D.syx | 2 | one line and another and a third |"),
        "each mark is escaped as Markdown escapes it, and each line break is a space:\n{written}"
    );
}
