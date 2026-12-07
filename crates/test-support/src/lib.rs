//! What the tests of this workspace's crates share. Each crate takes it as a development
//! dependency, so nothing here reaches the program.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub mod allocations;
#[cfg(unix)]
pub mod permissions;

/// The environment variable naming the folder of DX7 banks the tests named for
/// `the_dx7_collection` import. This project does not supply the banks; those tests are ignored by
/// default, and run where the variable names them.
pub const DX7_COLLECTION: &str = "PHAISOR_DX7_COLLECTION";

/// The folder of DX7 banks [`DX7_COLLECTION`] names.
///
/// # Panics
///
/// Where the variable is not set or does not name a folder: a test that needs the banks fails
/// rather than passing having checked nothing.
#[must_use]
pub fn dx7_collection() -> PathBuf {
    let named = std::env::var_os(DX7_COLLECTION).map(PathBuf::from);
    match named {
        Some(folder) if folder.is_dir() => folder,
        Some(folder) => panic!(
            "{DX7_COLLECTION} names {}, which is not a folder",
            folder.display()
        ),
        None => panic!("this test needs {DX7_COLLECTION} to name the folder of DX7 banks"),
    }
}

/// Every bank file in the DX7 bank collection ([`dx7_collection`]), searched to its full depth, in
/// sorted order.
///
/// # Panics
///
/// Where the collection is not named, holds no bank, or has a folder that cannot be read, as
/// [`files_under`] says: a test that needs it fails rather than passing having checked nothing, or
/// less than it says.
#[must_use]
pub fn dx7_banks() -> Vec<PathBuf> {
    let collection = dx7_collection();
    let banks = files_under(&collection, |path| {
        path.extension()
            .is_some_and(|ending| ending.eq_ignore_ascii_case("syx"))
    });
    assert!(
        !banks.is_empty(),
        "the DX7 bank collection at {} holds no banks",
        collection.display()
    );
    banks
}

/// Every file under `folder`, at any depth, that `wanted` accepts, in sorted order.
///
/// # Panics
///
/// Where a folder or an entry in it cannot be read: a test that read part of a folder and passed
/// would have checked less than it says.
#[must_use]
pub fn files_under(folder: &Path, wanted: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut waiting = vec![folder.to_path_buf()];
    while let Some(here) = waiting.pop() {
        let entries = std::fs::read_dir(&here)
            .unwrap_or_else(|error| panic!("{} cannot be read: {error}", here.display()));
        for entry in entries {
            let path = entry
                .unwrap_or_else(|error| panic!("{} cannot be read: {error}", here.display()))
                .path();
            if path.is_dir() {
                waiting.push(path);
            } else if wanted(&path) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Every file under `folder`, at any depth, that `wanted` accepts, with its bytes, in order of its
/// path: what a test compares before and after to show that nothing in a folder changed.
///
/// # Panics
///
/// As [`files_under`] does, and where a file cannot be read.
#[must_use]
pub fn files_with_bytes_under(
    folder: &Path,
    wanted: impl Fn(&Path) -> bool,
) -> Vec<(PathBuf, Vec<u8>)> {
    files_under(folder, wanted)
        .into_iter()
        .map(|path| {
            let bytes = std::fs::read(&path)
                .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
            (path, bytes)
        })
        .collect()
}

/// A directory of one test's own under the temporary directory, empty when made and removed when
/// the test passes.
///
/// Named for the test and the process, so that two runs of the suite at once never share one. It
/// is kept when the test fails, so that what the test left can be inspected.
#[derive(Debug)]
pub struct Scratch(PathBuf);

impl Scratch {
    /// Makes `phaisor-<named>-<process ID>` in the temporary directory, emptying it first if an
    /// earlier run left it there.
    ///
    /// # Panics
    ///
    /// Where the directory cannot be made, which leaves the test nowhere to work.
    #[must_use]
    pub fn new(named: &str) -> Self {
        let path = std::env::temp_dir().join(format!("phaisor-{named}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path)
            .unwrap_or_else(|why| panic!("{} could not be made: {why}", path.display()));
        Self(path)
    }
}

impl std::ops::Deref for Scratch {
    type Target = PathBuf;

    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// Takes this machine's audio devices for one test, exclusively across this project's own
/// processes. Hold the returned file for the whole test: the lock lasts as long as it lives.
///
/// A lock rather than more retrying. With several runs of the suite at once, a test that opens,
/// releases and reopens a device by name can find another run has taken it in the gap; a test
/// touching shared hardware takes it exclusively, and this is the taking. Every crate's device
/// tests take this one lock, so they exclude each other wherever they run.
///
/// The lock is on a file, through the operating system, so the kernel releases it when the
/// holding process ends, however it ends: a crashed run cannot block later ones. Other programs
/// do not take it.
///
/// # Panics
///
/// Where the lock file cannot be made or locked, which leaves the test unable to keep other runs
/// off the devices.
#[must_use]
pub fn every_sound_device_taken_exclusively() -> std::fs::File {
    let path = std::env::temp_dir().join("phaisor-sound-devices.lock");
    let file = std::fs::File::create(&path).expect("the lock file must be creatable");
    let started = Instant::now();
    file.lock()
        .expect("the operating system refused a lock on an open file");
    let waited = started.elapsed();
    if waited > Duration::from_millis(100) {
        println!("waited {waited:?} for another test to hand the sound devices back");
    }
    file
}

/// Whether an audio output, by the label it is listed under, is ALSA's null output, which
/// discards everything it is given. It is the least demanding output a test can open, and the
/// one output on which no thread asks for real-time priority.
#[must_use]
pub fn is_the_null_output(label: &str) -> bool {
    label.to_lowercase().contains("discard all samples")
}

/// The largest step between neighbouring samples, as a magnitude: how this workspace's tests
/// measure a click. Zero for fewer than two samples.
///
/// Not-a-number where any step is, so that a signal gone to not-a-number, wholly or in part, fails
/// a bound such as `largest_step(samples) <= bound` instead of passing it. `abs` clears the sign of
/// every step, a not-a-number one included, and [`f64::total_cmp`] orders a positive not-a-number
/// above every number. Folding with `f64::max` would drop it, and measure a signal that is wholly
/// not-a-number as 0.
#[must_use]
pub fn largest_step(samples: &[f64]) -> f64 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .max_by(f64::total_cmp)
        .unwrap_or(0.0)
}

/// The larger of two measurements, or not-a-number where either is: how a test combines two click
/// measurements, such as [`largest_step`] over two channels or two blocks, or floors one at zero,
/// without losing a not-a-number on its way to the bound.
///
/// `f64::max` follows IEEE 754-2019's `maximumNumber`, which returns the other operand where one is
/// not-a-number, so a signal gone to not-a-number in one channel, or wholly where its measurement
/// is floored at zero, would pass the bound. This keeps not-a-number, as IEEE 754-2019's `maximum`
/// does; where neither operand is not-a-number, the result is `f64::max`'s, to the bit.
#[must_use]
pub fn larger_or_nan(one: f64, other: f64) -> f64 {
    if one.is_nan() || other.is_nan() {
        f64::NAN
    } else {
        one.max(other)
    }
}

#[cfg(test)]
mod tests {
    use super::{larger_or_nan, largest_step};

    /// A click bound, in full scale, which every signal here but the not-a-number ones keeps to.
    const BOUND: f64 = 0.5;

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "zero is what is documented, exactly, for fewer than two samples"
    )]
    fn fewer_than_two_samples_have_no_step() {
        assert_eq!(largest_step(&[]), 0.0);
        assert_eq!(largest_step(&[0.75]), 0.0);
    }

    /// A step counts by its size, rising or falling, wherever it falls in the signal.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "every sample is a multiple of 1/4, so every step is exact"
    )]
    fn the_largest_step_is_found_rising_and_falling() {
        assert_eq!(largest_step(&[0.0, 0.25, 1.0, 1.25]), 0.75, "rising");
        assert_eq!(largest_step(&[1.0, 0.75, 0.0, -0.25]), 0.75, "falling");
        assert_eq!(
            largest_step(&[0.0, -0.5, 0.25, 0.0]),
            0.75,
            "a fall, then a larger rise"
        );
        assert_eq!(
            largest_step(&[0.0, 0.75, 0.25, 0.0]),
            0.75,
            "a rise, then a smaller fall"
        );
    }

    /// A signal gone to not-a-number measures not-a-number, and so fails the bound the sound keeps
    /// to: wholly not-a-number; not-a-number at one sample, first, within or last, with either
    /// sign; and not-a-number after a step of 4, which it still outranks.
    #[test]
    fn a_signal_gone_to_not_a_number_fails_a_click_bound() {
        let sound = [0.0, 0.25, 0.5, 0.25];
        assert!(
            largest_step(&sound) <= BOUND,
            "the sound keeps to the bound"
        );
        for gone in [
            [f64::NAN; 4],
            [f64::NAN, 0.25, 0.5, 0.25],
            [0.0, 0.25, f64::NAN, 0.25],
            [0.0, 0.25, 0.5, -f64::NAN],
            [0.0, 4.0, f64::NAN, 0.25],
        ] {
            let step = largest_step(&gone);
            let within = step <= BOUND;
            assert!(
                step.is_nan() && !within,
                "{gone:?} measured a largest step of {step}, within the bound: {within}"
            );
        }
    }

    /// Of two numbers the larger, either way round, and a negative excess floored at zero.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the larger of two numbers is one of them, exactly"
    )]
    fn the_larger_of_two_numbers_is_found_either_way_round() {
        assert_eq!(larger_or_nan(0.25, 0.75), 0.75);
        assert_eq!(larger_or_nan(0.75, 0.25), 0.75);
        assert_eq!(
            larger_or_nan(-0.25, 0.0),
            0.0,
            "a negative excess floored at zero"
        );
    }

    /// Two click measurements combined keep a not-a-number, and so fail the bound the sound keeps
    /// to: a signal gone to not-a-number in either of two channels or in both, either sign of
    /// not-a-number, and a measurement gone to not-a-number less the sound's own, floored at zero.
    #[test]
    fn a_not_a_number_in_either_measurement_fails_a_click_bound() {
        let sound = largest_step(&[0.0, 0.25, 0.5, 0.25]);
        let gone = largest_step(&[f64::NAN; 4]);
        assert!(
            larger_or_nan(sound, sound) <= BOUND,
            "the sound keeps to the bound"
        );
        for (one, other) in [
            (gone, sound),
            (sound, gone),
            (gone, gone),
            (-f64::NAN, sound),
            (sound, -f64::NAN),
            (gone - sound, 0.0),
        ] {
            let combined = larger_or_nan(one, other);
            let within = combined <= BOUND;
            assert!(
                combined.is_nan() && !within,
                "{one} and {other} combined as {combined}, within the bound: {within}"
            );
        }
    }
}
