// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! The settings language, read the way the program reads it.
//!
//! Guile is global and thread-affine, so this test binary has its own `main`
//! instead of libtest's worker threads: one runtime, one thread, and the same
//! order of reads a session performs.  What it asserts on is the contract
//! between `scheme/heill/config.scm` and `crate::screen`: the two are written by
//! different languages and neither compiler can check the other, so the shapes
//! are checked here.

use std::path::Path;
use std::process::ExitCode;

use heill::guile::Guile;
use heill::screen::{Action, Screen};
use heill::settings;

/// One check that ran, so the report says how many passed.
static mut PASSED: usize = 0;

fn check(name: &str, outcome: Result<(), String>) -> bool {
    match outcome {
        Ok(()) => {
            // The counter is the report's; a single-threaded harness is why it
            // is allowed to be touched without a lock.
            unsafe { PASSED += 1 };
            println!("ok   {name}");

            true
        }
        Err(message) => {
            println!("FAIL {name}\n     {message}");

            false
        }
    }
}

fn expect(name: &str, condition: bool, message: &str) -> bool {
    check(
        name,
        if condition {
            Ok(())
        } else {
            Err(message.to_owned())
        },
    )
}

fn main() -> ExitCode {
    let guile = match Guile::init(&settings::scheme_paths()) {
        Ok(guile) => guile,
        Err(error) => {
            eprintln!("the Scheme modules are unavailable: {error}");

            return ExitCode::FAILURE;
        }
    };

    let mut passed = true;

    passed &= built_in_screen(&guile);
    passed &= a_file_replaces_what_it_names(&guile);
    passed &= a_row_that_does_nothing_is_reported(&guile);
    passed &= a_link_row_carries_its_address(&guile);
    passed &= a_partial_file_keeps_the_built_in_words(&guile);
    passed &= the_behaviour_keys_decode(&guile);
    passed &= a_typo_is_reported_by_name(&guile);

    if passed {
        // SAFETY: read after every check has run, on the one thread there is.
        let count = unsafe { PASSED };

        println!("\n{count} passed");

        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The screen a machine with no settings file is greeted with.
fn built_in_screen(guile: &Guile) -> bool {
    let screen = match settings::built_in(guile) {
        Ok(screen) => screen,
        Err(message) => return expect("the built-in screen reads", false, &message),
    };

    let mut passed = true;

    passed &= expect(
        "the built-in screen is a greeting",
        screen.title == "Heill!",
        &format!("the title is {}", screen.title),
    );
    passed &= expect(
        "the built-in screen has rows",
        !screen.sections.is_empty(),
        "a screen with no row is a card nobody can act on",
    );
    passed &= expect(
        "the built-in screen has nothing to report",
        screen.warnings.is_empty(),
        &format!("warnings: {:?}", screen.warnings),
    );

    passed
}

/// A file's title and sections are the screen's.
fn a_file_replaces_what_it_names(guile: &Guile) -> bool {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let config = directory.path().join("settings.scm");

    if let Err(error) = std::fs::write(
        &config,
        "(use-modules (heill config))
         (heill! #:title \"Salve\"
                 #:sections (list (section #:title \"One\"
                                           #:rows (list (row #:label \"First\"
                                                              #:command \"true\")
                                                        (row #:label \"Second\"
                                                              #:command \"true\")))))",
    ) {
        return expect("the settings file is written", false, &error.to_string());
    }

    match settings::read(guile, &config) {
        Ok(screen) => {
            let mut passed = true;

            passed &= expect(
                "the file's title wins",
                screen.title == "Salve",
                &format!("the title is {}", screen.title),
            );
            passed &= expect(
                "the file's rows are drawn in order",
                screen
                    .sections
                    .first()
                    .map(|section| {
                        section
                            .rows
                            .iter()
                            .map(|row| row.label.as_str())
                            .collect::<Vec<_>>()
                            == ["First", "Second"]
                    })
                    .unwrap_or(false),
                "the two rows are First and Second, in that order",
            );

            passed
        }
        Err(message) => expect("the settings file reads", false, &message),
    }
}

/// A row that names no command and no address is left out, and said so.
fn a_row_that_does_nothing_is_reported(guile: &Guile) -> bool {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let config = directory.path().join("settings.scm");

    let _ = std::fs::write(
        &config,
        "(use-modules (heill config))
         (heill! #:sections (list (section #:title \"Half\"
                                           #:rows (list (row #:label \"Nowhere\")))))",
    );

    match settings::read(guile, &config) {
        Ok(screen) => {
            let mut passed = true;

            passed &= expect(
                "a row that does nothing is left out",
                screen.sections.is_empty(),
                "a section of no runnable row is not drawn",
            );
            passed &= expect(
                "the row that does nothing is reported",
                screen
                    .warnings
                    .iter()
                    .any(|warning| warning.contains("Nowhere")),
                &format!("warnings: {:?}", screen.warnings),
            );

            passed
        }
        Err(message) => expect("a half-written screen still reads", false, &message),
    }
}

/// `#:url` is an address, not a command.
fn a_link_row_carries_its_address(guile: &Guile) -> bool {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let config = directory.path().join("settings.scm");

    let _ = std::fs::write(
        &config,
        "(use-modules (heill config))
         (heill! #:sections (list (section #:rows (list (row #:label \"Docs\"
                                                               #:url \"https://guile.gnu.org/\")))))",
    );

    match settings::read(guile, &config) {
        Ok(screen) => expect(
            "a url row opens its address",
            screen
                .sections
                .first()
                .and_then(|section| section.rows.first())
                .map(|row| row.action.clone())
                == Some(Action::Uri("https://guile.gnu.org/".to_owned())),
            "the row's action is the address",
        ),
        Err(message) => expect("the link settings file reads", false, &message),
    }
}

/// A file that names one key keeps the built-in screen's other keys, and a read
/// after it starts from the built-in screen again.
fn a_partial_file_keeps_the_built_in_words(guile: &Guile) -> bool {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let config = directory.path().join("settings.scm");

    let _ = std::fs::write(
        &config,
        "(use-modules (heill config))
         (heill! #:greeting \"One line only\")",
    );

    let partial = settings::read(guile, &config);

    let passed = match partial {
        Ok(screen) => {
            let mut passed = true;

            passed &= expect(
                "a file that names one key keeps the rest",
                screen.greeting.as_deref() == Some("One line only"),
                &format!("the greeting is {:?}", screen.greeting),
            );
            passed &= expect(
                "and keeps the built-in rows",
                !screen.sections.is_empty(),
                "the sections should be the built-in ones",
            );

            passed
        }
        Err(message) => expect("the partial settings file reads", false, &message),
    };

    match settings::built_in(guile) {
        Ok(screen) => {
            passed
                & expect(
                    "the read after it starts from the built-in screen",
                    screen.greeting.as_deref() != Some("One line only"),
                    "reset-heill! should have cleared the file's words",
                )
        }
        Err(message) => expect("the built-in screen reads a second time", false, &message),
    }
}

/// A countdown, a badge, keywords and a one-time row: the keys the card's
/// behaviour is made of.
fn the_behaviour_keys_decode(guile: &Guile) -> bool {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let config = directory.path().join("settings.scm");

    let _ = std::fs::write(
        &config,
        "(use-modules (heill config))
         (heill! #:timeout 25
                 #:sections (list (section #:rows (list (row #:label \"Read me\"
                                                               #:command \"true\"
                                                               #:badge \"new\"
                                                               #:once #t
                                                               #:keywords (list \"docs\" \"help\"))))))",
    );

    match settings::read(guile, &config) {
        Ok(screen) => {
            let row = screen
                .sections
                .first()
                .and_then(|section| section.rows.first())
                .cloned();
            let mut passed = true;

            passed &= expect(
                "a timeout is seconds on the screen",
                screen.timeout == Some(25.0),
                &format!("the timeout is {:?}", screen.timeout),
            );
            passed &= expect(
                "a badge is drawn beside the label",
                row.as_ref().and_then(|row| row.badge.clone()).as_deref() == Some("new"),
                "the row should carry the badge it was given",
            );
            passed &= expect(
                "keywords are what the filter finds the row by",
                row.as_ref()
                    .map(|row| row.keywords == ["docs", "help"])
                    .unwrap_or(false),
                "the row should carry both keywords",
            );
            passed &= expect(
                "a one-time row says so",
                row.as_ref().map(|row| row.once).unwrap_or(false),
                "the row asked to be shown once",
            );

            passed
        }
        Err(message) => expect("the behaviour settings file reads", false, &message),
    }
}

/// A key nobody reads is named, because a typo is a setting doing nothing.
fn a_typo_is_reported_by_name(guile: &Guile) -> bool {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let config = directory.path().join("settings.scm");

    let _ = std::fs::write(
        &config,
        "(use-modules (heill config))
         (heill! #:acccent \"red\"
                 #:sections (list (section #:rows (list (row #:label \"A row\"
                                                               #:command \"true\"
                                                               #:bsage \"new\")))))",
    );

    match settings::read(guile, &config) {
        Ok(screen) => {
            let mut passed = true;

            passed &= expect(
                "a misspelt screen key is reported",
                screen
                    .warnings
                    .iter()
                    .any(|warning| warning.contains("acccent")),
                &format!("warnings: {:?}", screen.warnings),
            );
            passed &= expect(
                "a misspelt row key is reported too",
                screen
                    .warnings
                    .iter()
                    .any(|warning| warning.contains("bsage")),
                &format!("warnings: {:?}", screen.warnings),
            );

            passed
        }
        Err(message) => expect("a file with a typo still reads", false, &message),
    }
}

/// The paths a check can name, so a failure says which file it read.
#[allow(dead_code)]
fn named(path: &Path) -> String {
    path.display().to_string()
}

#[allow(dead_code)]
fn decoded(screen: &Screen) -> String {
    format!("{} with {} section(s)", screen.title, screen.sections.len())
}
