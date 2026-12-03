// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! heill - a welcome screen for Wayland desktops.
//!
//! A session starts `heill` at login and gets one card: the wordmark, the
//! session's greeting, and the handful of things worth knowing on the first
//! day - where the manual is, which key opens the launcher, how to change the
//! palette - each one a row that does the thing it names.  The screen is
//! described by a Scheme file the program evaluates itself, so the material,
//! the words and the rows are the session's rather than this crate's.
//!
//! "Never show this again" is a marker under `$XDG_STATE_HOME`, not an edit of
//! that file: the settings belong to whatever renders them, and the answer to
//! "not at this login any more" belongs to the machine.  `heill --reset` is the
//! way back.
//!
//! The crate is a library as well as a program, because every part before the
//! widgets - the Guile boundary, the decode, the stylesheet, the state - is
//! worth a test without a display.

pub mod action;
pub mod dismiss;
pub mod guile;
pub mod screen;
pub mod settings;
pub mod skin;
pub mod style;
pub mod window;

/// The version this build reports.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The application id.  The welcome screen is not an exported service - a
/// session starts it and it ends when the card closes - but a GTK application
/// needs an id, and one that names this project is the honest one.
pub const APPLICATION_ID: &str = "org.jointhefreeworld.heill";
