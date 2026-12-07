//! What the interface's tests share: instruments opened on a test's own directory, the setting as
//! the commands share it, operators by number, and the notes the tests that listen to a patch
//! render.

use std::path::Path;
use std::sync::{Arc, Mutex};

use phaisor_engine::graph::{OPERATORS, Operator};
use phaisor_engine::op::{Key, Moment, Span};
use phaisor_io::sound::Sound;
use phaisor_patch::{Patch, Transpose};

use super::importing::run_import;
use super::lists::SplitListView;
use super::said::{Notice, Refusal};
use super::{BySide, Held, Setting, Side};
use crate::patches::{self, Saving};

impl Setting {
    /// The [`Sound`] of the split the panels are editing, whichever that is.
    ///
    /// Both splits always go to the audio thread (`publish` hands over both every time), so this is
    /// not what the instrument plays. It is what a dial turned now will change. `sound()` is the
    /// lower split by name, and is the same only while the panels show the lower split.
    pub(super) fn voice_in_hand(&self) -> Sound {
        self.sound_of(self.editing)
    }

    /// Empty both name caches, so the next view does the work a cold one does.
    ///
    /// For the benchmark that bounds the cost of building the screen. The names are cached between
    /// commands, so a benchmark that called `view` five times would measure the cache four times
    /// out of five and stop guarding what it was written for.
    pub(super) fn forget_the_names(&mut self) {
        self.list_caches = BySide::default();
    }

    /// Import a DX7 bank file, or a folder of them, into a bank: an existing one, or a new one
    /// named after what was chosen. The three steps the `import_banks` command takes, in order,
    /// reporting no progress, for a test to drive without a window.
    pub(super) fn import_into(
        &mut self,
        source: &str,
        into: &str,
        new: bool,
    ) -> Result<Notice, Refusal> {
        let plan = self.plan_import(source, into, new)?;
        let result = run_import(&plan, &mut |_| {});
        self.finish_import(&plan, result)
    }
}

/// ALSA's null output, by the words its name starts with. It is the one audio output a test opens:
/// it plays nothing, and every Linux machine with ALSA has it, where opening any other would take
/// over the player's own equipment.
pub(super) const DISCARD: &str = "Discard all samples";

/// An instrument playing `state`'s patches into ALSA's null output, with no MIDI input.
///
/// # Panics
///
/// Where the null output will not open: a test that needs it fails, rather than passing having
/// checked nothing.
pub(super) fn playing_into_the_discard_output(state: &Setting) -> phaisor_io::run::Instrument {
    phaisor_io::run::start(
        &phaisor_io::audio::Output::Named(DISCARD.to_owned()),
        &phaisor_io::midi::Keyboard::Nothing,
        &state.sound_of(Side::Lower),
        &state.sound_of(Side::Upper),
    )
    .unwrap_or_else(|fault| {
        panic!("this test needs ALSA's null output, \"{DISCARD}\", which would not open: {fault}")
    })
}

/// Operator `which`, numbered from one.
pub(super) fn op(which: u8) -> Operator {
    Operator::new(which).expect("six operators exist")
}

/// A transpose of so many semitones, as a test sets one to tell patches apart.
pub(super) fn semitones(shift: i8) -> Transpose {
    Transpose::new(shift).expect("a test's transpose is within the range")
}

/// One second of `patch` played at `key` and released at half a second, as the player plays it.
pub(super) fn a_second_at(patch: &Patch, key: Key) -> Vec<f64> {
    phaisor_tooling::sweep::render_ours(
        patch,
        key,
        Span::new(1.0).expect("a length of time"),
        Moment::new(0.5).expect("a time after note-on"),
    )
}

/// The peak of [`a_second_at`]: how loud `patch` is at `key`.
pub(super) fn peak_at(patch: &Patch, key: Key) -> f64 {
    a_second_at(patch, key)
        .iter()
        .fold(0.0_f64, |most, sample| most.max(sample.abs()))
}

/// Half a second of `patch` at middle C, released at a quarter of a second: enough to tell, sample
/// for sample, whether two patches play alike.
pub(super) fn half_a_second_at_middle_c(patch: &Patch) -> Vec<f64> {
    phaisor_tooling::sweep::render_ours(
        patch,
        Key::MIDDLE_C,
        Span::new(0.5).expect("a length of time"),
        Moment::new(0.25).expect("a time after note-on"),
    )
}

/// Asserts that `heard` is `wanted` to the bit, sample for sample, and refuses a comparison that
/// could not fail.
///
/// An empty render, or one whose every sample is zero, says nothing about what was played: two
/// silences are equal whatever made them. So either one is refused before anything is compared,
/// as are two renders of different lengths, which a comparison sample by sample would cut to the
/// shorter. `what` names the two, for the message.
#[track_caller]
pub(super) fn assert_plays_alike(heard: &[f64], wanted: &[f64], what: &str) {
    for (render, which) in [(heard, "the first"), (wanted, "the second")] {
        assert!(
            render.iter().any(|sample| *sample != 0.0),
            "{what}: {which} render is {}, so comparing it proves nothing",
            if render.is_empty() { "empty" } else { "silent" }
        );
    }
    assert_eq!(
        heard.len(),
        wanted.len(),
        "{what}: the two renders are of different lengths"
    );
    if let Some(at) = heard
        .iter()
        .zip(wanted)
        .position(|(one, other)| one.to_bits() != other.to_bits())
    {
        panic!(
            "{what}: the renders differ from sample {at}, {} against {}",
            heard[at], wanted[at]
        );
    }
}

/// Makes every operator present. Wiring an operator that is not present is refused, so a test
/// about the routing adds them first; forgetting to would read as a fault in the routing.
pub(super) fn with_every_operator(state: &mut Setting) {
    state.patch_mut().present = [true; OPERATORS];
}

/// An instrument whose panels show `patch`, with nothing else about its split changed: the patch
/// reads as edited, and its dials are where the opening patch's are.
#[expect(
    clippy::large_types_passed_by_value,
    reason = "the patch given is kept, so a reference would only move the copy inside"
)]
pub(super) fn holding(patch: Patch) -> Setting {
    let mut state = Setting::default();
    *state.patch_mut() = patch;
    state
}

/// An instrument reading patches from `home`, opening with nothing remembered.
pub(super) fn opened_on(home: &Path) -> Setting {
    Setting::opening_on(home.to_path_buf())
}

/// What every test starts from: the instrument as it opens, on a patch directory that is never
/// there, so that no test reads or writes the player's own patches, and none passes or fails by
/// what a developer has saved. A test that needs patches on disk opens the instrument on a
/// directory of its own ([`opened_on`]).
impl Default for Setting {
    fn default() -> Self {
        Self::opening_on(std::env::temp_dir().join("phaisor-ui-tests-have-no-patch-directory"))
    }
}

/// The same, with both lists showing MY SOUNDS, the bank a patch saved without naming one goes to.
pub(super) fn opened_on_my_sounds(home: &Path) -> Setting {
    let mut opened = opened_on(home);
    for side in Side::BOTH {
        opened.splits[side].bank = patches::MY_SOUNDS.to_owned();
    }
    opened
}

/// What [`two_patches`] does with its second patch.
#[derive(Clone, Copy)]
pub(super) enum Second {
    /// Left in hand, unsaved, on the split the panels showed.
    Unsaved,
    /// Saved as "the one down below" and loaded on the lower split.
    LoadedBelow,
}

/// Two patches that cannot be confused with one another, the first loaded on the upper split.
///
/// The patch in hand is transposed down an octave and saved, into the bank its list shows, as "the
/// one up top"; it is then transposed up five semitones and dealt with as `second` says. The split
/// point is set at C3, so that both splits sound, and "the one up top" is loaded on the upper
/// split, which moves the panels there and replaces what that split held in hand.
///
/// # Panics
///
/// Where a patch will not save or load: a test that went on would read the instrument as it
/// opened and could pass for the wrong reason.
pub(super) fn two_patches(state: &mut Setting, second: Second) {
    state.patch_mut().transpose = semitones(-12);
    state
        .save_into("the one up top", None, Saving::New)
        .expect("a new name saves");
    state.patch_mut().transpose = semitones(5);
    if let Second::LoadedBelow = second {
        state
            .save_into("the one down below", None, Saving::New)
            .expect("a new name saves");
        state
            .load_saved(Side::Lower, "the one down below")
            .expect("the patch just saved loads");
    }
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    state
        .load_saved(Side::Upper, "the one up top")
        .expect("the patch just saved loads");
}

/// `state` shared between the commands, as the application holds it.
pub(super) fn shared(state: Setting) -> Held {
    Held(Arc::new(Mutex::new(state)))
}

/// `state` shared as [`shared`] does, and then out of reach of every command, as a command that
/// panicked while holding it leaves it.
pub(super) fn out_of_reach(state: Setting) -> Held {
    let held = shared(state);
    let holding = Arc::clone(&held.0);
    let panicked = std::thread::spawn(move || {
        let _taken = holding.lock().expect("nothing has held it yet");
        panic!("a command panics while it holds the setting, as this test intends");
    })
    .join();
    assert!(
        panicked.is_err() && held.0.is_poisoned(),
        "the command that held the setting panicked, so the setting is out of reach"
    );
    held
}

/// One split's patch as the settings file names it, `BANK/file`, or `None` where it has never been
/// named.
pub(super) fn name_of(state: &Setting, side: Side) -> Option<String> {
    state.splits[side].loaded.as_ref().map(ToString::to_string)
}

/// A patch directory of this test's own, prepared as the instrument prepares it on opening.
pub(super) fn patch_directory(named: &str) -> phaisor_test_support::Scratch {
    let place = phaisor_test_support::Scratch::new(&format!("ui-library-{named}"));
    phaisor_patch::banks::prepare(&place).expect("a patch directory can be prepared");
    place
}

/// Every patch file in a directory and below it, as the name inside it and its bytes, in order.
pub(super) fn every_file(under: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found: Vec<(String, Vec<u8>)> =
        phaisor_test_support::files_with_bytes_under(under, |path| {
            path.extension().is_some_and(|kind| kind == "phaisor")
        })
        .into_iter()
        .map(|(path, bytes)| {
            let inside = phaisor_patch::load_whole(&path)
                .ok()
                .and_then(|loaded| loaded.name)
                .unwrap_or_default();
            (inside, bytes)
        })
        .collect();
    found.sort();
    found
}

/// What one split's patch list shows, read from the screen the instrument would draw.
pub(super) fn listed(state: &mut Setting, side: Side) -> Vec<String> {
    state
        .list_for(side)
        .rows
        .listed
        .iter()
        .map(|row| row.name.clone())
        .collect()
}

/// The names a split's list was sent with, where the view carries its rows.
pub(super) fn names_sent(list: &SplitListView) -> Option<Vec<String>> {
    list.sent
        .as_ref()
        .map(|rows| rows.iter().map(|row| row.name.clone()).collect())
}

/// HOME's patches by name, in the order a list shows them: by file name.
pub(super) fn home_names() -> Vec<String> {
    let mut files: Vec<&str> = phaisor_patch::home::built_in()
        .iter()
        .map(|preset| preset.name)
        .collect();
    files.sort_unstable();
    files
        .iter()
        .map(|file| file.trim_end_matches(".phaisor").to_owned())
        .collect()
}

/// A synthetic DX7 bank of 32 voices under the names given, the rest named as placeholders.
///
/// Each voice sounds: operator 1, a carrier in all 32 algorithms, plays a sine at the key's pitch at
/// full output level, through an envelope that rises, holds while the key is down and falls, with
/// the pitch envelope flat. Everything else is zero. A voice that sounds is what lets a test that
/// compares two renders of it fail; two silences are equal whatever was imported. Operator 1's
/// rates are below the fastest ones, which an import reports as approximated, so these voices
/// import with nothing reported lost.
///
/// Each name gives its own voice, through an algorithm number derived from the name's characters,
/// because an import skips a voice it has already brought in whatever it is called. The names used
/// here differ in it; the same name in two banks is the same voice, which is what a repeat is.
pub(super) fn a_dx7_bank(names: &[&str]) -> Vec<u8> {
    /// Where operator 1's 17 packed bytes start: the six operators are packed from operator 6 down.
    const OPERATOR_1: usize = 5 * 17;
    let mut bank = vec![0xf0, 0x43, 0x00, 0x09, 0x20, 0x00];
    for slot in 0..32 {
        let mut voice = [0_u8; 128];
        // Rates, then levels: a fast rise to full level, held while the key is down, then a fall.
        voice[OPERATOR_1..OPERATOR_1 + 8].copy_from_slice(&[80, 80, 80, 70, 99, 99, 99, 0]);
        // Detune at its centre, 7, in the bits above rate scaling.
        voice[OPERATOR_1 + 12] = 7 << 3;
        // Full output level, and a frequency ratio of 1: coarse 1, in the bits above the mode.
        voice[OPERATOR_1 + 14] = 99;
        voice[OPERATOR_1 + 15] = 1 << 1;
        // The pitch envelope's four levels at 50, no change of pitch.
        voice[106..110].copy_from_slice(&[50; 4]);
        voice[117] = 24;
        let name = names.get(slot).copied().unwrap_or("----------");
        voice[110] =
            u8::try_from(name.bytes().map(u32::from).sum::<u32>() % 32).expect("under thirty-two");
        let mut label = [b' '; 10];
        for (at, byte) in label.iter_mut().zip(name.bytes()) {
            *at = byte;
        }
        voice[118..128].copy_from_slice(&label);
        bank.extend_from_slice(&voice);
    }
    bank.extend([0, 0xf7]);
    bank
}

/// A DX7 bank of thirty-two voices with every parameter drawn across its whole range, from a fixed
/// seed, so that a property checked on it is checked on settings nobody chose. The same bank, voice
/// for voice, as the patch crate's tests build under the same name.
pub(super) fn varied_bank() -> Vec<u8> {
    const VOICES: usize = 32;
    const OPERATORS: usize = 6;
    let mut seed = 0x5eed_u64;
    let mut draw = |most: u8| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        u8::try_from((seed >> 33) % (u64::from(most) + 1)).expect("at most the byte asked for")
    };
    let mut packed = Vec::with_capacity(VOICES * 128);
    for _ in 0..VOICES {
        for _ in 0..OPERATORS {
            for _ in 0..8 {
                packed.push(draw(99)); // four rates, four levels
            }
            packed.extend([draw(99), draw(99), draw(99)]); // break point and depths
            packed.push(draw(3) | (draw(3) << 2)); // curves
            packed.push(draw(7) | (draw(14) << 3)); // rate scaling and detune
            packed.push(draw(3) | (draw(7) << 2)); // amplitude modulation and velocity sensitivity
            packed.push(draw(99)); // output level
            packed.push(draw(1) | (draw(31) << 1)); // oscillator mode and coarse
            packed.push(draw(99)); // fine
        }
        for _ in 0..8 {
            packed.push(draw(99)); // pitch envelope
        }
        packed.push(draw(31)); // algorithm
        packed.push(draw(7) | (draw(1) << 3)); // feedback and oscillator key sync
        packed.extend([draw(99), draw(99), draw(99), draw(99)]); // LFO rate, delay and depths
        packed.push(draw(1) | (draw(5) << 1) | (draw(7) << 4)); // LFO sync, waveform, pitch sens
        packed.push(draw(48)); // transpose
        for _ in 0..10 {
            packed.push(b' ' + draw(b'~' - b' ')); // the name, in printable characters
        }
    }
    let checksum = packed
        .iter()
        .fold(0_u32, |total, byte| total + u32::from(*byte));
    let mut bank = vec![0xf0, 0x43, 0x00, 0x09, 0x20, 0x00];
    bank.extend_from_slice(&packed);
    bank.push(u8::try_from(checksum.wrapping_neg() & 0x7f).expect("seven bits fit in a byte"));
    bank.push(0xf7);
    bank
}

/// Every bank file in the DX7 bank collection, in sorted order.
pub(super) use phaisor_test_support::dx7_banks as the_dx7_collection;

/// One bank of the DX7 bank collection, by its path inside it.
///
/// # Panics
///
/// Where the collection or the bank is not there.
pub(super) fn a_bank_of_the_dx7_collection(inside: &str) -> Vec<u8> {
    let path = phaisor_test_support::dx7_collection().join(inside);
    std::fs::read(&path).unwrap_or_else(|fault| {
        panic!(
            "this test needs {}, from the DX7 bank collection, which would not read: {fault}",
            path.display()
        )
    })
}

/// The words a command's work leaves the page to say, as [`super::change`] turns them: what a test
/// of a refusal or a note compares.
pub(super) fn told(answer: impl super::said::Answer) -> Option<String> {
    answer.words()
}
