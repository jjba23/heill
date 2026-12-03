// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! What a row does when it is activated.
//!
//! A row runs a command or opens an address, and this module is the only place
//! that knows how either reaches the session.  Both are started in a way that
//! leaves the screen free to close: the welcome screen is gone the moment a row
//! is chosen, and what it opened has to outlive it.

use std::os::unix::process::CommandExt;
use std::process::Command;

use crate::screen::Action;

/// Run `action`, or say why it could not be started.
///
/// A command is handed to `sh -c` - it is a shell line by contract, which is
/// what lets a settings file write `command -v foo || exec bar` - and put in a
/// session of its own with `setsid`, so closing the welcome screen does not
/// take the program it started with it.  An address goes to the desktop's
/// default handler through GIO: `$BROWSER`, `xdg-open` and the portal are all
/// answers that handler already knows and this program does not.
pub fn run(action: &Action) -> Result<(), String> {
    match action {
        Action::Command(command) => spawn(command),
        Action::Uri(uri) => open(uri),
    }
}

fn spawn(command: &str) -> Result<(), String> {
    let mut child = Command::new("sh");

    child.arg("-c").arg(command);

    // SAFETY: `setsid` is async-signal-safe, takes no argument and touches no
    // memory of this process; the closure runs in the child between fork and
    // exec, which is the one place it is allowed.
    unsafe {
        child.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }

            Ok(())
        });
    }

    child
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("could not run {command}: {error}"))
}

fn open(uri: &str) -> Result<(), String> {
    if !has_scheme(uri) {
        return Err(format!(
            "{uri} is not an address; a link names a scheme, such as https:"
        ));
    }

    gio::AppInfo::launch_default_for_uri(uri, None::<&gio::AppLaunchContext>)
        .map_err(|error| format!("could not open {uri}: {error}"))
}

/// Whether `text` starts with a URI scheme.
///
/// The check is not cosmetic: `launch_default_for_uri` reads the part before
/// the colon as the handler's realm, so a settings file that wrote a bare path
/// is a link the desktop cannot answer.
pub fn has_scheme(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once(':') else {
        return false;
    };

    !scheme.is_empty()
        && scheme
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
        && scheme.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_names_its_scheme() {
        assert!(has_scheme("https://guile.gnu.org/"));
        assert!(has_scheme("file:///home/me/notes.org"));
        assert!(has_scheme("mailto:me@example.org"));
    }

    #[test]
    fn a_bare_path_is_not_an_address() {
        assert!(!has_scheme("/home/me/notes.org"));
        assert!(!has_scheme("notes.org"));
        assert!(!has_scheme(":nothing"));
        assert!(!has_scheme("1http://example.org"));
    }

    #[test]
    fn a_row_whose_address_has_no_scheme_says_so_instead_of_opening_nothing() {
        let error = run(&Action::Uri("settings.scm".to_owned())).unwrap_err();

        assert!(error.contains("is not an address"), "{error}");
    }
}
