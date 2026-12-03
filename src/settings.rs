// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! The screen's own settings: a Scheme file this program evaluates itself.
//!
//! A session that renders a settings file for heill and a person who writes one
//! by hand are the same input to this module: libguile evaluates
//! `$XDG_CONFIG_HOME/heill/settings.scm` (or `--config PATH`), `(heill config)`
//! builds the alist, and [`crate::screen::Screen`] decodes it.  No other program
//! has to be running for the welcome screen to appear.
//!
//! A missing settings file is not an error here: `(heill config)` carries its
//! own default screen, and that is what a machine shows on its first login.
//! A file that raises is an error, and it is reported with the offending form.
//!
//! Guile is global and thread-affine, so the runtime is not started here.  The
//! caller starts it once on the main thread ([`scheme_paths`] says where the
//! modules are found) and lends it.

use std::path::{Path, PathBuf};

use crate::guile::Guile;
use crate::screen::Screen;

/// The settings file a session renders and this program reads.
pub fn default_config_path() -> PathBuf {
    config_directory().join("heill/settings.scm")
}

/// `$XDG_CONFIG_HOME`, or `~/.config` when it is unset.
pub fn config_directory() -> PathBuf {
    if let Some(directory) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(directory);
    }

    if let Some(home) = std::env::var_os("HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(home).join(".config");
    }

    PathBuf::from(".")
}

/// The directories `(heill config)` may live in, most specific first.
///
/// Only paths the user or the installer chose: a packaged program must not load
/// whatever happens to sit beside the caller, and the working directory is never
/// one of them.  `HEILL_SCHEME_DIR` names a staged or development tree, the
/// executable's own prefix is where an install puts the module, a debug build
/// also finds the checkout, and the system path is the last resort.
pub fn scheme_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    if let Some(directory) = std::env::var_os("HEILL_SCHEME_DIR") {
        candidates.push(PathBuf::from(directory));
    }

    if let Ok(executable) = std::env::current_exe()
        && let Some(bin) = executable.parent()
        && let Some(prefix) = bin.parent()
    {
        candidates.push(prefix.join("share/guile/site/3.0"));
    }

    #[cfg(debug_assertions)]
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scheme"));

    candidates.push(PathBuf::from("/usr/share/guile/site/3.0"));

    let mut paths = Vec::new();

    for candidate in candidates {
        let directory = std::fs::canonicalize(&candidate).unwrap_or(candidate);

        if directory.is_dir() && !paths.contains(&directory) {
            paths.push(directory);
        }
    }

    paths
}

/// Read `config` and return the screen it describes.
pub fn read(guile: &Guile, config: &Path) -> Result<Screen, String> {
    if !config.is_file() {
        return Err(format!("no settings file at {}", config.display()));
    }

    guile
        .load(config)
        .map_err(|error| format!("could not read {}: {error}", config.display()))?;

    let entries = guile
        .snapshot()
        .map_err(|error| format!("could not read the screen: {error}"))?;

    Ok(Screen::from_alist(&entries))
}

/// The screen `(heill config)` draws when no file says otherwise.
pub fn built_in(guile: &Guile) -> Result<Screen, String> {
    let entries = guile
        .defaults()
        .map_err(|error| format!("could not read the built-in screen: {error}"))?;

    Ok(Screen::from_alist(&entries))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_config_path_is_under_the_config_directory() {
        let path = default_config_path();

        assert!(path.ends_with("heill/settings.scm"), "{}", path.display());
    }

    #[test]
    fn the_scheme_paths_never_include_the_working_directory() {
        for path in scheme_paths() {
            assert!(path.is_absolute(), "{} is relative", path.display());
        }
    }
}
