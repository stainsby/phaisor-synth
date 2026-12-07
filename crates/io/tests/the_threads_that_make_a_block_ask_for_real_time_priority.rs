//! Every thread that makes a running stream's blocks asks for real-time priority: each render
//! thread of a player built for the stream as it starts, and the audio thread before it fills its
//! first block. A thread the system refuses is counted and runs on at ordinary priority, every
//! sample unchanged. On ALSA's null output no thread asks.
//!
//! It is its own test binary because it reads the scheduling policy of threads in the process from
//! `/proc/self/task`, and other tests' players and streams would add threads of their own. Its
//! tests run one at a time ([`one_at_a_time`]), because each makes render threads. Linux only,
//! because `/proc` is.
#![cfg(target_os = "linux")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use phaisor_engine::op::Key;
use phaisor_engine::render::SampleRate;
use phaisor_io::audio::{self, Output, outputs};
use phaisor_io::{Deadline, Message, Player, Settings, Sound};
use phaisor_test_support::{every_sound_device_taken_exclusively, is_the_null_output};

const BLOCK: usize = 512;

/// The name `cpal`'s ALSA host gives the audio thread.
const AUDIO_THREAD: &str = "cpal_alsa_out";

/// The name the player gives each render thread, before its number.
const RENDER_THREAD: &str = "render ";

/// Holds this binary's other tests off while one runs, so that no test counts another's threads.
/// A test that failed while holding it leaves nothing behind, since its player and stream are
/// dropped as it unwinds, so the next takes it all the same.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A stream open on `output`, filled by a player built for it, as the running instrument's is, and
/// counting the blocks it has been asked for; and whether `audio::open` gave it a deadline.
fn a_stream_on(output: &Output) -> Option<(audio::Open, Arc<AtomicU64>, bool)> {
    let blocks = Arc::new(AtomicU64::new(0));
    let counting = Arc::clone(&blocks);
    let mut given_a_deadline = false;
    let stream = audio::open(output, |granted, deadline| {
        given_a_deadline = deadline.is_some();
        let sound = Sound::default();
        let settings = Settings {
            quality: sound.quality,
            rate: granted.rate,
            largest_block: granted.largest_block,
        };
        let mut player = Player::for_stream(settings, &sound, &sound, deadline);
        move |left: &mut [f64], _right: &mut [f64], at: u64| {
            player.fill_without_reading_messages(left, at);
            counting.fetch_add(1, Ordering::Relaxed);
            false
        }
    })
    .ok()?;
    Some((stream, blocks, given_a_deadline))
}

/// Whether the stream has been asked for a block within a second: by then its audio thread has
/// made its first turn, and with it any request for priority.
fn has_asked_for_a_block(blocks: &AtomicU64) -> bool {
    let started = Instant::now();
    while blocks.load(Ordering::Relaxed) == 0 {
        if started.elapsed() > Duration::from_secs(1) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}

/// Linux's ordinary scheduling policy, as `/proc/<pid>/task/<tid>/stat` reports it.
const SCHED_OTHER: u32 = 0;

/// The first-in, first-out real-time policy, the one `audio_thread_priority` asks for on Linux.
const SCHED_FIFO: u32 = 1;

/// One thread's scheduling, from its `stat` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scheduling {
    /// The policy, field 41 of `stat` (proc(5)).
    policy: u32,
    /// The real-time priority, field 40; 0 under an ordinary policy.
    priority: u32,
}

/// The scheduling of every thread in this process whose name begins with one of `prefixes`, each
/// labelled with its name and thread id.
fn threads_named(prefixes: &[&str]) -> Vec<(String, Scheduling)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc/self/task").expect("this process's threads are listed") {
        let task = entry.expect("a listed thread").path();
        // A thread that has exited since the listing was read has nothing left to report.
        let Ok(name) = std::fs::read_to_string(task.join("comm")) else {
            continue;
        };
        if !prefixes.iter().any(|prefix| name.starts_with(prefix)) {
            continue;
        }
        let Ok(stat) = std::fs::read_to_string(task.join("stat")) else {
            continue;
        };
        // The thread's name, field 2, is in parentheses and may hold a space, so the fields are
        // counted from the last closing parenthesis, after which field 3 comes first.
        let (_, after_name) = stat
            .rsplit_once(") ")
            .expect("a stat line names its thread");
        let fields: Vec<&str> = after_name.split_whitespace().collect();
        let field = |number: usize| -> u32 {
            fields[number - 3]
                .parse()
                .expect("a scheduling field is a number")
        };
        let tid = task
            .file_name()
            .and_then(|tid| tid.to_str())
            .unwrap_or("?")
            .to_owned();
        found.push((
            format!("{} (thread {tid})", name.trim()),
            Scheduling {
                policy: field(41),
                priority: field(40),
            },
        ));
    }
    found.sort_by(|(one, _), (other, _)| one.cmp(other));
    found
}

/// The threads whose names begin with one of `prefixes`, once each has had its request answered:
/// granted, and so under `SCHED_FIFO`, or refused and counted in `refused`. A thread asks after it
/// has started, so the answers are waited for, for at most five seconds.
fn once_answered(prefixes: &[&str], refused: impl Fn() -> u64) -> Vec<(String, Scheduling)> {
    let started = Instant::now();
    loop {
        let threads = threads_named(prefixes);
        let granted = threads
            .iter()
            .filter(|(_, scheduling)| scheduling.policy == SCHED_FIFO)
            .count();
        let counted = usize::try_from(refused()).expect("a count of threads");
        if (!threads.is_empty() && granted + counted == threads.len())
            || started.elapsed() > Duration::from_secs(5)
        {
            return threads;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Prints each thread's scheduling.
fn print(threads: &[(String, Scheduling)]) {
    for (thread, scheduling) in threads {
        println!(
            "{thread}: policy {}, real-time priority {}",
            scheduling.policy, scheduling.priority
        );
    }
}

/// Prints each thread's scheduling and which outcome the machine gave, because a machine that
/// refuses cannot show the other; then requires each thread to be under the ordinary policy or the
/// one asked for, and every one under the ordinary policy to have been counted once as refused.
fn each_granted_or_counted(threads: &[(String, Scheduling)], refused: u64, which: &str) {
    print(threads);
    let ordinary = threads
        .iter()
        .filter(|(_, scheduling)| scheduling.policy == SCHED_OTHER)
        .count();
    println!(
        "{which} ({}): {} granted real-time priority, {refused} refused and counted",
        threads.len(),
        threads.len() - ordinary,
    );
    for (thread, scheduling) in threads {
        assert!(
            [SCHED_OTHER, SCHED_FIFO].contains(&scheduling.policy),
            "{thread} runs under policy {}, neither the ordinary one nor the one asked for",
            scheduling.policy
        );
    }
    assert_eq!(
        refused,
        u64::try_from(ordinary).expect("a count of threads"),
        "every one of the {which} at ordinary priority is one the system refused, counted once"
    );
}

/// The samples of a chord held over twenty blocks.
fn chord(player: &mut Player) -> Vec<f64> {
    for note in [48, 55, 60, 64, 67, 71, 74, 79] {
        player.apply(
            Message::NoteOn {
                note: Key::new(note).expect("a key MIDI can send"),
                velocity: 100,
            },
            0,
        );
    }
    let mut samples = vec![0.0; 20 * BLOCK];
    for (index, block) in samples.chunks_mut(BLOCK).enumerate() {
        player.fill_without_reading_messages(block, (index * BLOCK) as u64);
    }
    samples
}

/// Every render thread of a player built for a stream asks for real-time priority as it starts.
/// Where the system grants it the thread runs under `SCHED_FIFO`; where it refuses, the refusal is
/// counted on the stream's deadline and the thread runs on under the ordinary policy.
///
/// Either way every sample is the same, bit for bit, as from a player whose render threads asked
/// for nothing: priority decides when a voice is ready, never what it holds.
#[test]
fn each_render_thread_asks_for_real_time_priority_and_renders_on_where_refused() {
    let _turn = one_at_a_time();
    let rate = SampleRate::new(48_000.0).expect("a real rate");
    let settings = Settings {
        quality: Sound::default().quality,
        rate,
        largest_block: BLOCK,
    };
    let sound = Sound::default();
    let deadline = Deadline::new(512, 48_000);
    let mut on_time = Player::for_stream(settings, &sound, &sound, Some(&deadline));

    let threads = once_answered(&[RENDER_THREAD], || deadline.refused());
    assert!(
        !threads.is_empty(),
        "this machine reports one or two cores, so the player started no render threads and this \
         test checked nothing"
    );
    each_granted_or_counted(&threads, deadline.refused(), "render threads");

    let mut plain = Player::with_splits(settings, &sound, &sound);
    let (heard, expected) = (chord(&mut on_time), chord(&mut plain));
    assert!(
        heard.iter().any(|sample| *sample != 0.0),
        "the chord made no sound, so the comparison below checked nothing"
    );
    let differing = heard
        .iter()
        .zip(&expected)
        .filter(|(heard, expected)| heard.to_bits() != expected.to_bits())
        .count();
    assert_eq!(
        differing,
        0,
        "asking for priority changed {differing} samples of {}",
        heard.len()
    );
}

/// On an output that plays, the audio thread asks for real-time priority before it fills its first
/// block, and each render thread of the player filling the stream as it starts, all against the
/// deadline `audio::open` gives the stream; every refusal is counted with the stream's faults.
///
/// It opens the system's default output, or failing that the first other output listed that opens
/// and asks for blocks, never ALSA's null output, and plays silence through it.
#[test]
#[ignore = "needs an audio output other than ALSA's null output"]
fn on_an_output_that_plays_every_thread_that_makes_a_block_asks_for_real_time_priority() {
    let _turn = one_at_a_time();
    let _devices = every_sound_device_taken_exclusively();
    let mut candidates = std::iter::once(Output::SystemDefault).chain(
        outputs()
            .into_iter()
            .filter(|name| !is_the_null_output(name))
            .map(Output::Named),
    );
    let (stream, given_a_deadline) = candidates
        .find_map(|output| {
            let (stream, blocks, given_a_deadline) = a_stream_on(&output)?;
            has_asked_for_a_block(&blocks).then(|| {
                println!("playing silence through {}", stream.device());
                (stream, given_a_deadline)
            })
        })
        .expect(
            "this test needs an audio output other than ALSA's null output that opens and asks \
             for blocks, and none here does",
        );
    assert!(given_a_deadline, "an output that plays is given a deadline");

    let threads = once_answered(&[AUDIO_THREAD, RENDER_THREAD], || {
        stream.faults().refused_priority
    });
    let audio_threads = threads
        .iter()
        .filter(|(name, _)| name.starts_with(AUDIO_THREAD))
        .count();
    assert_eq!(
        audio_threads, 1,
        "one stream is open, so there is one audio thread to look at, and {audio_threads} were \
         found"
    );
    assert!(
        threads.len() > 1,
        "this machine reports one or two cores, so the player started no render threads and this \
         test checked the audio thread alone"
    );
    each_granted_or_counted(
        &threads,
        stream.faults().refused_priority,
        "audio and render threads",
    );
    stream.close();
}

/// On ALSA's null output no thread that makes a block asks for real-time priority, and nothing is
/// counted as refused. That output asks for blocks as fast as they are filled, so a thread keeping
/// up with it at real-time priority would hold its core to play nothing.
///
/// It looks once the audio thread has filled its first block, and a quarter of a second after the
/// render threads started: where a request is made, every thread here has made it well within
/// that, as the other tests show by answering in a few milliseconds. Every thread must then be
/// under the ordinary policy, on a machine that grants priority as on one that refuses it, and the
/// stream's count of refusals must be nought.
#[test]
#[ignore = "needs ALSA's null output, \"Discard all samples\""]
fn on_the_null_output_no_thread_asks_for_real_time_priority() {
    let _turn = one_at_a_time();
    let _devices = every_sound_device_taken_exclusively();
    let output = Output::Named("Discard all samples".to_owned());
    let (stream, blocks, given_a_deadline) = a_stream_on(&output)
        .expect("this test needs ALSA's null output, \"Discard all samples\", and it did not open");
    assert!(
        !given_a_deadline,
        "the null output is given no deadline, so nothing on it asks"
    );
    assert!(
        has_asked_for_a_block(&blocks),
        "the null output opened and asked for no block, so this test checked nothing"
    );
    std::thread::sleep(Duration::from_millis(250));

    let threads = threads_named(&[AUDIO_THREAD, RENDER_THREAD]);
    print(&threads);
    println!(
        "audio and render threads ({}): {} refused and counted",
        threads.len(),
        stream.faults().refused_priority
    );
    assert!(
        threads
            .iter()
            .any(|(name, _)| name.starts_with(AUDIO_THREAD)),
        "the stream's audio thread is running"
    );
    for (thread, scheduling) in &threads {
        assert_eq!(
            scheduling.policy, SCHED_OTHER,
            "{thread} runs under policy {} on the null output, where nothing asks",
            scheduling.policy
        );
    }
    assert_eq!(
        stream.faults().refused_priority,
        0,
        "nothing asked on the null output, so nothing was refused"
    );
    stream.close();
}
