//! Tests of reading one voice of a bank: what is read, and that each failure names its cause once.

use phaisor_test_support::Scratch;

use super::{BankVoice, Voice, VoiceError};
use crate::command_line::in_full;

#[path = "../../tests/dx7_voice/mod.rs"]
pub(crate) mod dx7_voice;

/// A DX7 bank of 32 voices, each named `VOICE` and its number, as
/// [`dx7_voice::packed_bank`] writes them. The sweep's tests use it too.
pub(crate) fn a_bank() -> Vec<u8> {
    dx7_voice::packed_bank(|number| {
        format!("VOICE {number:<4}")
            .into_bytes()
            .try_into()
            .expect("a voice number of one or two digits makes a name of ten characters")
    })
}

fn voice(number: &str) -> Voice {
    number.parse().expect("a voice number in range")
}

/// The voice numbered `number`, 1 to 32. The sweep's tests use it.
pub(crate) fn voice_numbered(number: usize) -> Voice {
    Voice::new(number).expect("a voice of a bank")
}

/// The voice asked for is the one read: its name, and the patch it imports as.
#[test]
fn the_voice_asked_for_is_the_one_read() {
    let bank = a_bank();
    let read = BankVoice::of(&bank, voice("7")).expect("a well-formed voice reads");
    assert_eq!(read.name, "VOICE 7");
    assert_eq!(read.unpacked.algorithm, 1);
    let imported = phaisor_patch::dx7::import(&bank, 7).expect("the same voice imports");
    assert_eq!(
        format!("{:?}", read.patch),
        format!("{imported:?}"),
        "the patch is the importer's own"
    );
}

/// A file that is not a bank, and a file that cannot be read, are refused naming the file, with
/// the cause given once.
#[test]
fn a_bank_that_cannot_be_read_is_refused_naming_the_file() {
    let folder = Scratch::new("tooling-bank");
    let not_a_bank = folder.join("not-a-bank.syx");
    std::fs::write(&not_a_bank, b"this is not a bank").expect("the scratch folder is writable");
    let refused = BankVoice::read(&not_a_bank, voice("1")).expect_err("not a bank");
    assert!(matches!(refused.why, VoiceError::NotRead(_)));
    let said = in_full(&refused);
    println!("a person would be told: {said}");
    assert!(
        said.starts_with(&not_a_bank.display().to_string()),
        "{said}"
    );
    assert_eq!(said.matches("not a DX7 32-voice bank").count(), 1, "{said}");

    let missing = folder.join("missing.syx");
    let refused = BankVoice::read(&missing, voice("1")).expect_err("there is no file");
    assert!(matches!(refused.why, VoiceError::Unreadable(_)));
    let said = in_full(&refused);
    println!("a person would be told: {said}");
    assert!(said.contains("missing.syx: it cannot be read: "), "{said}");
}
