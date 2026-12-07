//! Finds where the DX7's eight feedback settings sit on this instrument's feedback amount.
//!
//! This instrument's feedback amount runs from 0 to 0.5; the DX7's feedback runs in eight steps.
//! The mapping is measured rather than derived: for each of the DX7's eight settings, a reference
//! render's spectral centroid is measured, then this instrument's amount is swept until its render
//! has the same centroid, and that amount is recorded.
//!
//! It is built so that the Feedback dial's eight marked positions are drawn from measurement
//! rather than spaced evenly. The same method calibrates the modulation amount of one operator on
//! another, with `--modulation`.
//!
//! The reference renders are the reference renderer's, described in `sweep-corpus`: a single
//! carrier at middle C, held, at each feedback step in turn.
//!
//! ```text
//! calibrate-feedback <reference-0.wav> <reference-1.wav> ... <reference-7.wav>
//! calibrate-feedback --modulation <reference.wav>...
//! ```
//!
//! implements: CAP.TOOLING.REFERENCE.COMPARE
//! uses: CAP.ENGINE.RENDER.BLOCK
//! uses: CAP.ENGINE.WAVE.PREPARE
//! uses: CAP.TOOLING.ANALYSIS.SPECTRUM

use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use phaisor_engine::graph::{Algorithm, OPERATORS, Operator as Which};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{AmpModSensitivity, ControlDepth, Lfo};
use phaisor_engine::op::{
    Envelope, FrequencyRatio, Key, LevelScaling, ModulationIndex, Tuning, Velocity,
    VelocitySensitivity,
};
use phaisor_engine::render::{Level, PitchGlide, Quality, Voice, VoiceOperator};
use phaisor_engine::wave::{Controls, MOST_LIKE_A_SINE, Phase, Unit, Waveform, prepare};
use phaisor_io::notes::frequency_of;
use phaisor_tooling::command_line::{CommandLine, Failure, Program, in_full};
use phaisor_tooling::convert::count_to_f64;
use phaisor_tooling::measures::{BODY_FROM, BODY_LENGTH, body};
use phaisor_tooling::sweep::{RATE, read_reference, render_voice, sample_rate};

/// The feedback steps of the DX7, one reference render each.
const FEEDBACK_STEPS: usize = 8;

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: calibrate-feedback <reference-0.wav> ... <reference-7.wav>
       calibrate-feedback --modulation <reference.wav>...

Finds the feedback amount on this instrument whose render has the spectral centroid of the
reference renderer's render at each of the DX7's eight feedback steps, given in order 0 to 7: a
single carrier at middle C, held. Each render is a 32-bit floating-point WAV file at 44,100 Hz.

  --modulation   find instead the modulation amount of one operator on a carrier that matches
                 each render given",
    values: &[],
    switches: &["modulation"],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let paths = line.positionals();
    if line.switch("modulation") {
        line.positional(0, "reference render")?;
        print!("{}", calibrate_modulation(paths)?);
    } else {
        line.positional(FEEDBACK_STEPS - 1, "reference render of step 7")?;
        line.at_most(FEEDBACK_STEPS)?;
        print!("{}", calibrate_feedback(paths)?);
    }
    Ok(())
}

/// A reference render's spectral centroid, naming the file if it cannot be measured.
fn reference_centroid(path: &OsStr) -> Result<f64, String> {
    let path = Path::new(path);
    let samples =
        read_reference(path).map_err(|why| format!("{}: {}", path.display(), in_full(&why)))?;
    centroid(&samples).map_err(|why| format!("{}: {why}", path.display()))
}

/// The entry of `ours`, a sweep of (amount, centroid), whose centroid is nearest `theirs`.
fn nearest(ours: &[(f64, f64)], theirs: f64) -> (f64, f64) {
    ours.iter()
        .copied()
        .min_by(|a, b| (a.1 - theirs).abs().total_cmp(&(b.1 - theirs).abs()))
        .unwrap_or((0.0, 0.0))
}

/// How far apart two centroids are, in octaves, or not a number where either is nothing.
fn octaves_apart(got: f64, theirs: f64) -> f64 {
    if theirs > 0.0 && got > 0.0 {
        (got / theirs).log2()
    } else {
        f64::NAN
    }
}

/// A list of amounts, as the dial's code would hold them.
fn amounts(found: &[f64]) -> String {
    let each: Vec<String> = found.iter().map(|a| format!("{a:.4}")).collect();
    format!("  [{}]", each.join(", "))
}

/// A render's spectral centroid, measured on its body the same way on both sides so that the two
/// are comparable, or why it cannot be measured.
fn centroid(samples: &[f64]) -> Result<f64, String> {
    body(samples, RATE)
        .map(|body| body.centroid())
        .map_err(|why| why.to_string())
}

/// One carrier alone with the given feedback amount.
fn render_at(feedback: f64) -> Vec<f64> {
    render_case(feedback, None)
}

/// A carrier at full level with one modulator at the given modulation amount.
fn render_modulated(amount: f64) -> Vec<f64> {
    render_case(0.0, Some(amount))
}

/// A carrier alone with the given feedback amount, or with one modulator when `modulation` is
/// given. Either way the waveform matches the reference render it is measured against.
fn render_case(feedback: f64, modulation: Option<f64>) -> Vec<f64> {
    let controls = Controls {
        interior: Unit::new(MOST_LIKE_A_SINE[0]).expect("a fixed point is real"),
        shape: [
            Unit::new(MOST_LIKE_A_SINE[1]).expect("a fixed point is real"),
            Unit::new(MOST_LIKE_A_SINE[2]).expect("a fixed point is real"),
            Unit::new(MOST_LIKE_A_SINE[3]).expect("a fixed point is real"),
        ],
    };
    // One prepared waveform per operator, alive for as long as the voice borrows them.
    let shapes: [Waveform; OPERATORS] = std::array::from_fn(|_| prepare(controls));
    // Full level for as long as the key is down, so that nothing the envelope does can be mistaken
    // for what is being measured here.
    let operators: [VoiceOperator<'_>; OPERATORS] = std::array::from_fn(|which| {
        let carrier = which == 0;
        let modulator = which == 1 && modulation.is_some();
        VoiceOperator {
            // At rest: this command measures feedback alone, and any other modulation would
            // change what it reports.
            amp_mod_sensitivity: AmpModSensitivity::NONE,
            shape: &shapes[which],
            tuning: Tuning::from_ratio(FrequencyRatio::ONE),
            start: Phase::new(0.0).expect("zero is within the cycle"),
            amount: ModulationIndex::new(if modulator {
                modulation.unwrap_or(0.0)
            } else {
                0.0
            })
            .expect("an amount from 0 to a calibration's top is a modulation index"),
            feedback: ModulationIndex::new(if carrier { feedback } else { 0.0 })
                .expect("an amount from 0 to a calibration's top is a modulation index"),
            level: Level::new(if carrier { 1.0 } else { 0.0 })
                .expect("a level from nothing to full"),
            // Zero: this measures feedback, and velocity sensitivity would add a second variable to
            // every figure.
            velocity: VelocitySensitivity::NONE,
            level_scaling: LevelScaling::NONE,
            envelope: Envelope::HELD,
        }
    });
    let mut algorithm = Algorithm::empty();
    for which in 1..=6u8 {
        if let Some(op) = Which::new(which) {
            algorithm = algorithm.set_carrier(op, which == 1);
        }
    }
    if modulation.is_some()
        && let (Some(from), Some(to)) = (Which::new(2), Which::new(1))
    {
        algorithm = algorithm
            .connect(from, to)
            .expect("one connection cannot make a loop");
    }
    let voice = Voice {
        own_pitch_envelopes: None,
        // At rest, for the reason given above.
        lfo: Lfo::STILL,
        lfo_control: ControlDepth::NONE,
        lfo_phase_offset: 0.0,
        pitch_envelope: PitchEnvelope::FLAT,
        // No portamento in a measurement.
        glide: PitchGlide::STILL,
        algorithm,
        operators,
        // Middle C, the note every reference render holds.
        pitch: frequency_of(Key::MIDDLE_C),
        velocity: Velocity::MAX,
        released: None,
    };
    render_voice(
        &voice,
        Quality::Fine,
        sample_rate(),
        BODY_FROM + BODY_LENGTH + 1000,
    )
}

/// One calibration: an amount on this instrument swept across its range, and each reference
/// render matched to the amount whose centroid is nearest its own.
struct Calibration {
    /// The top of the amount's range; the sweep runs from 0 to here.
    top: f64,
    /// How many steps the sweep takes across the range.
    steps: usize,
    /// This instrument's render at one amount.
    render: fn(f64) -> Vec<f64>,
    /// The heading of the table's first column, which names each reference render.
    column: &'static str,
    /// The first column's entry for the reference render at this place in the list and path.
    label: fn(usize, &OsStr) -> String,
}

impl Calibration {
    /// The table of matches, and the amount matched to each reference render, in order.
    fn run(&self, paths: &[OsString]) -> Result<(String, Vec<f64>), String> {
        // Sweep this instrument's amount once and record each amount's centroid, so that the search
        // below is a lookup rather than a render per reference.
        let ours = (0..=self.steps)
            .map(|step| {
                let amount = self.top * count_to_f64(step) / count_to_f64(self.steps);
                centroid(&(self.render)(amount))
                    .map(|found| (amount, found))
                    .map_err(|why| format!("this instrument's render at {amount}: {why}"))
            })
            .collect::<Result<Vec<_>, _>>()?;

        let mut out = String::new();
        let _ = writeln!(
            out,
            "| {} | Its brightness | Closest amount here | Brightness there | Gap |",
            self.column
        );
        out.push_str("|---|---|---|---|---|\n");
        let mut found = Vec::new();
        for (place, path) in paths.iter().enumerate() {
            let theirs = reference_centroid(path)?;
            let (amount, got) = nearest(&ours, theirs);
            let gap = octaves_apart(got, theirs);
            let _ = writeln!(
                out,
                "| {} | {theirs:.1} Hz | {amount:.4} | {got:.1} Hz | {gap:+.2} octaves |",
                (self.label)(place, path)
            );
            found.push(amount);
        }
        Ok((out, found))
    }
}

/// The feedback calibration: for each of the DX7's eight steps, this instrument's nearest amount.
fn calibrate_feedback(paths: &[OsString]) -> Result<String, String> {
    let (mut out, mapping) = Calibration {
        top: 0.5,
        steps: 200,
        render: render_at,
        column: "Reference step",
        label: |step, _| step.to_string(),
    }
    .run(paths)?;
    out.push_str("\nThe eight amounts, for the dial's marked positions:\n");
    out.push_str(&amounts(&mapping));
    out.push_str(
        "\n\n**Where this stops working, stated rather than hidden.** The reference instrument's \
         top steps are far brighter than anything this instrument's control reaches, because \
         solving for a self-consistent value has one answer only while the feedback amount times \
         the waveform's steepest slope stays below one. Where the closest amount found is the top \
         of the range and the gap is large, the honest reading is that this instrument does not go \
         there yet.\n",
    );
    Ok(out)
}

/// The same measurement, for one operator modulating another rather than itself.
///
/// The DX7's output level runs 0 to 99 and is not linear; this instrument's modulation amount is
/// a phase deviation in cycles. Nothing defines the mapping, so it is measured: sweep the amount
/// and find the one whose centroid matches the reference render.
fn calibrate_modulation(paths: &[OsString]) -> Result<String, String> {
    let (mut out, found) = Calibration {
        top: 8.0,
        steps: 400,
        render: render_modulated,
        column: "Reference rendering",
        label: |_, path| {
            Path::new(path)
                .file_name()
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned()
        },
    }
    .run(paths)?;
    out.push('\n');
    out.push_str(&amounts(&found));
    out.push('\n');
    Ok(out)
}
