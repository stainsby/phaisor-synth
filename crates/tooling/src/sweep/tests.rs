//! Tests for `CAP.TOOLING.REFERENCE.SWEEP`: the ranking, the distributions, and the one render
//! path every program uses.

use phaisor_engine::op::{Key, Moment, Span};
use phaisor_patch::Patch;

use super::{Aspect, Reading, Refusal, Sweep, Timing, at_share};
use crate::bank::Voice;
use crate::bank::tests::{dx7_voice, voice_numbered};
use crate::command_line::Program;
use crate::convert::count_to_f64;
use crate::level::{amplitude_db, peak, rms};

/// A moment `seconds` after note-on.
fn at(seconds: f64) -> Moment {
    Moment::new(seconds).expect("a time after note-on")
}

/// The MIDI key numbered `note`.
fn key(note: u8) -> Key {
    Key::new(note).expect("a MIDI key")
}

/// Half a second of `note` of `patch`, released at 0.3 s, rendered the standard way.
fn rendered(patch: &Patch, note: u8) -> Vec<f64> {
    super::render_ours(
        patch,
        key(note),
        Span::new(0.5).expect("half a second"),
        at(0.3),
    )
}

/// One reading of a sound at a note, at a given timbre distance and no envelope distance, named
/// `bank` and `number`.
///
/// `number` counts from 1 through a library of banks named after `bank`: sounds 1 to 32 are the
/// voices of `bank`, and each further 32 the voices of one more bank, `bank` followed by its place,
/// so that a test can measure more sounds than one bank holds.
pub(super) fn reading(bank: &str, number: usize, note: u8, tone_db: f64) -> Reading {
    let (later, voice) = ((number - 1) / 32, (number - 1) % 32 + 1);
    Reading {
        bank: if later == 0 {
            bank.to_owned()
        } else {
            format!("{bank}{}", later + 1)
        },
        voice: voice_numbered(voice),
        name: format!("{bank} {number}"),
        note: key(note),
        tone_db,
        shape_db: 0.0,
    }
}

/// A patch is ranked by its worst note, not by the average of its notes.
///
/// This is the property the whole sweep rests on. Averaging a patch's notes would hide a fault that
/// appears only at one end of the keyboard, as a keyboard level scaling fault does. A patch that is
/// right at middle C and badly wrong two octaves up is a broken patch.
#[test]
fn a_sound_is_ranked_by_its_worst_note() {
    let sweep = Sweep {
        readings: vec![
            // Steadily mediocre at every note.
            reading("A", 1, 36, 6.0),
            reading("A", 1, 60, 6.0),
            reading("A", 1, 84, 6.0),
            // Close everywhere except at the top, where it is far off. Its average is lower than
            // the patch above; its worst note is far higher, and that is what must decide.
            reading("A", 2, 36, 0.1),
            reading("A", 2, 60, 0.1),
            reading("A", 2, 84, 30.0),
        ],
        ..Sweep::default()
    };

    let worst = sweep.worst_sounds(2);
    assert_eq!(worst.len(), 2, "two distinct sounds should be reported");
    assert_eq!(
        worst[0].voice,
        voice_numbered(2),
        "the sound with the worst single note comes first"
    );
    assert!(
        (worst[0].tone_db - 30.0).abs() < 1e-9,
        "the figure reported must be the worst note's, and was {}",
        worst[0].tone_db
    );
    assert_eq!(
        worst[0].note,
        key(84),
        "and it must name which note that was"
    );
    assert_eq!(worst[1].voice, voice_numbered(1));
}

/// A patch appears once in the ranking however many notes it was measured at.
#[test]
fn each_sound_is_named_once() {
    let readings = (1..=3)
        .flat_map(|voice| {
            [36, 60, 84].map(move |note| reading("A", voice, note, count_to_f64(voice)))
        })
        .collect();
    let sweep = Sweep {
        readings,
        ..Sweep::default()
    };
    assert_eq!(
        sweep.worst_sounds(10).len(),
        3,
        "three sounds measured at three notes are three sounds, not nine"
    );
}

/// The distribution comes back sorted, a quantile reads off it, and an empty one has none.
#[test]
fn a_share_of_the_distribution_reads_off_it() {
    let sweep = Sweep {
        readings: (1..=101)
            .map(|number| reading("A", number, 60, count_to_f64(number - 1)))
            .collect(),
        ..Sweep::default()
    };
    let sorted = sweep.distribution(Aspect::Tone);
    assert_eq!(sorted.len(), 101);
    assert!(
        sorted.windows(2).all(|pair| pair[0] <= pair[1]),
        "the distribution must come back sorted"
    );
    assert_eq!(at_share(&sorted, 0.50), Some(50.0), "the median");
    assert_eq!(at_share(&sorted, 0.90), Some(90.0));
    assert_eq!(at_share(&sorted, 1.00), Some(100.0), "the worst");
    assert_eq!(
        at_share(&[], 0.5),
        None,
        "an empty sweep has no median rather than a made-up one"
    );
}

/// A share whose place falls between two values reads the nearer of them: not always the lower,
/// not always the higher, and not a value interpolated between them. A place halfway reads the
/// higher.
#[test]
fn a_share_between_two_values_reads_the_nearer() {
    let ten: Vec<f64> = (0..10).map(count_to_f64).collect();
    assert_eq!(at_share(&ten, 0.25), Some(2.0), "the place 2.25");
    assert_eq!(at_share(&ten, 0.30), Some(3.0), "the place 2.7");
    assert_eq!(at_share(&ten, 0.50), Some(5.0), "the place 4.5");
}

/// The number of readings at or below a bound is counted, not estimated.
#[test]
fn what_falls_within_a_bound_is_counted() {
    let sweep = Sweep {
        readings: vec![
            reading("A", 1, 60, 0.5),
            reading("A", 2, 60, 1.0),
            reading("A", 3, 60, 1.5),
            reading("A", 4, 60, 40.0),
        ],
        ..Sweep::default()
    };
    assert_eq!(sweep.within(Aspect::Tone, 1.0), 2, "at or below, not below");
    assert_eq!(sweep.within(Aspect::Tone, 2.0), 3);
    assert_eq!(sweep.within(Aspect::Tone, 100.0), 4);
}

/// A sweep that measured nothing says so rather than dividing by zero.
#[test]
fn a_sweep_that_measured_nothing_says_so() {
    let sweep = Sweep {
        readings: Vec::new(),
        refusals: vec![Refusal {
            bank: "A".to_owned(),
            voice: Some(voice_numbered(1)),
            because: "it is not a bank".to_owned(),
        }],
        ..Sweep::default()
    };
    assert!(sweep.distribution(Aspect::Tone).is_empty());
    assert_eq!(sweep.within(Aspect::Tone, 10.0), 0);
    assert!(sweep.worst_sounds(5).is_empty());
    assert_eq!(sweep.refusals.len(), 1);
}

/// The jobs a stand-in measurement has in hand, for telling whether a sweep measures several at
/// once.
#[derive(Default)]
struct Company {
    /// The count, under a lock.
    in_hand: std::sync::Mutex<InHand>,
    /// Told each time a job is taken in hand.
    arrived: std::sync::Condvar,
}

/// See [`Company`].
#[derive(Default)]
struct InHand {
    /// How many jobs are in hand now.
    now: usize,
    /// The most there ever were at once.
    most: usize,
    /// Whether a job has yet waited for a second.
    waited: bool,
}

impl Company {
    /// A job taken in hand. The first holds on until a second is in hand, for up to ten seconds.
    ///
    /// Waiting blocks its thread, so even on one processor another thread runs and takes the next
    /// job, if the sweep started one. A loop that measured one job at a time never sends a second,
    /// and the wait ends at the timeout with one job in hand. Only the first waits, so that such a
    /// loop fails in seconds rather than in minutes.
    fn arrive(&self) {
        let mut hand = self.in_hand.lock().expect("not poisoned");
        hand.now += 1;
        hand.most = hand.most.max(hand.now);
        self.arrived.notify_all();
        if !hand.waited {
            hand.waited = true;
            let _held = self
                .arrived
                .wait_timeout_while(hand, std::time::Duration::from_secs(10), |hand| {
                    hand.now < 2
                })
                .expect("not poisoned");
        }
    }

    /// A job put down.
    fn leave(&self) {
        self.in_hand.lock().expect("not poisoned").now -= 1;
    }

    /// The most jobs there ever were in hand at once.
    fn most(self) -> usize {
        self.in_hand.into_inner().expect("not poisoned").most
    }
}

/// Every job is either measured or refused with its reason, and both come back in the order of the
/// jobs, however many threads ran them and in whatever order they finished.
///
/// The order is what makes two sweeps of the same library comparable line by line, and the reason
/// is what makes a refusal something a reader can act on rather than a count.
#[test]
fn every_job_is_measured_or_refused_with_its_reason_in_order() {
    use std::num::NonZeroUsize;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::{Job, MeasureError, jobs, measure_all};
    use crate::character::CharacterError;

    let banks = [
        std::path::PathBuf::from("library/A.syx"),
        std::path::PathBuf::from("library/B.syx"),
    ];
    let work = jobs(&banks, &[key(36), key(84)]);
    assert_eq!(
        work.len(),
        2 * 32 * 2,
        "every voice of every bank at every note"
    );
    assert_eq!(
        (
            work[1].voice.get(),
            work[1].note.get(),
            work[64].bank_name()
        ),
        (1, 84, "B.syx".to_owned()),
        "a bank's voices in order, each at every note, then the next bank"
    );

    let progress = AtomicUsize::new(0);
    let company = Company::default();
    // Which threads wrote to each render file.
    let scratches = std::sync::Mutex::new(std::collections::BTreeMap::<_, Vec<_>>::new());
    // Odd voices are refused, as a silent reference is; even voices measure as their place.
    let measure = |job: &Job, scratch: &std::path::Path| {
        company.arrive();
        let mut scratches = scratches.lock().expect("not poisoned");
        let users = scratches.entry(scratch.to_path_buf()).or_default();
        let this = std::thread::current().id();
        if !users.contains(&this) {
            users.push(this);
        }
        drop(scratches);
        // Later jobs finish sooner, so that the threads finish out of order.
        std::thread::sleep(std::time::Duration::from_micros(
            200 - u64::from(job.note.get())
                - u64::try_from(job.voice.get()).expect("a voice number"),
        ));
        company.leave();
        if job.voice.get() % 2 == 1 {
            Err(MeasureError::from(CharacterError::SilentReference).into())
        } else {
            Ok((job.bank_name(), job.voice.get(), job.note))
        }
    };
    let threads = NonZeroUsize::new(5).expect("five is not zero");
    let (measured, refused) = measure_all(&work, threads, measure, |done| {
        progress.fetch_max(done, Ordering::Relaxed);
    });

    let expected: Vec<(String, usize, Key)> = work
        .iter()
        .filter(|job| job.voice.get() % 2 == 0)
        .map(|job| (job.bank_name(), job.voice.get(), job.note))
        .collect();
    assert_eq!(
        measured, expected,
        "what was measured, in the order of the jobs"
    );
    let named: Vec<(String, Option<Voice>)> = refused
        .iter()
        .map(|refusal| (refusal.bank.clone(), refusal.voice))
        .collect();
    let expected: Vec<(String, Option<Voice>)> = work
        .iter()
        .filter(|job| job.voice.get() % 2 == 1)
        .map(|job| (job.bank_name(), Some(job.voice)))
        .collect();
    assert_eq!(
        named, expected,
        "what was refused, in the order of the jobs"
    );
    assert!(
        refused
            .iter()
            .all(|refusal| refusal.because == CharacterError::SilentReference.to_string()),
        "each refusal carries its reason: {:?}",
        refused[0]
    );
    assert_eq!(
        progress.load(Ordering::Relaxed),
        work.len(),
        "progress counts every job once"
    );
    let scratches = scratches.into_inner().expect("not poisoned");
    assert!(
        scratches.len() <= threads.get() && scratches.values().all(|users| users.len() == 1),
        "each thread has a render file of its own: {scratches:?}"
    );
    let most_at_once = company.most();
    assert!(
        most_at_once >= 2,
        "the jobs are measured several at a time, not one after another: at most {most_at_once} \
         at once"
    );
    println!("at most {most_at_once} of {threads} jobs measured at once");
}

/// A folder that cannot be read is named as a refusal, never passed over as an empty one, so that
/// a library partly unreadable is not reported as a smaller library.
///
/// The unreadable folder inside a library is one at mode 000, which root can read; run as root,
/// the test stops where the mode is set, saying that the tests must be run as an ordinary user.
#[test]
fn a_folder_that_cannot_be_read_is_named_not_skipped() {
    let folder = phaisor_test_support::Scratch::new("sweep-unreadable-folder");
    let missing = folder.join("not here");
    let none = super::banks_under(&missing).expect_err("there is no bank to sweep");
    assert_eq!(
        none.to_string(),
        format!(
            "{0}: no bank files here; {0}: there is nothing at this path",
            missing.display()
        ),
        "a library with no banks says so, naming what could not be read"
    );
    let refused = none.unreadable;
    assert_eq!(refused.len(), 1, "the folder is named: {refused:?}");
    assert_eq!(refused[0].bank, missing.display().to_string());
    assert_eq!(
        refused[0].voice, None,
        "it is the whole folder that is refused"
    );
    assert_eq!(
        refused[0].because, "there is nothing at this path",
        "with why"
    );

    // The same inside a library, beside a folder that can be read. The locked folder is unlocked
    // before anything is asserted, so that a failure leaves a library that can be removed.
    #[cfg(unix)]
    {
        use phaisor_test_support::permissions::set_mode;
        let library = folder.join("library");
        let (open, locked) = (library.join("open"), library.join("locked"));
        for each in [&open, &locked] {
            std::fs::create_dir_all(each).expect("a folder can be made");
        }
        std::fs::write(open.join("ROM1A.syx"), [0_u8; 4]).expect("a bank can be written");
        set_mode(&locked, 0o000);
        let found = super::banks_under(&library);
        set_mode(&locked, 0o755);
        let (banks, refused) = found.expect("the open folder holds a bank");
        assert_eq!(banks, vec![open.join("ROM1A.syx")]);
        assert_eq!(
            refused.iter().map(|r| r.bank.clone()).collect::<Vec<_>>(),
            vec![locked.display().to_string()],
            "the locked folder is named"
        );
        assert!(
            refused[0]
                .because
                .starts_with("this directory cannot be read: "),
            "with why: {}",
            refused[0].because
        );
    }
}

/// A pair of renders `character` refuses to compare is refused by the sweep with that reason, never
/// read as a figure.
///
/// A silent reference has nothing to compare this instrument's render with, and any figure for it
/// would be arithmetic: 0 dB, a perfect match. This is the one place the sweep takes a comparison's
/// result, so it is where a refusal could be lost.
#[test]
fn a_comparison_character_refuses_is_refused_by_the_sweep() {
    use super::MeasureError;
    use crate::character::CharacterError;

    let silent = vec![0.0; 22_050];
    let job = super::Job {
        bank: std::path::PathBuf::from("bank.syx"),
        voice: crate::bank::Voice::new(1).expect("voice 1"),
        note: Key::MIDDLE_C,
    };
    let refused = super::measure(&job, &crate::bank::tests::a_bank(), &silent, at(0.25))
        .expect_err("a silent reference gives no reading");
    assert!(
        matches!(
            refused,
            MeasureError::Character(CharacterError::SilentReference)
        ),
        "{refused:?}"
    );
}

/// A reference renderer that succeeds without writing a render is refused, and the line a report
/// gives it carries each cause once, down to the I/O error.
#[test]
fn a_renderer_that_writes_nothing_is_refused_with_its_cause() {
    let folder = phaisor_test_support::Scratch::new("sweep-writes-nothing");
    let scratch = folder.join("render.wav");
    // `true` takes any arguments, writes nothing and exits with success.
    let refused = super::render_reference(
        std::path::Path::new("true"),
        std::path::Path::new("bank.syx"),
        crate::bank::Voice::new(1).expect("voice 1"),
        Key::MIDDLE_C,
        super::Timing::new(1.0, 2.0).expect("a release within the render"),
        &scratch,
    )
    .expect_err("there is no render to read");
    assert!(
        matches!(refused, super::RenderError::Render(_)),
        "{refused:?}"
    );
    let cause = std::fs::read(&scratch).expect_err("nothing was written");
    assert_eq!(
        crate::command_line::in_full(&refused),
        format!("the reference render: it cannot be read: {cause}")
    );
}

/// A reference renderer that fails without a word is refused with its exit status, and says that
/// it said nothing, rather than giving a reason that ends at a colon.
#[cfg(unix)]
#[test]
fn a_renderer_that_fails_silently_is_refused_with_its_exit_status() {
    let folder = phaisor_test_support::Scratch::new("sweep-fails-silently");
    // `false` takes any arguments, writes nothing, says nothing and exits with status 1.
    let refused = super::render_reference(
        std::path::Path::new("false"),
        std::path::Path::new("bank.syx"),
        crate::bank::Voice::new(1).expect("voice 1"),
        Key::MIDDLE_C,
        super::Timing::new(1.0, 2.0).expect("a release within the render"),
        &folder.join("render.wav"),
    )
    .expect_err("a renderer that fails renders nothing");
    assert_eq!(
        crate::command_line::in_full(&refused),
        "the reference renderer refused it (exit status: 1) and said nothing"
    );
}

/// No more threads are started than there are jobs, and no fewer than asked for where there are
/// enough: a thread with no job costs the system a thread it may refuse to start.
#[test]
fn no_more_threads_are_started_than_there_are_jobs() {
    let eight = std::num::NonZeroUsize::new(8).expect("eight is not zero");
    assert_eq!(super::workers(eight, 3), 3);
    assert_eq!(super::workers(eight, 0), 0);
    assert_eq!(super::workers(eight, 3936), 8);
}

/// A render length on a command line is refused, naming `--total`, where it lasts no time or longer
/// than [`Timing::LONGEST`]; one as long as that is read.
///
/// Unbounded, a mistyped length such as `1e15` would be read, and would fail only when the first
/// render asked for that many samples.
#[test]
fn a_render_length_past_the_longest_is_refused_when_it_is_read() {
    const PROGRAM: Program = Program {
        usage: "timed [--held=1.0] [--total=2.0]",
        values: &["held", "total"],
        switches: &[],
    };
    let read = |total: &str| {
        let line = PROGRAM
            .parse([format!("--total={total}")])
            .expect("the command line fits the program");
        Timing::read(&line, 1.0, 2.0)
    };
    assert!(
        read(&Timing::LONGEST.to_string()).is_ok(),
        "a render as long as the longest is read"
    );
    for total in ["600.5", "1e15", "0"] {
        let said = read(total)
            .expect_err("a render past the longest, or of no length, is refused")
            .to_string();
        assert!(
            said.starts_with("--total=") && said.contains("at most 600 s"),
            "the refusal names the option and the bound: {said}"
        );
    }
}

// ---------------------------------------------------------------------------
// The single render path: every setting a patch carries reaches the audio.
//
// Every command that renders an imported patch goes through one function, so that a setting the
// engine adds, such as transpose or keyboard level scaling, cannot reach some renders and not
// others.
// ---------------------------------------------------------------------------
/// A plainly audible patch: DX7 algorithm 1, with carriers 1 and 3, all six operators present at
/// the settings `OperatorSetting::unused` gives, and nothing set that these tests do not set
/// themselves.
fn plain_patch() -> phaisor_patch::Patch {
    phaisor_patch::Patch {
        envelopes_linked: false,
        keyboard_scaling_linked: false,
        own_pitch_envelopes: None,
        algorithm: phaisor_engine::graph::classic(1).expect("algorithm 1 is a real one"),
        operators: std::array::from_fn(|_| phaisor_patch::OperatorSetting::unused()),
        lfo: phaisor_engine::lfo::Lfo::STILL,
        pitch_envelope: phaisor_engine::lfo::pitch_envelope::PitchEnvelope::FLAT,
        present: [true; phaisor_engine::graph::OPERATORS],
        transpose: phaisor_patch::Transpose::NONE,
        osc_key_sync: true,
    }
}

/// A patch transposed an octave down is rendered an octave down.
///
/// Asserted without a pitch detector, and therefore exactly: transposing the patch down twelve
/// semitones and playing the note twelve semitones lower are the same thing, so the two renders
/// must agree sample for sample. A render that ignores transpose fails this on the first sample
/// that is not silence.
#[test]
fn a_whole_sound_shift_reaches_the_rendering() {
    let mut shifted = plain_patch();
    shifted.transpose =
        phaisor_patch::Transpose::new(-12).expect("an octave down is within the range");

    let by_the_shift = rendered(&shifted, 60);
    let by_the_note = rendered(&plain_patch(), 48);

    assert_eq!(by_the_shift.len(), by_the_note.len());
    let furthest = by_the_shift
        .iter()
        .zip(&by_the_note)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        furthest < 1e-12,
        "a sound shifted down an octave must render exactly as the same sound played an octave \
         lower, and the two differ by {furthest}"
    );

    // Transpose is not silently a no-op: the same note with and without it must differ.
    let unshifted = rendered(&plain_patch(), 60);
    let moved = by_the_shift
        .iter()
        .zip(&unshifted)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        moved > 1e-6,
        "the shift must change what is heard, and it changed nothing"
    );
}

/// Keyboard level scaling reaches the render: a note two octaves above the break point, with right
/// depth 99, peaks below 0.95 of the same note unscaled.
///
/// Any listening material that asks the listener to compare a patch's high notes with its low ones
/// depends on it.
#[test]
fn keyboard_level_scaling_reaches_the_rendering() {
    use phaisor_engine::op::{Curve, Key, LevelScaling, ScalingDepth};

    let mut scaled = plain_patch();
    for operator in &mut scaled.operators {
        operator.level_scaling = LevelScaling {
            break_point: Key::MIDDLE_C,
            left: ScalingDepth::NONE,
            right: ScalingDepth::new(99).expect("99 is a real depth"),
            left_curve: Curve::NegativeLinear,
            right_curve: Curve::NegativeLinear,
            headroom: 0,
        };
    }

    // Two octaves above the break point, where a depth of 99 has its full effect.
    let with = rendered(&scaled, 84);
    let without = rendered(&plain_patch(), 84);

    let peak_with = peak(&with);
    let peak_without = peak(&without);
    assert!(
        peak_with < peak_without * 0.95,
        "scaling the operators down above the break point must make the note quieter up there: \
         {peak_with} against {peak_without}"
    );
}

/// Every program in this crate that renders an imported patch does so through `render_ours_how`:
/// the instrument's own conversion, `Sound::of`, played by its own player.
///
/// The two behaviour tests above pass while a second route in a program gets a setting wrong; this
/// test fails on such a route, reading the crate's source. It fails a file other than `sweep.rs`,
/// which holds the one route, that calls `Sound::of`, so that no program converts a patch and plays
/// it a way of its own. And it fails a file that builds the audio crate's `Sound` or the engine's
/// `Voice` by hand from a patch's settings, which is what a copy of the conversion is, or builds
/// either by hand beside its call of `Sound::of`.
///
/// A file reads a patch if it reads a setting of one named `patch` or names the type `Patch`, as a
/// file that takes a patch apart field by field, the way `Sound::of` does, must. A voice built from
/// no patch is not a copy. `calibrate-feedback` builds one, at a stated pitch, to measure what
/// feedback alone does; it reads no patch and is not caught, which is a distinction in what the
/// file does rather than an exception granted to its name.
///
/// The check reads text, not types, and two copies are not seen: one that reads a patch under
/// another name and never names its type, and one that builds no literal but makes a `Sound` some
/// other way, such as `Sound::default()`, and then sets its fields one at a time from the patch.
#[test]
fn only_one_place_turns_an_imported_sound_into_audio() {
    // Built rather than written, so that this file does not match its own check.
    let converts = format!("Sound::{}(", "of");

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut converting = Vec::new();
    let mut by_hand = Vec::new();
    let sources = phaisor_test_support::files_under(&root, |path| {
        path.extension().is_some_and(|kind| kind == "rs")
    });
    for path in sources {
        let body = std::fs::read_to_string(&path).expect("a readable source file");
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let converts_here = body.contains(&converts);
        let built: Vec<&str> = ["Sound", "Voice"]
            .into_iter()
            .filter(|kind| builds(&body, kind))
            .collect();
        if !built.is_empty() && (converts_here || reads_a_patch(&body)) {
            by_hand.push(format!("{name} builds {}", built.join(" and ")));
        }
        if converts_here {
            converting.push(name);
        }
    }
    converting.sort();
    by_hand.sort();
    assert_eq!(
        converting,
        ["sweep.rs"],
        "every program that renders an imported sound must call `sweep::render_ours_how`, so that \
         a setting added to the instrument cannot reach some of them and not others; these convert \
         a patch themselves"
    );
    assert!(
        by_hand.is_empty(),
        "what is played is built from a patch by `Sound::of` alone; these build it by hand: \
         {by_hand:?}"
    );
}

/// Whether `source` builds a `kind` as a struct literal, read from the text as rustfmt lays it out:
/// the name standing alone, not the end of a longer one such as `BankVoice`; the brace followed by
/// a space or a line end, as a struct literal's is, where a format placeholder's, such as `{}` or
/// `{voice}`, is not; and the name, with any path before it, following an operator, a bracket or
/// `return`, where a value stands, rather than a keyword such as `impl`, `for` or `let`, or the
/// arrow before a return type.
fn builds(source: &str, kind: &str) -> bool {
    let named = |c: char| c.is_alphanumeric() || c == '_';
    let opening = format!("{kind} {{");
    source.match_indices(&opening).any(|(at, _)| {
        let before = &source[..at];
        if before.ends_with(named) {
            return false;
        }
        let before = if before.ends_with("::") {
            before.trim_end_matches(|c| named(c) || c == ':')
        } else {
            before
        }
        .trim_end();
        let word = &before[before.trim_end_matches(named).len()..];
        let where_a_value_stands = matches!(word, "" | "return") && !before.ends_with("->");
        let opens_a_body = source[at + opening.len()..].starts_with(char::is_whitespace);
        where_a_value_stands && opens_a_body
    })
}

/// Whether `source` reads a patch: it reads a setting of a patch named `patch`, the name followed
/// by a dot and a field or method, which a sentence ending in the word is not; or it names the type
/// `Patch`, standing alone rather than as part of a longer name such as `NamedPatch`, which a file
/// that takes a patch apart must.
fn reads_a_patch(source: &str) -> bool {
    let named = |c: char| c.is_alphanumeric() || c == '_';
    let reading = format!("patch{}", ".");
    let reads_a_setting = source.match_indices(&reading).any(|(at, _)| {
        !source[..at].ends_with(named)
            && source[at + reading.len()..]
                .starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
    });
    let the_type = "Patch";
    let names_the_type = source.match_indices(the_type).any(|(at, _)| {
        !source[..at].ends_with(named) && !source[at + the_type.len()..].starts_with(named)
    });
    reads_a_setting || names_the_type
}

/// A DX7 voice as the bank file holds it: sine operators held at full envelope level with no
/// velocity sensitivity, each at a given output level and coarse frequency ratio, listed for
/// operators 1 to 6 in the DX7's numbering.
fn dx7_sound(algorithm: u8, output: [u8; 6], coarse: [u8; 6]) -> phaisor_patch::dx7::Unpacked {
    let operators = std::array::from_fn(|stored| {
        // The file stores operator 6 first.
        let human = 6 - stored;
        dx7_voice::held_operator([99, 99, 99, 60], output[human - 1], coarse[human - 1])
    });
    dx7_voice::voice(algorithm, 0, operators, *b"CARRIERS  ")
}

/// An imported DX7 voice plays its carriers summed, as the DX7 does, until their Levels total more
/// than one carrier at full Level, the top of the Level dial.
///
/// The DX7 sums its carriers without scaling, so a carrier is as loud in an algorithm with six
/// carriers as in one where it is the only carrier. Two carriers at output levels 99 and 91, full
/// and half the DX7's full output, in algorithm 32, total less than the dial's top and must equal
/// exactly the sum of the same two operators each played as the single carrier of algorithm 16. Two
/// at output level 99 total more, and must equal that sum divided by their total over the dial's
/// top.
#[test]
fn an_imported_sound_plays_its_carriers_summed_until_they_pass_one_full_carrier() {
    use phaisor_engine::graph::{Operator, classic};
    use phaisor_engine::render::Level;
    use phaisor_patch::dx7::into_patch;

    let heard = |number: u8| {
        (1..=6)
            .filter(|which| {
                classic(number)
                    .expect("a real algorithm")
                    .is_carrier(Operator::new(*which).expect("one to six"))
            })
            .count()
    };
    assert_eq!(heard(32), 6, "algorithm 32 hears all six");
    assert_eq!(heard(16), 1, "algorithm 16 hears one");

    let alone = |output: u8, coarse: u8| {
        let patch = into_patch(&dx7_sound(
            16,
            [output, 0, 0, 0, 0, 0],
            [coarse, 1, 1, 1, 1, 1],
        ))
        .expect("imports");
        rendered(&patch, 60)
    };
    for (second_output, divided_by_more_than_one) in [(91, false), (99, true)] {
        let together = into_patch(&dx7_sound(
            32,
            [99, second_output, 0, 0, 0, 0],
            [1, 2, 1, 1, 1, 1],
        ))
        .expect("imports");
        let total = together.operators[0].level.get() + together.operators[1].level.get();
        let divisor = (total / Level::LOUDEST.get()).max(1.0);
        println!(
            "outputs 99 and {second_output}: Levels total {total:.4}, divided by {divisor:.4}"
        );
        assert_eq!(
            divisor > 1.0,
            divided_by_more_than_one,
            "the premise: whether the carriers total more than one full carrier"
        );

        let both = rendered(&together, 60);
        let one = alone(99, 1);
        let other = alone(second_output, 2);
        for (what, samples) in [
            ("carrier at 99 alone".to_owned(), &one),
            (format!("carrier at {second_output} alone"), &other),
            (format!("99 and {second_output} in algorithm 32"), &both),
        ] {
            println!(
                "{what}: peak {:.2} dBFS, RMS {:.2} dBFS",
                amplitude_db(peak(samples)),
                amplitude_db(rms(samples))
            );
        }
        assert!(
            peak(&one) > 0.01,
            "the carrier sounded, so this asserts something"
        );
        let worst = both
            .iter()
            .zip(one.iter().zip(&other))
            .map(|(b, (x, y))| (b - (x + y) / divisor).abs())
            .fold(0.0_f64, f64::max);
        // Rounding only: the decimation filter is applied to the sum rather than to each carrier.
        assert!(
            worst <= 1e-12 * peak(&both),
            "outputs 99 and {second_output} together were {worst} away from their sum on their \
             own over {divisor}"
        );
    }
}
