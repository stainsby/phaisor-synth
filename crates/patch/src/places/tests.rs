//! Tests for where the instrument keeps its files.

use std::ffi::OsString;
use std::path::Path;

use super::*;

/// With no XDG variable set, the three folders are the specification's defaults under the home
/// folder, and the patch directory is `patches` in the data folder.
#[test]
fn with_no_variables_the_folders_are_the_standard_defaults() {
    let home = Path::new("/home/someone");
    let places = Places::under(home, |_| None);
    assert_eq!(places.config, home.join(".config/phaisor-synth"));
    assert_eq!(places.data, home.join(".local/share/phaisor-synth"));
    assert_eq!(places.state, home.join(".local/state/phaisor-synth"));
    assert_eq!(
        places.patches(),
        home.join(".local/share/phaisor-synth/patches")
    );
}

/// Each XDG variable, where it names an absolute folder, moves its own folder and no other.
#[test]
fn each_variable_moves_its_own_folder() {
    let home = Path::new("/home/someone");
    let places = Places::under(home, |variable| match variable {
        "XDG_CONFIG_HOME" => Some(OsString::from("/elsewhere/config")),
        "XDG_DATA_HOME" => Some(OsString::from("/elsewhere/data")),
        "XDG_STATE_HOME" => Some(OsString::from("/elsewhere/state")),
        _ => None,
    });
    assert_eq!(places.config, Path::new("/elsewhere/config/phaisor-synth"));
    assert_eq!(places.data, Path::new("/elsewhere/data/phaisor-synth"));
    assert_eq!(places.state, Path::new("/elsewhere/state/phaisor-synth"));
}

/// As the XDG specification says, a variable that is empty or names a relative path is ignored.
#[test]
fn an_empty_or_relative_variable_is_ignored() {
    let home = Path::new("/home/someone");
    let places = Places::under(home, |variable| match variable {
        "XDG_CONFIG_HOME" => Some(OsString::new()),
        "XDG_DATA_HOME" => Some(OsString::from("relative/data")),
        _ => None,
    });
    assert_eq!(places.config, home.join(".config/phaisor-synth"));
    assert_eq!(places.data, home.join(".local/share/phaisor-synth"));
}
