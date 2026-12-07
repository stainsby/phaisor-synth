//! Prints the render-time figures: time per block against the time available.
//!
//! Run by hand, in a release build, because a debug build measures the debug build's overhead
//! rather than the instrument:
//!
//! ```text
//! cargo run --release -p phaisor-tooling --bin benchmark
//! ```
//!
//! Every figure printed is labelled projected unless `--measured` is given, which the person
//! running it gives only on the machine the instrument is played on: nothing here can tell which
//! machine that is. No polyphony may be promised from projected figures.
//!
//! It reads the host name, processor model and kernel version from `/etc/hostname`,
//! `/proc/cpuinfo` and `/proc/sys/kernel/osrelease`, and reports any it cannot read as "unknown".
//!
//! It carries no `implements:` marker: it is an entry point that runs `CAP.TOOLING.BENCHMARK`,
//! which is marked where it is implemented, in `crates/tooling/src/benchmark.rs`.

use std::num::NonZeroUsize;
use std::process::ExitCode;

use phaisor_engine::op::Moment;
use phaisor_engine::render::{Quality, SampleRate};
use phaisor_tooling::DEVICE_BLOCK;
use phaisor_tooling::benchmark::{Benchmark, Machine, Sound, Standing};
use phaisor_tooling::command_line::{CommandLine, Failure, Program};

const PROGRAM: Program = Program {
    usage: "\
usage: benchmark [--runs=<count>] [--measured]

Times the renderer and prints the figures as Markdown: the time to render a block against the
time the block lasts, for chords of several sizes at every oversampling setting, then what the
interface, feedback and a pitch envelope per operator cost, what spreading the notes across cores
is worth, and a struck sound well after the strike. Run it in a release build.

  --runs=<count>  how many times each figure is timed; the fastest is reported, or for the
                  interface the slowest. At least 1; 200 where not given.
  --measured      label the figures measured. Give it only on the machine the instrument is
                  played on; without it every figure is labelled projected.",
    values: &["runs"],
    switches: &["measured"],
};

/// The sample rate every figure is taken at, in Hz.
const RATE: f64 = 48_000.0;

/// How many times each figure is timed where `--runs` is not given.
const RUNS: NonZeroUsize = NonZeroUsize::new(200).expect("200 is not zero");

/// How far into a struck sound its block is taken, in seconds. The report's prose says two.
const STRUCK_AT: f64 = 2.0;

fn main() -> ExitCode {
    PROGRAM.run(run)
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    line.at_most(0)?;
    // Every figure is taken at the block the instrument requests from an audio device.
    let benchmark = Benchmark {
        block: DEVICE_BLOCK,
        rate: SampleRate::new(RATE).ok_or("the benchmark's sample rate is not a rate")?,
        runs: line.value_or("runs", RUNS)?,
        standing: if line.switch("measured") {
            Standing::Measured
        } else {
            Standing::Projected
        },
    };
    let struck_at = Moment::new(STRUCK_AT).ok_or("the struck sound's moment is not a moment")?;
    let cores = std::thread::available_parallelism().unwrap_or(NonZeroUsize::MIN);

    heading(&benchmark, &Machine::here());
    blocks(&benchmark);
    interface(&benchmark);
    feedback(&benchmark);
    pitch_envelopes(&benchmark);
    spread(&benchmark, cores);
    struck(&benchmark, struck_at);
    closing();
    Ok(())
}

/// The title, the machine, the conditions, and the figures' standing.
fn heading(benchmark: &Benchmark, machine: &Machine) {
    println!("# Render time per block\n");
    println!("Machine: {}", machine.host);
    println!("Processor: {}", machine.processor);
    println!("Kernel: {}", machine.kernel);
    println!(
        "Block: {} samples at {RATE} a second, so one block lasts {:.2} ms",
        benchmark.block,
        benchmark.block_lasts() * 1e3
    );
    println!(
        "Fastest of {} runs is reported: other work on the machine can only slow a run down, so \
         the fastest is the nearest to what the work itself costs.\n",
        benchmark.runs
    );
    let standing = match benchmark.standing {
        Standing::Projected => {
            "**Every figure below is PROJECTED**, not measured on the machine the instrument is \
             played on."
        }
        Standing::Measured => {
            "**Every figure below is MEASURED** on the machine named above, the one the instrument \
             is played on."
        }
    };
    println!("{standing}\n");
}

/// Every sound at every setting, for chords of one to sixteen notes, one note after another on
/// one core.
fn blocks(benchmark: &Benchmark) {
    println!(
        "**Three sounds are timed, and the third is the one to read for what playing costs.** It \
         is what an imported sound carries: all six operators, feedback, and a four-stage \
         envelope on every operator, which costs 18% of a block on its own. The two-operator \
         sound is the floor of what a note costs, and the six-operator sound with flat envelopes, \
         beside the third, shows what the envelopes alone cost.\n"
    );
    println!(
        "| Sound | Notes | Setting | Work per block | Fastest | Of real time | Notes this suggests |"
    );
    println!("|---|---|---|---|---|---|---|");
    let mut chord_at_the_finest = None;
    for sound in [Sound::Cheap, Sound::Full, Sound::Played] {
        for quality in Quality::ALL {
            for notes in [1_usize, 2, 4, 8, 16] {
                let reading = benchmark.time_block(notes, sound, quality);
                println!(
                    "| {} | {} | {:?} | {} | {:.3} ms | {:.1}% | {:.0} |",
                    sound.name(),
                    reading.notes,
                    reading.quality,
                    reading.work_per_block,
                    reading.fastest * 1e3,
                    reading.fraction_of_real_time() * 100.0,
                    reading.notes_this_suggests(),
                );
                if notes == 8 && quality == Quality::Finest && sound == Sound::Played {
                    chord_at_the_finest = Some(reading);
                }
            }
        }
    }

    println!();
    if let Some(reading) = chord_at_the_finest {
        let fraction = reading.fraction_of_real_time();
        println!(
            "**Eight notes of a played six-operator sound at the finest setting takes {:.1}% of \
             the time available.** {}",
            fraction * 100.0,
            if fraction < 1.0 {
                "That fits, on this machine, with room to spare or not as the figure says."
            } else {
                "That does NOT fit: the block takes longer to produce than it lasts, which a \
                 player hears as a stutter."
            }
        );
    }
}

/// What moving a control costs the block, and what laying out a control costs the interface.
fn interface(benchmark: &Benchmark) {
    println!();
    println!("## What the interface costs the sound\n");
    println!("The condition on the interface is that sound production takes priority and the");
    println!("interface must not slow it appreciably. A new tone is delivered before *every*");
    println!("block below — faster than any hand can move a control, so this is the worst it can");
    println!("do.\n");
    println!(
        "| Notes | Setting | Block undisturbed | While a control moves | Extra | Of real time |"
    );
    println!("|---|---|---|---|---|---|");
    for quality in [Quality::Balanced, Quality::Finest] {
        for notes in [1_usize, 8, 16] {
            let cost = benchmark.interface_cost(notes, quality);
            println!(
                "| {notes} | {quality:?} | {:.3} ms | {:.3} ms | {:.2}x | {:.1}% |",
                cost.undisturbed * 1e3,
                cost.while_moving * 1e3,
                cost.extra_while_moving(),
                cost.worst_fraction_of_real_time() * 100.0,
            );
        }
    }
    let one = benchmark.interface_cost(8, Quality::Balanced);
    println!();
    println!(
        "**Working out one control's even layout costs {:.3} ms**, which the interface does once",
        one.laying_out_a_control * 1e3
    );
    println!("per movement, on its own thread. That is the figure that would make a control feel");
    println!("slow under the hand.");
}

/// The same one-note block with feedback off and on.
fn feedback(benchmark: &Benchmark) {
    println!();
    println!("## What feedback costs\n");
    println!("Feedback steps a loop forward on the reference instrument's own grid, at 49,096");
    println!("steps a second whatever rate this instrument is asked at. So it adds a little over");
    println!("one waveform read per output sample and nothing more at a finer setting, which is");
    println!("why the multiplier falls as the setting gets finer. The same one-note block, timed");
    println!("with feedback off and then at 0.5 — the reference's own top setting, where the loop");
    println!("never settles and the sound is densest.\n");
    println!("| Setting | Feedback off | Feedback on | Multiplier |");
    println!("|---|---|---|---|");
    for quality in [Quality::Balanced, Quality::Finest] {
        let cost = benchmark.feedback_cost(quality);
        println!(
            "| {quality:?} | {:.3} ms | {:.3} ms | {:.2}x |",
            cost.off * 1e3,
            cost.on * 1e3,
            cost.multiplier(),
        );
    }
}

/// Eight notes with one pitch envelope shared, two operators' own, and six operators' own.
fn pitch_envelopes(benchmark: &Benchmark) {
    println!();
    println!("## What a pitch envelope per operator costs\n");
    println!("Eight notes of the played six-operator sound, timed with one moving pitch envelope");
    println!("shared by every operator, then with two operators given their own (the other four");
    println!("flat), then with six different moving ones.\n");
    println!("| Setting | One shared | Two own, four flat | Six own | Two own | Six own |");
    println!("|---|---|---|---|---|---|");
    for quality in [Quality::Raw, Quality::Balanced, Quality::Finest] {
        let cost = benchmark.pitch_envelope_cost(quality);
        println!(
            "| {quality:?} | {:.3} ms | {:.3} ms | {:.3} ms | {:.3}x | {:.3}x |",
            cost.shared * 1e3,
            cost.two_own * 1e3,
            cost.six_own * 1e3,
            cost.two_own_against_shared(),
            cost.six_own_against_shared(),
        );
    }
}

/// The played sound on one core against the same block spread across `cores`.
fn spread(benchmark: &Benchmark, cores: NonZeroUsize) {
    println!();
    println!("## What spreading the notes across cores is worth\n");
    println!("Every note is independent of every other, so the notes of one block can be produced");
    println!(
        "at the same time. Both columns produce the same samples, bit for bit: each note goes"
    );
    println!("into its own buffer and the buffers are added in note order. **This machine reports");
    println!("{cores} cores.**\n");
    println!("| Notes | Setting | One core | Spread across {cores} | Speed-up | Of real time |");
    println!("|---|---|---|---|---|---|");
    for quality in [Quality::Raw, Quality::Balanced, Quality::Finest] {
        for notes in [1_usize, 2, 4, 8, 16, 32, 64, 128] {
            let alone = benchmark.time_block(notes, Sound::Played, quality);
            let spread = benchmark.time_block_spread(notes, Sound::Played, quality, cores);
            println!(
                "| {notes} | {quality:?} | {:.3} ms | {:.3} ms | {:.2}x | {:.1}% |",
                alone.fastest * 1e3,
                spread.fastest * 1e3,
                alone.fastest / spread.fastest.max(f64::MIN_POSITIVE),
                spread.fastest / benchmark.block_lasts() * 100.0,
            );
        }
    }
}

/// A block taken well after the strike of a sound whose operators fall silent.
fn struck(benchmark: &Benchmark, at: Moment) {
    println!();
    println!("## A struck sound, well after the strike\n");
    println!("Every other table here renders a block from the note's first moment, where every");
    println!("operator is at the top of its attack and none has fallen silent. **A player holding");
    println!("down a rapid sequence spends almost none of the time there.** These rows take the");
    println!("block two seconds into a struck sound whose operators have fallen to nothing.\n");
    println!("| Notes | Setting | Fastest | Of real time |");
    println!("|---|---|---|---|");
    for quality in [Quality::Balanced, Quality::Finest] {
        for notes in [16_usize, 64, 128] {
            let took = benchmark.time_struck_sound(notes, quality, at);
            println!(
                "| {notes} | {quality:?} | {:.3} ms | {:.1}% |",
                took * 1e3,
                took / benchmark.block_lasts() * 100.0,
            );
        }
    }
}

/// What the figures may and may not be used for.
fn closing() {
    println!();
    println!("**What these figures may and may not be used for.** The work-per-block column is");
    println!("exact and the same on every machine. Everything else is this machine on this day.");
    println!("No number of notes may be promised from figures labelled projected; that needs");
    println!("figures measured on the machine the instrument is played on.");
}
