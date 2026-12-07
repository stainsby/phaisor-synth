//! Tests for the device lists of `CAP.UI.SETUP.DEVICES.CHOOSE`. Choosing a device is tested where
//! the program does it, with starting the instrument, in `run::setup`.

use super::what_this_machine_has;

/// Asking what the machine has always answers, whatever is attached.
///
/// It cannot assert that any device is present, which would fail on the machine with no devices
/// that criterion 6 of `ST.PLAY.04` concerns, so it asserts that the query returns and that no
/// device is offered under a blank name.
#[test]
fn asking_what_this_machine_has_always_answers() {
    let found = what_this_machine_has();
    println!(
        "this machine offers {} sound output(s) and {} keyboard(s)",
        found.outputs.len(),
        found.keyboards.len()
    );
    for name in found.outputs.iter().chain(found.keyboards.iter()) {
        assert!(
            !name.trim().is_empty(),
            "a device was offered under a blank name"
        );
    }
}
