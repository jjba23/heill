// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! "Never show this again", and the way back - plus which rows have been read.
//!
//! The checkbox writes a marker, not a setting: the settings file belongs to
//! whatever renders it - a session's own module, a hand edit - and a program
//! that rewrote it would be a program fighting the thing that generated it.
//! What the answer actually is, then, is a fact about this machine's state,
//! which is why it lives under `$XDG_STATE_HOME/heill` beside the other state
//! this desktop remembers, and why deleting it is the whole of "show it again".
//!
//! The same directory holds the rows a settings file marked `#:once`: one label
//! per line in `used`, so the manual is offered on the first login and not on
//! the hundredth.  Both files are small text that explains itself, because a
//! person who finds them with `ls` should not have to read this source.

use std::path::{Path, PathBuf};

/// The state directory's name under `$XDG_STATE_HOME`.
const DIRECTORY: &str = "heill";

/// The marker that says the screen was dismissed.
const DISMISSED: &str = "dismissed";

/// The file that lists the one-time rows already run.
const USED: &str = "used";

/// What the dismissal marker says, so the file explains itself.
const NOTE: &str = "\
# heill wrote this when you ticked \"Never show this again\".
#
# Delete it, or run `heill --reset', and the welcome screen appears at your next
# login as it did on the first one.
";

/// Where the dismissal marker lives on this machine.
///
/// `HEILL_STATE_DIR` wins, then `$XDG_STATE_HOME/heill`, then
/// `~/.local/state/heill`.  A machine with none of the three falls back to the
/// working directory, which is a marker that is merely useless rather than a
/// welcome screen that cannot be dismissed.
pub fn marker_path() -> PathBuf {
    state_directory().join(DISMISSED)
}

/// Where the one-time rows already run are listed.
pub fn used_path() -> PathBuf {
    state_directory().join(USED)
}

fn state_directory() -> PathBuf {
    if let Some(directory) = std::env::var_os("HEILL_STATE_DIR").filter(|value| !value.is_empty()) {
        return PathBuf::from(directory);
    }

    state_home()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(DIRECTORY)
}

fn state_home() -> Option<PathBuf> {
    if let Some(directory) = std::env::var_os("XDG_STATE_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(directory));
    }

    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".local/state"))
}

/// Whether the screen was dismissed on this machine.
pub fn is_dismissed() -> bool {
    marker_path().is_file()
}

/// Write the marker; the screen does not appear at the next login.
pub fn dismiss() -> Result<PathBuf, String> {
    let path = marker_path();

    write(&path, NOTE.as_bytes())
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;

    Ok(path)
}

/// Delete the marker, and answer whether there was one.
pub fn reset() -> Result<bool, String> {
    remove(&marker_path())
}

/// Whether a one-time row has already been run on this machine.
pub fn is_used(label: &str) -> bool {
    read(&used_path())
        .map(|used| used.lines().any(|line| line == label))
        .unwrap_or(false)
}

/// Remember that a one-time row was run.
pub fn mark_used(label: &str) -> Result<(), String> {
    let path = used_path();

    if is_used(label) {
        return Ok(());
    }

    let mut used = read(&path).unwrap_or_default();

    if !used.is_empty() && !used.ends_with('\n') {
        used.push('\n');
    }

    used.push_str(label);
    used.push('\n');

    write(&path, used.as_bytes())
        .map_err(|error| format!("could not write {}: {error}", path.display()))
}

/// Forget every one-time row, and answer whether there were any.
pub fn reset_used() -> Result<bool, String> {
    remove(&used_path())
}

/// The label of a row in `used`, or `None` when the row is still on offer.
fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn write(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory)?;
    }

    std::fs::write(path, contents)
}

fn remove(path: &Path) -> Result<bool, String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("could not remove {}: {error}", path.display())),
    }
}

/// The marker in an explicit state directory, for a test or a session that
/// keeps its state somewhere of its own.
pub fn marker_in(state_directory: &Path) -> PathBuf {
    state_directory.join(DISMISSED)
}

/// The used-rows file in an explicit state directory.
pub fn used_in(state_directory: &Path) -> PathBuf {
    state_directory.join(USED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_is_named_for_what_it_remembers() {
        assert!(
            marker_path().ends_with("heill/dismissed"),
            "{:?}",
            marker_path()
        );
    }

    #[test]
    fn a_marker_in_a_directory_is_that_directorys_own() {
        let path = marker_in(Path::new("/tmp/heill-state"));

        assert_eq!(path, Path::new("/tmp/heill-state/dismissed"));
    }

    #[test]
    fn the_used_rows_live_beside_the_marker() {
        assert_eq!(
            used_in(Path::new("/tmp/heill-state")),
            Path::new("/tmp/heill-state/used")
        );
    }

    #[test]
    fn a_marker_that_is_not_there_is_not_a_dismissal() {
        let directory = tempfile::tempdir().expect("a temporary directory");

        assert!(!marker_in(directory.path()).is_file());
    }

    #[test]
    fn a_used_row_is_written_once_and_read_back_by_its_label() {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let path = used_in(directory.path());

        write(&path, b"").expect("an empty file");
        assert_eq!(read(&path).as_deref(), Some(""));

        let mut used = read(&path).unwrap_or_default();

        used.push_str("Read the manual\n");
        write(&path, used.as_bytes()).expect("one row");

        assert!(
            read(&path)
                .map(|used| used.lines().any(|line| line == "Read the manual"))
                .unwrap_or(false)
        );
    }
}
