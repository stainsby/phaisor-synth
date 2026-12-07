//! Tests for `CAP.IO.AUDIO.OPEN` and the audio-output half of `CAP.IO.DEVICES`.
//!
//! The tests that open a device are `#[ignore]`d with the device they need named, so that a run on
//! a machine without one does not pass them having checked nothing. They run with
//! `cargo test -p phaisor-io -- --ignored`, and fail saying what is missing where it is. The
//! helpers they share with the running instrument's tests are here.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use phaisor_test_support::{every_sound_device_taken_exclusively, is_the_null_output};

use super::{Error, Granted, Open, Output, outputs};

/// An output that opens and keeps playing on the machine running the test, for a test that needs
/// one.
///
/// # Panics
///
/// Where there is none, saying so. Every test that calls this is `#[ignore]`d with the device it
/// needs, so it runs only when asked for, and then fails rather than passing having checked
/// nothing.
pub(crate) fn an_output_that_plays() -> Output {
    // Probed once per test run. Finding an output that plays means trying each in turn, and a
    // machine can list sixty-odd entries, most of them the same few devices under different ALSA
    // names. Measured in August 2026: probing for every test took the whole test run from 54
    // seconds to two minutes.
    static CHOSEN: OnceLock<Option<Output>> = OnceLock::new();
    CHOSEN
        .get_or_init(probe_for_an_output_that_plays)
        .clone()
        .expect(
            "this test needs an audio output that opens and keeps requesting blocks, and none \
             here does",
        )
}

/// Whether an output, once open, keeps requesting blocks: it requested some in its first 250 ms
/// and more in the next 250 ms. Returns what it granted where it does.
///
/// An output can open and never play. An HDMI output with nothing to clock it has been seen to
/// open, request the blocks that fill its buffer, and then request nothing more, so that a test
/// such as `a_note_sent_with_no_midi_input_is_heard` waits for a block that never comes. An output
/// is taken only once it is seen to keep requesting.
///
/// The two pauses are the observation itself rather than a wait for something that could be
/// waited on: at any one instant, a device that filled its buffer and stopped looks the same as
/// one that is playing.
fn plays(output: &Output) -> Option<Granted> {
    let asked = Arc::new(AtomicU64::new(0));
    let noted = Arc::clone(&asked);
    let stream = super::open(output, move |_, _| {
        move |_out: &mut [f64], _other: &mut [f64], _at: u64| {
            noted.fetch_add(1, Ordering::Relaxed);
            false
        }
    })
    .ok()?;
    let granted = stream.granted();
    let quarter = Duration::from_millis(250);
    std::thread::sleep(quarter);
    let first = asked.load(Ordering::Relaxed);
    std::thread::sleep(quarter);
    let then = asked.load(Ordering::Relaxed);
    stream.close();
    (first > 0 && then > first).then_some(granted)
}

/// Tries the system default, then every other output in turn, and prints which one it took: the
/// first that opens and keeps requesting blocks ([`plays`]).
///
/// Not the system default alone. The default can be an ALSA mixing layer that cannot open the
/// hardware beneath it while that hardware opens by name, so a test that tried only the default
/// could find nothing to play through on a machine that has an output.
fn probe_for_an_output_that_plays() -> Option<Output> {
    if plays(&Output::SystemDefault).is_some() {
        return Some(Output::SystemDefault);
    }
    // Hardware first, the null device last. ALSA's null output discards everything, opens readily
    // and grants 32-bit float, the easiest format, so a probe that took the first output to open
    // would always use it. Much hardware takes integer samples only, and such a device opened as
    // float has been seen to make no sound; testing only against the null device would not catch
    // that.
    let mut names = outputs();
    names.dedup();
    names.sort_by_key(|name| is_the_null_output(name));
    for name in names {
        let candidate = Output::Named(name.clone());
        if let Some(granted) = plays(&candidate) {
            println!(
                "using the sound output {name}, samples as {:?}; the system default would not play",
                granted.format
            );
            return Some(candidate);
        }
    }
    None
}

/// Tries `attempt` until it succeeds, pausing 20 ms after each failure, until the pauses add up to
/// `patience`. Returns what succeeded and how long the pauses came to, or the last failure.
///
/// For a device the operating system is still releasing. Release is not instantaneous: closing a
/// stream tells the audio system to stop, and the system lets go of the hardware when its own
/// thread has finished. A test that required the device back at once would measure the operating
/// system's scheduling rather than whether this project released it. A device that is never
/// released still fails, once the patience runs out.
pub(crate) fn once_free<T, E>(
    patience: Duration,
    mut attempt: impl FnMut() -> Result<T, E>,
) -> Result<(T, Duration), E> {
    const STEP: Duration = Duration::from_millis(20);
    let mut waited = Duration::ZERO;
    loop {
        match attempt() {
            Ok(done) => return Ok((done, waited)),
            Err(fault) if waited >= patience => return Err(fault),
            Err(_) => {
                std::thread::sleep(STEP);
                waited += STEP;
            }
        }
    }
}

/// A block filler that plays silence in mono, for a test that needs a stream and not a sound.
pub(crate) fn silence() -> impl FnMut(&mut [f64], &mut [f64], u64) -> bool + Send + 'static {
    |out: &mut [f64], _other: &mut [f64], _at: u64| {
        out.fill(0.0);
        false
    }
}

/// Opens an output playing silence, retrying for a moment while it is busy.
///
/// Retrying is needed here and not in the instrument. These tests run concurrently, several want
/// the same audio device, and a machine often has only one that opens. A device another test is
/// releasing reports itself busy for a moment, and a test that required it at once would measure
/// the test runner's scheduling rather than this project's behaviour. The instrument never
/// retries: for the player, a busy device is something to report.
fn open_with_patience(output: &Output) -> Result<Open, Error> {
    // Long enough to outlast another test releasing the same device, short enough that an
    // unavailable device does not hold up the whole run.
    let patience = Duration::from_secs(2);
    once_free(patience, || super::open(output, |_, _| silence())).map(|(stream, _)| stream)
}

/// Asking for a device that is not there returns `Error::NoDevice` naming it, not a panic and not
/// silence.
///
/// Criterion 1 of `ST.PLAY.03`. It needs no hardware, since it tests the case where there is none.
#[test]
fn a_missing_device_is_an_error_not_a_panic() {
    let nonsense = Output::Named("no such sound output exists with this name".to_owned());
    let result = super::open(&nonsense, |_, _| silence());

    match result {
        Ok(_) => panic!("a device that cannot exist was opened"),
        Err(fault) => {
            let said = fault.to_string();
            assert!(
                said.contains("no such sound output exists with this name"),
                "the error should name what was asked for; it said: {said}"
            );
            assert!(
                matches!(fault, Error::NoDevice { .. }),
                "it should say the device is missing, not something else"
            );
        }
    }
}

/// Every fault this component reports names the device, is more than 30 bytes long, and does not
/// contain the word "Error", so that the player can act on it.
///
/// Needs no hardware: the faults are built here. Whether the wording helps the player cannot be
/// checked by machine; it is a matter for a person reading the messages.
#[test]
fn every_fault_says_which_device_and_why() {
    const DEVICE: &str = "USB Audio CODEC";
    let faults = [
        Error::NoDevice {
            wanted: DEVICE.to_owned(),
        },
        Error::NoConfiguration {
            device: DEVICE.to_owned(),
            because: cpal::Error::with_message(cpal::ErrorKind::Other, "it would not say"),
        },
        Error::WouldNotOpen {
            device: DEVICE.to_owned(),
            because: cpal::Error::with_message(cpal::ErrorKind::DeviceBusy, "it is busy"),
        },
        Error::WouldNotStart {
            device: DEVICE.to_owned(),
            because: cpal::Error::with_message(cpal::ErrorKind::Other, "it stalled"),
        },
    ];
    for fault in faults {
        let said = fault.to_string();
        assert!(
            said.contains(DEVICE),
            "a fault did not name the device: {said}"
        );
        assert!(said.len() > 30, "a fault said too little to act on: {said}");
        assert!(
            !said.contains("Error"),
            "a fault read like a program's output: {said}"
        );
    }
}

/// Closing a stream releases the device, so another program, or this one again, can open it.
///
/// Criterion 4 of `ST.PLAY.03`. Checked by opening the device a second time, which tests release
/// directly and needs no knowledge of how release is implemented.
#[test]
#[ignore = "needs an audio output"]
fn closing_the_stream_releases_the_device() {
    let _devices = every_sound_device_taken_exclusively();
    let output = an_output_that_plays();

    let first = match open_with_patience(&output) {
        Ok(stream) => stream,
        Err(fault) => panic!("an output that opened a moment ago now will not: {fault}"),
    };
    let granted = first.granted();
    assert!(
        granted.rate.get() > 0.0,
        "the device granted an impossible rate"
    );
    assert!(granted.channels > 0, "the device granted no channels");
    first.close();

    match open_with_patience(&output) {
        Ok(second) => second.close(),
        Err(fault) => panic!("the device was not released by closing the stream: {fault}"),
    }
}

/// An open stream reports a granted sample rate between 8 kHz and 768 kHz, and prints the rate,
/// channel count, sample format and largest block the device granted.
///
/// The settings reported must be those in force rather than those requested; otherwise a device
/// that grants a different rate would play at the wrong pitch, with no indication.
#[test]
#[ignore = "needs an audio output"]
fn an_open_stream_reports_what_the_device_granted() {
    let _devices = every_sound_device_taken_exclusively();
    let output = an_output_that_plays();
    let Ok(stream) = open_with_patience(&output) else {
        panic!("an output that opened a moment ago now will not, even after waiting");
    };
    let granted = stream.granted();
    println!(
        "the sound output {} granted {} samples per second, {} channels, samples as {:?}, \
         blocks of up to {}",
        stream.device(),
        granted.rate.get(),
        granted.channels,
        granted.format,
        granted.largest_block
    );
    assert!((8_000.0..=768_000.0).contains(&granted.rate.get()));
    stream.close();
}

/// Criterion 1 of ST.PLAY.04: listing the machine's outputs gives names, not numbers.
///
/// Also criterion 6: a machine with nothing attached gives an empty list rather than an error. So
/// this test cannot assert that any device is present, which would fail on the machine that
/// criterion describes. It asserts that listing always returns, and that every name listed is
/// non-blank and not a bare number.
///
/// The empty case passes and is printed, so a reader can tell which case the run exercised.
#[test]
fn asking_what_outputs_exist_always_answers() {
    let names = outputs();
    if names.is_empty() {
        println!(
            "asking_what_outputs_exist_always_answers: no sound outputs are listed here. \
             That is the empty case of criterion 6 and it passed; the non-empty half was not \
             exercised."
        );
        return;
    }
    println!("{} sound output name(s) are listed here", names.len());
    for name in &names {
        assert!(
            !name.trim().is_empty(),
            "a sound output was listed under a blank name, so a person could not choose it"
        );
        assert!(
            name.parse::<u64>().is_err(),
            "the sound output {name:?} is listed as a bare number; criterion 1 asks for the \
             name the equipment reports, not a position in a list"
        );
    }
}

/// Criterion 4 of ST.PLAY.04: an output name that does not exist is refused with an error naming
/// it, never silently substituted.
///
/// The failure guarded against gives no sign: an instrument that falls back to the system default
/// when it cannot find the output named plays through the wrong speakers and reports nothing.
#[test]
fn an_output_name_that_does_not_exist_is_refused() {
    let absent = Output::Named("no such sound output exists with this name".to_owned());
    match open_with_patience(&absent) {
        Err(fault) => {
            let said = fault.to_string();
            println!("naming an absent output failed, as it must: {said}");
            assert!(
                said.contains("no such sound output exists with this name"),
                "the error must name the output that could not be found, and said instead: \
                 {said}"
            );
        }
        Ok(stream) => {
            let opened = stream.device().to_owned();
            stream.close();
            panic!(
                "asking for an output that does not exist opened {opened:?} instead. \
                 That is the silent substitution criterion 4 forbids."
            );
        }
    }
}

/// A sample rate the engine will not render at is refused, and the refusal names the rate and the
/// device.
///
/// The engine renders at whatever rate the device grants, so the two cannot disagree; a granted
/// rate the engine rejects is the one exception. Substituting 48 kHz there would render every note
/// at the wrong pitch, with no indication why.
///
/// No device reports an impossible rate, so this test cannot open one. It checks the two parts the
/// guard is built from: that the engine rejects such a rate, and that the refusal the player sees
/// names both the device and the rate.
#[test]
fn a_rate_the_engine_will_not_render_at_is_refused_rather_than_substituted() {
    for impossible in [0.0, -48_000.0, f64::NAN, f64::INFINITY] {
        assert!(
            phaisor_engine::render::SampleRate::new(impossible).is_none(),
            "the engine must reject {impossible} samples per second, or the guard in \
             audio::open lets it through"
        );
    }

    let fault = Error::ImpossibleRate {
        device: "a device reporting nonsense".to_owned(),
        rate: 0.0,
    };
    let said = fault.to_string();
    println!("the refusal a person would see: {said}");
    assert!(
        said.contains("a device reporting nonsense"),
        "the refusal must name the device, and said instead: {said}"
    );
    assert!(
        said.contains('0'),
        "the refusal must say what rate was reported, and said instead: {said}"
    );
}

/// Every output label offered splits back into a non-empty device name at its start, free of the
/// separator, which is the name `open` matches against.
///
/// This keeps the list and the matcher from drifting apart. The list labels each output with the
/// sample rate and channel count it will run at, so that one physical output is listed once rather
/// than once per sample format. The label is not the device's own name, so choosing one hands back
/// a string no device is called. If the code that writes the label and the code that reads it
/// disagreed, choosing an output would open a different one, and no other test here would notice.
///
/// It asserts how each label splits rather than any particular text, so it holds if the label's
/// form changes. It does not open the outputs.
#[test]
fn every_output_offered_can_be_opened_by_the_name_it_was_offered_under() {
    let offered = outputs();
    println!("{} outputs offered", offered.len());
    for label in &offered {
        let bare = super::bare_name_of(label);
        println!("  {label}  ->  {bare}");
        assert!(
            !bare.is_empty(),
            "the name inside the label {label} came out empty, so nothing could match it"
        );
        assert!(
            label.starts_with(bare),
            "the label {label} must begin with the device name it carries, and gave {bare}"
        );
        assert!(
            !bare.contains(super::LABEL_SEPARATOR),
            "the name inside the label {label} still contains the separator, so the label was \
             not taken apart properly and matching would look for text no device is called"
        );
    }
}

/// Where no output is chosen, the list starts on the system's default output where it holds it,
/// otherwise on the first entry that is not ALSA's null output, and on the null output only where
/// it is all there is.
///
/// ALSA lists its null output first, and the interface plays whatever its list shows, so a list
/// that started on its first entry would have a new instrument play into nothing.
#[test]
fn with_nothing_chosen_the_list_starts_on_an_output_that_plays() {
    use super::Kind::{Null, Other, SystemDefault};
    use super::start_among;
    assert_eq!(
        start_among(&[Null, Other, SystemDefault, Other]),
        Some(2),
        "the system's default output is chosen wherever it is in the list"
    );
    assert_eq!(
        start_among(&[Null, Other, Other]),
        Some(1),
        "with no system default listed, the first output that plays is chosen over the null output"
    );
    assert_eq!(
        start_among(&[Null]),
        Some(0),
        "the null output is chosen where it is all there is"
    );
    assert_eq!(
        start_among(&[]),
        None,
        "nothing is chosen from an empty list"
    );
}

/// On the machine running the test, the output the list starts on is one of those listed, and not
/// the null output while anything else is listed.
///
/// The null output is recognised here by its name, and by the audio system's identifier in the
/// code, so the two do not share a mistake. The rule itself is
/// `with_nothing_chosen_the_list_starts_on_an_output_that_plays`; this checks the identifier the
/// code reads against what a real machine lists, which says most where the null output is listed
/// beside outputs that play.
#[test]
#[ignore = "needs an audio output other than ALSA's null output"]
fn this_machines_list_does_not_start_on_the_null_output() {
    let offered = super::outputs_offered();
    let Some(start) = offered.start else {
        assert!(
            offered.labels.is_empty(),
            "a list holding outputs starts on one of them"
        );
        panic!("this test needs an audio output other than the null output, and none is listed");
    };
    let chosen = &offered.labels[start];
    println!("starts on {chosen}, of {} listed", offered.labels.len());
    assert!(
        !offered.labels.iter().all(|label| is_the_null_output(label)),
        "this test needs an audio output other than the null output, and the null output is all \
         that is listed"
    );
    assert!(
        !is_the_null_output(chosen),
        "the list starts on the null output, {chosen}, while it lists outputs that play"
    );
}

/// A stream on ALSA's null output has no deadline, so no thread making its blocks asks for
/// real-time priority and nothing is counted as refused; a stream on any other output has one,
/// including one whose identifier could not be read.
///
/// The decision alone, by the identifier the audio system gives each output, so that it is checked
/// on a machine with no audio device too. That the threads then ask, or do not, on a real stream is
/// checked in the test binary that reads their scheduling, where no other test's threads run.
#[test]
fn the_null_output_is_given_no_deadline_and_every_other_output_one() {
    use super::deadline_for;
    assert!(
        deadline_for(Some("null"), 48_000).is_none(),
        "the null output asks for blocks as fast as they are filled, so it is given no deadline"
    );
    for other in [
        Some("hw:CARD=PCH,DEV=0"),
        Some("default"),
        Some("pipewire"),
        None,
    ] {
        assert!(
            deadline_for(other, 48_000).is_some(),
            "an output identified as {other:?} is given a deadline"
        );
    }
}
