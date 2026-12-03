// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! The screen a settings file describes, decoded into Rust before a widget is
//! built.
//!
//! The decoding is total and the errors are the configuration's: a row that
//! names no command and no address is left out and reported in
//! [`Screen::warnings`], because a welcome screen is the first thing a session
//! shows and it must appear even when one line of its settings is wrong.  What
//! it must not do is draw a row that does nothing.
//!
//! The shapes are the ones `scheme/heill/config.scm` builds, and every default
//! here is a value that file holds, so a settings file that names one key
//! changes one thing.

use crate::guile::SchemeValue;
use crate::skin::Skin;

/// The narrowest and shortest a card is allowed to be, and the widest and
/// tallest: a welcome screen that fills the output is a screen nobody can read
/// past, and one narrower than this wraps its own title.
const MIN_WIDTH: i64 = 420;
const MAX_WIDTH: i64 = 1600;
const MIN_HEIGHT: i64 = 320;
const MAX_HEIGHT: i64 = 1400;

#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// The wordmark at the top of the card.
    pub title: String,
    /// The line under it, at reading size.
    pub greeting: Option<String>,
    /// The line under that, small and quiet.
    pub subtitle: Option<String>,
    /// The material the card is drawn with.
    pub skin: Skin,
    /// The card's sections, in the order the file named them.
    pub sections: Vec<Section>,
    /// The footer checkbox's label; `None` draws no checkbox at all.
    pub dismiss: Option<String>,
    /// The footer button's label.
    pub close: String,
    /// Whether a session should draw this screen at login at all.  `#f` is a
    /// settings file that says "not for this machine", which is a different
    /// answer from the checkbox: one is a render, the other is a state file.
    pub show_at_login: bool,
    /// The card's widest, in pixels.
    pub width: i32,
    /// The card's tallest, in pixels.
    pub height: i32,
    /// Rules appended after the built-in stylesheet.
    pub extra_css: String,
    /// What the file asked for that a screen cannot draw, one line each.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// The heading above the rows; `None` draws the rows under no heading.
    pub title: Option<String>,
    /// A sentence under the heading, explaining what the group is for.
    pub description: Option<String>,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// What the row says it does.
    pub label: String,
    /// The chord that does the same thing from the keyboard, shown as a keycap.
    pub hint: Option<String>,
    /// One line under the label.
    pub description: Option<String>,
    /// A symbolic icon name, drawn before the label when the theme has it.
    pub icon: Option<String>,
    pub action: Action,
}

/// What a row does when it is activated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A shell command, run detached with `sh -c`.
    Command(String),
    /// An address handed to the desktop's default handler.
    Uri(String),
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            title: "Heill!".to_owned(),
            greeting: None,
            subtitle: None,
            skin: Skin::default(),
            sections: Vec::new(),
            dismiss: Some("Never show this again".to_owned()),
            close: "Let's go".to_owned(),
            show_at_login: true,
            width: 780,
            height: 760,
            extra_css: String::new(),
            warnings: Vec::new(),
        }
    }
}

impl Screen {
    /// Decode the alist `(heill-snapshot->alist)` returned.
    pub fn from_alist(entries: &[(String, SchemeValue)]) -> Self {
        let mut screen = Self::default();

        if let Some(text) = text_of(entries, "title") {
            screen.title = text;
        }

        screen.greeting = text_of(entries, "greeting");
        screen.subtitle = text_of(entries, "subtitle");

        if let Some(alist) = alist_of(entries, "skin") {
            screen.skin = Skin::from_alist(alist);
        }

        // `#f` is a settings file saying it wants no checkbox, which is not the
        // same thing as saying nothing.
        match value_of(entries, "dismiss") {
            Some(SchemeValue::Bool(false)) => screen.dismiss = None,
            Some(SchemeValue::Text(label)) if !label.trim().is_empty() => {
                screen.dismiss = Some(label.clone());
            }
            _ => {}
        }

        if let Some(text) = text_of(entries, "close") {
            screen.close = text;
        }

        if let Some(SchemeValue::Bool(show)) = value_of(entries, "show_at_login") {
            screen.show_at_login = *show;
        }

        if let Some(width) = integer_of(entries, "width") {
            screen.width = width.clamp(MIN_WIDTH, MAX_WIDTH) as i32;
        }

        if let Some(height) = integer_of(entries, "height") {
            screen.height = height.clamp(MIN_HEIGHT, MAX_HEIGHT) as i32;
        }

        if let Some(css) = text_of(entries, "extra_css") {
            screen.extra_css = css;
        }

        let sections = match value_of(entries, "sections") {
            Some(SchemeValue::List(sections)) => Some(sections),
            _ => None,
        };
        let mut warnings = Vec::new();

        screen.sections = sections_of(sections, &mut warnings);

        if screen.sections.is_empty() {
            warnings.push(
                "no section has a row with a command or an address; the card shows its title alone"
                    .to_owned(),
            );
        }

        screen.warnings = warnings;

        screen
    }
}

/// The sections of a decoded screen, and one warning per section or row that a
/// card cannot draw.
fn sections_of(sections: Option<&Vec<SchemeValue>>, warnings: &mut Vec<String>) -> Vec<Section> {
    let Some(sections) = sections else {
        return Vec::new();
    };

    let mut decoded = Vec::new();

    for (index, section) in sections.iter().enumerate() {
        let SchemeValue::Alist(entries) = section else {
            warnings.push(format!(
                "sections[{index}] is not a (section ...) and was left out"
            ));

            continue;
        };

        let rows = rows_of(entries, index, warnings);

        if rows.is_empty() {
            warnings.push(format!(
                "sections[{index}] has no row a card can draw and was left out"
            ));

            continue;
        }

        decoded.push(Section {
            title: text_of(entries, "title"),
            description: text_of(entries, "description"),
            rows,
        });
    }

    decoded
}

/// The rows of one section.
fn rows_of(
    entries: &[(String, SchemeValue)],
    section: usize,
    warnings: &mut Vec<String>,
) -> Vec<Row> {
    let Some(SchemeValue::List(rows)) = value_of(entries, "rows") else {
        return Vec::new();
    };

    let mut decoded = Vec::new();

    for (index, row) in rows.iter().enumerate() {
        let SchemeValue::Alist(entries) = row else {
            warnings.push(format!(
                "sections[{section}].rows[{index}] is not a (row ...) and was left out"
            ));

            continue;
        };

        let label = text_of(entries, "label").unwrap_or_default();
        let action = action_of(entries);

        if label.trim().is_empty() {
            warnings.push(format!(
                "sections[{section}].rows[{index}] has no label and was left out"
            ));

            continue;
        }

        let Some(action) = action else {
            warnings.push(format!(
                "sections[{section}].rows[{index}] ({label}) has no command and no url, and was left out"
            ));

            continue;
        };

        decoded.push(Row {
            label,
            hint: text_of(entries, "hint"),
            description: text_of(entries, "description"),
            icon: text_of(entries, "icon"),
            action,
        });
    }

    decoded
}

/// What a row's own keys say it does.  `command` wins over `url`, because a
/// settings file that names both has said which one it meant.
fn action_of(entries: &[(String, SchemeValue)]) -> Option<Action> {
    if let Some(command) = text_of(entries, "command")
        && !command.trim().is_empty()
    {
        return Some(Action::Command(command));
    }

    if let Some(address) = text_of(entries, "url")
        && !address.trim().is_empty()
    {
        return Some(Action::Uri(address));
    }

    None
}

impl Action {
    /// What this action is, for a printed line: `run …` or `open …`.
    pub fn describe(&self) -> String {
        match self {
            Action::Command(command) => format!("run {command}"),
            Action::Uri(uri) => format!("open {uri}"),
        }
    }
}

fn value_of<'a>(entries: &'a [(String, SchemeValue)], key: &str) -> Option<&'a SchemeValue> {
    entries
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

fn text_of(entries: &[(String, SchemeValue)], key: &str) -> Option<String> {
    match value_of(entries, key) {
        Some(SchemeValue::Text(text)) if !text.trim().is_empty() => Some(text.clone()),
        _ => None,
    }
}

fn alist_of<'a>(
    entries: &'a [(String, SchemeValue)],
    key: &str,
) -> Option<&'a [(String, SchemeValue)]> {
    match value_of(entries, key) {
        Some(SchemeValue::Alist(alist)) => Some(alist),
        _ => None,
    }
}

fn integer_of(entries: &[(String, SchemeValue)], key: &str) -> Option<i64> {
    match value_of(entries, key) {
        Some(SchemeValue::Integer(value)) => Some(*value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> SchemeValue {
        SchemeValue::Text(value.to_owned())
    }

    fn command_row(label: &str) -> SchemeValue {
        SchemeValue::Alist(vec![
            ("label".to_owned(), text(label)),
            ("command".to_owned(), text("true")),
        ])
    }

    fn section(label: &str, rows: Vec<SchemeValue>) -> SchemeValue {
        SchemeValue::Alist(vec![
            ("title".to_owned(), text(label)),
            ("rows".to_owned(), SchemeValue::List(rows)),
        ])
    }

    #[test]
    fn sections_and_rows_keep_the_order_the_file_named_them_in() {
        let screen = Screen::from_alist(&[
            ("title".to_owned(), text("Heill!")),
            (
                "sections".to_owned(),
                SchemeValue::List(vec![
                    section("Start here", vec![command_row("Open the launcher")]),
                    section("Then read", vec![command_row("The manual")]),
                ]),
            ),
        ]);

        assert_eq!(screen.title, "Heill!");
        assert_eq!(screen.sections.len(), 2);
        assert_eq!(
            screen.sections[0].rows[0].label, "Open the launcher",
            "the first section keeps its row"
        );
        assert_eq!(screen.sections[1].title.as_deref(), Some("Then read"));
        assert!(screen.warnings.is_empty());
    }

    #[test]
    fn a_command_row_runs_and_a_url_row_opens() {
        let screen = Screen::from_alist(&[(
            "sections".to_owned(),
            SchemeValue::List(vec![section(
                "Links",
                vec![
                    command_row("Palette"),
                    SchemeValue::Alist(vec![
                        ("label".to_owned(), text("The manual")),
                        ("url".to_owned(), text("https://wiki.gnu.org/")),
                    ]),
                ],
            )]),
        )]);

        let rows = &screen.sections[0].rows;

        assert_eq!(rows[0].action, Action::Command("true".to_owned()));
        assert_eq!(
            rows[1].action,
            Action::Uri("https://wiki.gnu.org/".to_owned())
        );
    }

    #[test]
    fn a_row_that_does_nothing_is_left_out_and_reported() {
        let screen = Screen::from_alist(&[(
            "sections".to_owned(),
            SchemeValue::List(vec![section(
                "Links",
                vec![
                    SchemeValue::Alist(vec![("label".to_owned(), text("A dead row"))]),
                    command_row("Live"),
                ],
            )]),
        )]);

        assert_eq!(screen.sections[0].rows.len(), 1);
        assert_eq!(screen.sections[0].rows[0].label, "Live");
        assert_eq!(screen.warnings.len(), 1, "{:?}", screen.warnings);
        assert!(
            screen.warnings[0].contains("A dead row"),
            "{}",
            screen.warnings[0]
        );
    }

    #[test]
    fn a_row_without_an_icon_or_a_hint_is_still_a_row() {
        let screen = Screen::from_alist(&[(
            "sections".to_owned(),
            SchemeValue::List(vec![section("Start", vec![command_row("Alone")])]),
        )]);

        assert_eq!(screen.sections[0].rows[0].icon, None);
        assert_eq!(screen.sections[0].rows[0].hint, None);
    }

    #[test]
    fn a_card_that_says_nothing_is_the_built_in_one() {
        let screen = Screen::from_alist(&[]);

        assert_eq!(screen.title, Screen::default().title);
        assert_eq!(screen.skin, Skin::default());
        assert_eq!(screen.width, 780);
        assert_eq!(
            screen.warnings.len(),
            1,
            "a screen with no row is worth one word"
        );
    }

    #[test]
    fn a_width_outside_the_card_is_clamped() {
        let screen = Screen::from_alist(&[("width".to_owned(), SchemeValue::Integer(4000))]);

        assert_eq!(screen.width, MAX_WIDTH as i32);
    }

    #[test]
    fn a_dismiss_of_false_draws_no_checkbox() {
        let screen = Screen::from_alist(&[("dismiss".to_owned(), SchemeValue::Bool(false))]);

        assert_eq!(screen.dismiss, None);
    }

    #[test]
    fn an_empty_screen_says_so_once() {
        let screen = Screen::from_alist(&[("title".to_owned(), text("Hello"))]);

        assert_eq!(screen.warnings.len(), 1, "{:?}", screen.warnings);
    }
}
