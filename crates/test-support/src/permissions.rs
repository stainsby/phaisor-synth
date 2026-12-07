//! Setting a file's or a folder's permission mode in a test, and the condition a test that sets a
//! restrictive one depends on. Unix only, since the modes are Unix permission modes.

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::OnceLock;

use crate::Scratch;

/// Sets the permission mode of `path`, a file or a folder, following a symbolic link.
///
/// A test sets a mode that withholds reading or writing from the owner to see what the code under
/// test does when it is refused. Root, and any process holding `CAP_DAC_OVERRIDE`, is refused
/// nothing by a mode, so there such a test would fail on an assertion that blames the code, or pass
/// having checked less than it says. Before setting such a mode, this checks that a mode binds this
/// process, and where none does it panics, saying that the tests must be run as an ordinary user.
///
/// # Panics
///
/// Where `mode` withholds reading or writing from the owner and a permission mode does not bind
/// this process; and where the mode cannot be set.
pub fn set_mode(path: &Path, mode: u32) {
    refuse_unless_modes_bind(path, mode, modes_bind_this_process);
    apply(path, mode);
}

/// Panics, saying that the tests must be run as an ordinary user, where `mode` withholds reading or
/// writing from the owner and `binds` finds that a permission mode does not bind this process.
/// `binds` is asked only for such a mode.
fn refuse_unless_modes_bind(path: &Path, mode: u32, binds: impl FnOnce() -> bool) {
    assert!(
        mode & 0o600 == 0o600 || binds(),
        "the tests must be run as an ordinary user, not as root: this one sets {} to mode \
         {mode:03o} to see what is refused there, and a permission mode refuses this process \
         nothing",
        path.display()
    );
}

/// Whether a permission mode binds this process: whether it is refused the listing of a folder at
/// mode 000. Found once, by trying it.
fn modes_bind_this_process() -> bool {
    static BINDS: OnceLock<bool> = OnceLock::new();
    *BINDS.get_or_init(|| {
        let probe = Scratch::new("permission-modes");
        apply(&probe, 0o000);
        let binds = std::fs::read_dir(&*probe).is_err();
        apply(&probe, 0o755);
        binds
    })
}

/// Sets the permission mode of `path`, unchecked.
fn apply(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap_or_else(|why| {
        panic!(
            "{} could not be set to mode {mode:03o}: {why}",
            path.display()
        )
    });
}

#[cfg(test)]
mod tests {
    use core::cell::Cell;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use super::{apply, modes_bind_this_process, refuse_unless_modes_bind, set_mode};
    use crate::Scratch;

    /// The permission bits of `path`.
    fn mode_of(path: &Path) -> u32 {
        std::fs::metadata(path)
            .expect("the folder is there")
            .permissions()
            .mode()
            & 0o777
    }

    /// A folder set to mode 000 reads back as 000 and refuses this process its listing; set back to
    /// 755, it reads back as 755 and is listed. It is set back before anything is asserted, so that
    /// a failure leaves a folder that can be removed.
    ///
    /// Run as root, the first `set_mode` stops with the sentence
    /// [`a_restrictive_mode_is_refused_where_modes_do_not_bind`] pins, so this fails there rather
    /// than passing having checked less.
    #[test]
    fn a_folder_is_set_to_a_mode_and_back() {
        let folder = Scratch::new("permissions-set-and-back");
        set_mode(&folder, 0o000);
        let (locked, listed) = (mode_of(&folder), std::fs::read_dir(&*folder).is_ok());
        set_mode(&folder, 0o755);
        assert_eq!(
            locked, 0o000,
            "set to 000, the folder's mode read {locked:03o}"
        );
        assert!(!listed, "at mode 000 the folder was listed");
        assert_eq!(mode_of(&folder), 0o755, "set back to 755");
        assert!(
            std::fs::read_dir(&*folder).is_ok(),
            "set back to 755, the folder is listed"
        );
    }

    /// The probe answers what a folder at mode 000 does to this process, tried apart from it:
    /// refused its listing where a mode binds, and listed where none does.
    #[test]
    fn the_probe_answers_what_a_locked_folder_does() {
        let folder = Scratch::new("permissions-probe-tried");
        apply(&folder, 0o000);
        let refused = std::fs::read_dir(&*folder).is_err();
        apply(&folder, 0o755);
        assert_eq!(
            modes_bind_this_process(),
            refused,
            "the probe says a mode binds: {}; a folder at 000 refused its listing: {refused}",
            modes_bind_this_process()
        );
    }

    /// Where a mode does not bind, a mode withholding reading or writing from the owner is refused
    /// with the sentence that says why, naming the path and the mode.
    #[test]
    #[should_panic(
        expected = "the tests must be run as an ordinary user, not as root: this one sets \
                    /nowhere to mode 300"
    )]
    fn a_restrictive_mode_is_refused_where_modes_do_not_bind() {
        refuse_unless_modes_bind(Path::new("/nowhere"), 0o300, || false);
    }

    /// Only a mode withholding reading or writing from the owner asks whether a mode binds, and
    /// where one does, it is let through; a mode that leaves the owner both is let through without
    /// asking.
    #[test]
    fn only_a_restrictive_mode_asks_whether_modes_bind() {
        let asked = Cell::new(0);
        let binds = || {
            asked.set(asked.get() + 1);
            true
        };
        for mode in [0o600, 0o644, 0o700, 0o755, 0o777] {
            refuse_unless_modes_bind(Path::new("/nowhere"), mode, binds);
        }
        assert_eq!(asked.get(), 0, "a mode leaving the owner both asked");
        for mode in [0o000, 0o200, 0o300, 0o400, 0o444, 0o500, 0o555] {
            refuse_unless_modes_bind(Path::new("/nowhere"), mode, binds);
        }
        assert_eq!(asked.get(), 7, "each restrictive mode asks once");
    }
}
