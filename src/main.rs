// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! The `heill` program: the welcome screen as its own process.
//!
//! A session starts it at login with nothing to say, and it says the screen
//! `$XDG_CONFIG_HOME/heill/settings.scm` describes - or the one `(heill config)`
//! carries, on a machine that has not rendered a settings file yet.  The verbs
//! that are not a run are the ones a person and an installer need:
//!
//! ```text
//! heill                     the screen, unless it was dismissed
//! heill --show              the screen, dismissed or not
//! heill --dismiss           never show it at login again
//! heill --reset             show it at login again
//! heill --reset-used        offer the one-time rows again
//! heill --print-config      what the settings decode into, without a display
//! heill --check-config      read the settings and report what a card cannot draw
//! heill --dump-default-config
//!                           print a complete settings file to start from
//! ```
//!
//! Dismissal and the rows that asked to be shown once are state, not
//! configuration: they live in [`heill::dismiss`], which is why `--dismiss`,
//! `--reset` and `--reset-used` are the whole of it and why a render of the
//! settings file never undoes any of them.

use std::cell::Cell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

use heill::guile::Guile;
use heill::screen::{Action, Screen};
use heill::{VERSION, action, dismiss, settings, window};

/// The settings file `--dump-default-config` prints.  It is the same file the
/// documentation shows, compiled in so the program can hand a person a
/// settings file without a checkout of this repository.
const DEFAULT_CONFIG: &str = include_str!("../scheme/heill/default-config.scm");

const USAGE: &str = "\
Usage: heill [OPTIONS]

A welcome screen for Wayland desktops.  A session starts it at login and it
reads its own Scheme settings:

  --config FILE          this program's own Scheme settings
                         (default: $XDG_CONFIG_HOME/heill/settings.scm)
  --show                 show the screen even if it was dismissed
  --dismiss              never show the screen at login again
  --reset                show the screen at login again
  --reset-used           offer the rows that asked to be shown once again
  --print-config         print the decoded screen and exit, without a display
  --check-config         report what a card cannot draw; exits non-zero on a
                         finding
  --dump-default-config  print a complete settings file to start from
  --version              print the version and exit
  --help                 print this help and exit

The screen's rows run the commands and open the addresses the settings file
names.  Type to filter, the arrows move, Enter runs and Esc closes; a row the
settings mark as one-time is not offered again once it has been run.
`HEILL_SCHEME_DIR` names the directory (heill config) is read from, and
`HEILL_STATE_DIR` where the dismissed marker and the used rows are kept.";

fn main() -> ExitCode {
    let options = match parse_arguments(std::env::args().skip(1)) {
        Ok(Invocation::Run(options)) => options,
        Ok(Invocation::Help) => {
            println!("{USAGE}");

            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Version) => {
            println!("heill {VERSION}");

            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("heill: {message}");
            eprintln!("\n{USAGE}");

            return ExitCode::FAILURE;
        }
    };

    if options.dump {
        print!("{DEFAULT_CONFIG}");

        return ExitCode::SUCCESS;
    }

    if options.dismiss {
        return match dismiss::dismiss() {
            Ok(path) => {
                println!(
                    "heill: dismissed; delete {} or run `heill --reset'",
                    path.display()
                );

                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("heill: {error}");

                ExitCode::FAILURE
            }
        };
    }

    if options.reset {
        return match dismiss::reset() {
            Ok(true) => {
                println!("heill: the welcome screen appears at your next login");

                ExitCode::SUCCESS
            }
            Ok(false) => {
                println!("heill: the welcome screen was not dismissed on this machine");

                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("heill: {error}");

                ExitCode::FAILURE
            }
        };
    }

    if options.reset_used {
        return match dismiss::reset_used() {
            Ok(true) => {
                println!("heill: the rows that asked to be shown once are on offer again");

                ExitCode::SUCCESS
            }
            Ok(false) => {
                println!("heill: no one-time row had been run on this machine");

                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("heill: {error}");

                ExitCode::FAILURE
            }
        };
    }

    if options.print || options.check {
        return inspect(&options);
    }

    run(&options)
}

/// What this invocation asked for.
enum Invocation {
    Run(Options),
    Help,
    Version,
}

struct Options {
    config: PathBuf,
    config_named: bool,
    show: bool,
    dismiss: bool,
    reset: bool,
    reset_used: bool,
    print: bool,
    check: bool,
    dump: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            config: settings::default_config_path(),
            config_named: false,
            show: false,
            dismiss: false,
            reset: false,
            reset_used: false,
            print: false,
            check: false,
            dump: false,
        }
    }
}

fn parse_arguments(args: impl Iterator<Item = String>) -> Result<Invocation, String> {
    let mut options = Options::default();
    let mut args = args.peekable();

    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--config" => {
                let path = args
                    .next()
                    .ok_or_else(|| "--config wants a file".to_owned())?;

                options.config = PathBuf::from(path);
                options.config_named = true;
            }
            "--show" | "--force" => options.show = true,
            "--dismiss" => options.dismiss = true,
            "--reset" => options.reset = true,
            "--reset-used" => options.reset_used = true,
            "--print-config" | "--print" => options.print = true,
            "--check-config" | "--check" => options.check = true,
            "--dump-default-config" => options.dump = true,
            "--version" | "-v" => return Ok(Invocation::Version),
            "--help" | "-h" => return Ok(Invocation::Help),
            other if other.starts_with("--config=") => {
                options.config = PathBuf::from(&other["--config=".len()..]);
                options.config_named = true;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }

    // The verbs that answer and exit do not need a screen, so asking for two of
    // them at once is a mistake worth naming rather than an order to guess.
    let verbs = [
        options.dismiss,
        options.reset,
        options.reset_used,
        options.print,
        options.check,
        options.dump,
    ]
    .iter()
    .filter(|asked| **asked)
    .count();

    if verbs > 1 {
        return Err(
            "name one of --dismiss, --reset, --reset-used, --print-config, --check-config \
             and --dump-default-config"
                .to_owned(),
        );
    }

    if verbs == 1 && options.show {
        return Err("--show shows the screen; it does not go with a verb that exits".to_owned());
    }

    Ok(Invocation::Run(options))
}

/// `--print-config` and `--check-config`: the decode, without a display.
fn inspect(options: &Options) -> ExitCode {
    let guile = start_guile();
    let screen = match read_screen(guile.as_deref(), options) {
        Ok(screen) => screen,
        Err(message) => {
            eprintln!("heill: {message}");

            return ExitCode::FAILURE;
        }
    };

    if options.check {
        return check(screen);
    }

    print_screen(&screen, options);

    ExitCode::SUCCESS
}

/// The one Guile runtime, started on the main thread.
///
/// Guile is global and thread-affine: a handle is started once, kept for as long
/// as the card may reload itself, and handed to every read.
fn start_guile() -> Option<Rc<Guile>> {
    match Guile::init(&settings::scheme_paths()) {
        Ok(guile) => Some(Rc::new(guile)),
        Err(error) => {
            eprintln!("heill: the (heill config) module is unavailable ({error})");

            None
        }
    }
}

/// The screen, read from `options.config` or, when that file is absent and was
/// not named, from the module's own defaults.
fn read_screen(guile: Option<&Guile>, options: &Options) -> Result<Screen, String> {
    let guile = guile.ok_or_else(|| {
        "the settings cannot be read because Guile did not start; is guile-3.0 installed?"
            .to_owned()
    })?;

    if options.config.is_file() {
        return settings::read(guile, &options.config);
    }

    if options.config_named {
        return Err(format!("no settings file at {}", options.config.display()));
    }

    settings::built_in(guile)
}

/// What the settings decode into, in the order a person reads it.
fn print_screen(screen: &Screen, options: &Options) {
    let source = if options.config.is_file() {
        options.config.display().to_string()
    } else {
        format!(
            "the built-in screen ({} is not a file)",
            options.config.display()
        )
    };

    println!("heill {VERSION} \u{b7} {source}");
    println!();
    println!("  {}", screen.title);

    if let Some(greeting) = &screen.greeting {
        println!("  {greeting}");
    }

    if let Some(subtitle) = &screen.subtitle {
        println!("  {subtitle}");
    }

    println!(
        "  skin: background {} \u{b7} accent {} \u{b7} radius {} \u{b7} opacity {}",
        screen.skin.background, screen.skin.accent, screen.skin.radius, screen.skin.opacity
    );
    println!(
        "  {}x{} \u{b7} dismiss {} \u{b7} close {}",
        screen.width,
        screen.height,
        screen.dismiss.as_deref().unwrap_or("(no checkbox)"),
        screen.close
    );

    if let Some(seconds) = screen.timeout {
        println!("  closes {seconds:.0}s after it appears, unless a hand stops it");
    }

    for section in &screen.sections {
        println!();

        if let Some(title) = &section.title {
            println!("  {title}");

            if let Some(description) = &section.description {
                println!("    {description}");
            }
        }

        for row in &section.rows {
            let hint = row
                .hint
                .as_ref()
                .map(|hint| format!("[{hint}] "))
                .unwrap_or_default();
            let badge = row
                .badge
                .as_ref()
                .map(|badge| format!(" ({badge})"))
                .unwrap_or_default();
            let once = if row.once { " \u{b7} once" } else { "" };

            println!(
                "    {hint}{}{badge}  \u{2014} {}{once}",
                row.label,
                row.action.describe()
            );
        }
    }

    let used = screen
        .rows()
        .filter(|row| row.once && dismiss::is_used(&row.label))
        .count();

    if used > 0 {
        println!();
        println!("  {used} one-time row(s) already run; `heill --reset-used' offers them again");
    }

    for warning in &screen.warnings {
        eprintln!("heill: {warning}");
    }
}

/// `--check-config`: everything a card cannot draw, and an exit code that says
/// whether anything was found.
///
/// A one-time row that has already been run is not a finding: it is the state
/// the file asked for, and the report says so on stdout beside the counts.
fn check(screen: Screen) -> ExitCode {
    let rows = screen.row_count();
    let mut findings = screen.warnings.clone();

    for row in screen.rows() {
        if let Action::Uri(uri) = &row.action
            && !action::has_scheme(uri)
        {
            findings.push(format!(
                "{} opens {uri}, which names no scheme and cannot be opened",
                row.label
            ));
        }
    }

    println!(
        "heill {VERSION}: {} section(s), {rows} row(s)",
        screen.sections.len()
    );

    for row in screen.rows() {
        if row.once && dismiss::is_used(&row.label) {
            println!(
                "  {}: shown once already, so this machine is not offered it; `heill --reset-used' brings it back",
                row.label
            );
        }
    }

    if findings.is_empty() {
        println!("the settings decode into a screen every row of which can run");

        return ExitCode::SUCCESS;
    }

    for finding in &findings {
        eprintln!("heill: {finding}");
    }

    ExitCode::FAILURE
}

/// The screen itself.
fn run(options: &Options) -> ExitCode {
    let guile = start_guile();

    let screen = match read_screen(guile.as_deref(), options) {
        Ok(screen) => screen,
        Err(message) => {
            // A session's first screen is not the place to be silent about a
            // settings file: the reason goes to the session log, and the card
            // still appears, with the module's own greeting and no rows.
            eprintln!("heill: {message}");

            Screen::default()
        }
    };

    if !options.show {
        if !screen.show_at_login {
            return ExitCode::SUCCESS;
        }

        if dismiss::is_dismissed() {
            return ExitCode::SUCCESS;
        }
    }

    // A one-time row that has been run is not offered again; the answer is
    // state, so it is applied here rather than in the decode.
    let screen = screen.without_used(dismiss::is_used);
    let config = options.config.clone();

    let application = gtk::Application::builder()
        .application_id(heill::APPLICATION_ID)
        .build();
    let started = Cell::new(false);

    application.connect_activate(move |application| {
        // The program parses its own flags, so the only thing that can activate
        // it twice is GTK or a second `heill` on the bus; a second pass would
        // build the card again.
        if started.replace(true) {
            if let Some(window) = application.active_window() {
                window.present();
            }

            return;
        }

        window::build(application, screen.clone(), config.clone(), guile.clone()).present();
    });

    // GTK is given a name and nothing else: handed the real argv it would try
    // to read `--config` as one of its own options and fail.
    application.run_with_args(&["heill"]).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn a_bare_run_shows_the_screen() {
        let Ok(Invocation::Run(options)) = parse_arguments(arguments("").into_iter()) else {
            panic!("a bare run is a run");
        };

        assert!(!options.show);
        assert!(!options.dismiss);
        assert!(options.config.ends_with("heill/settings.scm"));
    }

    #[test]
    fn a_named_config_is_read_from_where_it_was_named() {
        let Ok(Invocation::Run(options)) =
            parse_arguments(arguments("--config /tmp/heill.scm").into_iter())
        else {
            panic!("a config is still a run");
        };

        assert_eq!(options.config, PathBuf::from("/tmp/heill.scm"));
        assert!(options.config_named);
    }

    #[test]
    fn two_verbs_at_once_are_refused() {
        let outcome = parse_arguments(arguments("--dismiss --reset").into_iter());

        assert!(outcome.is_err(), "two verbs have no order");
    }

    #[test]
    fn a_verb_and_show_are_refused() {
        let outcome = parse_arguments(arguments("--show --dismiss").into_iter());

        assert!(outcome.is_err(), "--show does not go with --dismiss");
    }

    #[test]
    fn an_unknown_option_says_so() {
        let outcome = parse_arguments(arguments("--polish").into_iter());

        assert!(matches!(outcome, Err(message) if message.contains("--polish")));
    }

    #[test]
    fn the_used_rows_have_a_verb_of_their_own() {
        let Ok(Invocation::Run(options)) = parse_arguments(arguments("--reset-used").into_iter())
        else {
            panic!("--reset-used is a run of one verb");
        };

        assert!(options.reset_used);
    }

    #[test]
    fn the_shipped_example_config_is_a_settings_file() {
        assert!(DEFAULT_CONFIG.contains("(use-modules (heill config))"));
        assert!(DEFAULT_CONFIG.contains("(heill!"));
    }
}
