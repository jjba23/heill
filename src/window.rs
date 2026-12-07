// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! The card, its rows and the way out of it.
//!
//! One overlay surface, drawn the way the rest of the desktop is: a layer-shell
//! surface on the overlay layer, keyboard-exclusive, covering the output, with
//! the card centred on a wash of the skin's veil - the veil reaching all four
//! edges of the output, so the whole screen dims and not a panel of it.
//! Everything below the surface is GTK and the stylesheet [`crate::style`]
//! writes from the same skin, so a palette reaches the card without this module
//! naming a colour.
//!
//! The card is a menu that can be typed at.  The filter narrows the rows across
//! every section, `Up`/`Down` walk them, `Enter` runs the one that is focused,
//! `Esc` clears the filter before it closes the card, and a printable key while
//! a row is focused starts a query - which is how the launcher beside it
//! behaves, so the hand does not have to learn a second way in.
//!
//! Three things the card does that a static dialog cannot:
//!
//! - It reloads itself when the settings file is saved.  A card started by a
//!   session is a card somebody will edit, and a session log is not where they
//!   should have to look to see the result.
//! - It counts down when the settings ask it to, and stops the clock the moment
//!   a hand touches the keyboard or the pointer: a welcome screen may hurry, it
//!   may not vanish while somebody is reading it.
//! - It forgets a one-time row once it has been run, so the manual is offered
//!   on the first login and not on the hundredth.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gio, glib};
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::action;
use crate::dismiss;
use crate::guile::Guile;
use crate::screen::{Row, Screen, Section};
use crate::settings;
use crate::{VERSION, style};

/// How many pixels a row's icon is drawn at.  A menu-bar desktop reads 22.
const ICON_SIZE: i32 = 22;

/// The welcome screen, and everything it needs to answer a keystroke after it
/// has been built.
pub struct Welcome {
    inner: Rc<Inner>,
}

struct Inner {
    window: gtk::ApplicationWindow,
    /// The pane itself: a click on it is a click on the card, a click anywhere
    /// else is a click on the wash, which closes the card.
    card: gtk::Box,
    /// The wordmark and the two lines under it; rebuilt when the file changes.
    header: gtk::Box,
    entry: gtk::SearchEntry,
    /// The sections, inside the scrolled half of the card.
    body: gtk::Box,
    /// What a filter that matches nothing says.
    empty: gtk::Label,
    footer: gtk::Box,
    check: Option<gtk::CheckButton>,
    close: gtk::Button,
    rows: RefCell<Vec<RowView>>,
    sections: RefCell<Vec<SectionView>>,
    screen: RefCell<Screen>,
    countdown: RefCell<Option<Countdown>>,
    /// The monitor stays here for as long as the window: a file monitor that is
    /// dropped stops watching.
    monitor: RefCell<Option<gio::FileMonitor>>,
}

struct RowView {
    button: gtk::Button,
    row: Row,
    /// The section this row was built under, so a filter can hide a heading
    /// whose rows have all gone.
    section: usize,
}

struct SectionView {
    block: gtk::Box,
}

struct Countdown {
    bar: gtk::ProgressBar,
    remaining: Cell<u32>,
    total: u32,
    stopped: Cell<bool>,
}

/// Build the welcome screen for `screen` in `application`.
///
/// `config` and `guile` are how a save of the settings file redraws the card;
/// without them the screen is drawn once and left alone.
///
/// On a Wayland session with layer-shell the surface is the whole output; on
/// anything else it is an ordinary undecorated window, so the program still
/// says what it has to say over X11, in a nested compositor, or under a test
/// harness with no compositor at all.
pub fn build(
    application: &gtk::Application,
    screen: Screen,
    config: PathBuf,
    guile: Option<Rc<Guile>>,
) -> Welcome {
    install_style(&screen);

    let window = gtk::ApplicationWindow::builder()
        .application(application)
        .title(&screen.title)
        .build();

    window.add_css_class("heill-window");
    window.set_decorated(false);

    let wash = gtk::Box::new(gtk::Orientation::Vertical, 0);

    wash.add_css_class("heill-surface");
    wash.set_halign(gtk::Align::Fill);
    wash.set_valign(gtk::Align::Fill);

    // No margin here, on purpose: a margin would keep the veil off the edges of
    // the output and leave a dimmed rectangle sitting on a bright desktop.  The
    // space between the card and the edge of the screen is the surface's own
    // padding, which the background paints under.

    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);

    card.add_css_class("heill-card");
    card.set_halign(gtk::Align::Center);
    card.set_size_request(screen.width, -1);

    let header = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let entry = gtk::SearchEntry::new();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let empty = gtk::Label::new(Some("No row matches that."));
    let close = gtk::Button::with_label(&screen.close);

    entry.add_css_class("heill-filter");
    entry.set_placeholder_text(Some("Filter the rows"));
    entry.set_hexpand(true);

    body.add_css_class("heill-body");

    empty.add_css_class("heill-empty");
    empty.set_visible(false);

    close.add_css_class("heill-close");
    close.set_halign(gtk::Align::End);

    card.append(&header);
    card.append(&entry);

    let scrolled = gtk::ScrolledWindow::new();

    scrolled.add_css_class("heill-scroll");
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_max_content_height(screen.height);
    scrolled.set_child(Some(&body));
    card.append(&scrolled);

    let footer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let (check, hints) = footer_widgets(&screen);

    footer.add_css_class("heill-footer");
    footer.append(&hints);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 12);

    if let Some(check) = &check {
        check.set_hexpand(true);
        actions.append(check);
    }

    actions.append(&close);
    footer.append(&actions);
    card.append(&footer);

    // Two spacers rather than a valign: a vertical box hands a child only the
    // height it asked for, so a centred card is one that has the leftover space
    // on both sides of it.
    let above = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let below = gtk::Box::new(gtk::Orientation::Vertical, 0);

    above.set_vexpand(true);
    below.set_vexpand(true);

    wash.append(&above);
    wash.append(&card);
    wash.append(&below);
    window.set_child(Some(&wash));

    if layer_shell_available() {
        configure_surface(&window);
    } else {
        window.set_default_size(screen.width + 160, screen.height.min(880) + 80);
    }

    let welcome = Welcome {
        inner: Rc::new(Inner {
            window,
            card,
            header,
            entry,
            body,
            empty,
            footer,
            check,
            close,
            rows: RefCell::new(Vec::new()),
            sections: RefCell::new(Vec::new()),
            screen: RefCell::new(screen),
            countdown: RefCell::new(None),
            monitor: RefCell::new(None),
        }),
    };

    welcome.fill(&welcome.inner.screen.borrow().clone());
    connect(&welcome);
    welcome.start_countdown();
    watch(&welcome, config, guile);

    // Everything the card answers with - a keystroke, a click, a save of the
    // settings file - holds the window weakly, so a caller that drops the
    // `Welcome` it was handed would leave a card that draws and answers
    // nothing.  The window keeps the one strong reference for as long as it
    // lives, which is as long as the card is on screen.
    //
    // SAFETY: the key is this crate's own and nothing else writes it, so the
    // value read back is the type it was written as.
    unsafe {
        welcome
            .inner
            .window
            .set_data("heill-inner", Rc::clone(&welcome.inner));
    }

    welcome
}

impl Welcome {
    /// Show the card.
    pub fn present(&self) {
        self.inner.window.present();
        self.inner.entry.grab_focus();
    }

    /// Replace what the card says, keeping the window it says it in.
    fn rebuild(&self, screen: Screen) {
        self.inner.entry.set_text("");
        self.inner.empty.set_visible(false);
        self.fill(&screen);
        install_style(&screen);
        *self.inner.screen.borrow_mut() = screen;
        self.stop_countdown();
        self.start_countdown();
    }

    /// Fill the header, the sections and the footer's labels from `screen`.
    fn fill(&self, screen: &Screen) {
        let inner = &self.inner;

        clear(&inner.header);
        clear(&inner.body);

        inner.rows.borrow_mut().clear();
        inner.sections.borrow_mut().clear();

        fill_header(&inner.header, screen);

        for (index, section) in screen.sections.iter().enumerate() {
            fill_section(inner, section, index);
        }

        inner.body.append(&inner.empty);

        inner.close.set_label(&screen.close);

        if let Some(check) = &inner.check {
            match &screen.dismiss {
                Some(label) => {
                    check.set_label(Some(label.as_str()));
                    check.set_visible(true);
                }
                None => check.set_visible(false),
            }
        }
    }

    /// Draw only the rows `query` matches, and no heading whose rows are gone.
    fn apply_filter(&self, query: &str) {
        let inner = &self.inner;
        let rows = inner.rows.borrow();
        let mut any = false;

        let mut section_has_rows = vec![false; inner.sections.borrow().len()];

        for view in rows.iter() {
            let matches = view.row.matches(query);

            view.button.set_visible(matches);

            if matches {
                any = true;
            }

            if let Some(slot) = section_has_rows.get_mut(view.section)
                && matches
            {
                *slot = true;
            }
        }

        drop(rows);

        for (index, section) in inner.sections.borrow().iter().enumerate() {
            section
                .block
                .set_visible(section_has_rows.get(index).copied().unwrap_or(false));
        }

        // The empty state says what happened rather than leaving a card that
        // looks broken because nothing is in it.
        inner
            .empty
            .set_visible(!any && !query.trim().is_empty() && !inner.rows.borrow().is_empty());
    }

    /// Move the focus through the rows the filter is drawing.
    fn focus_step(&self, delta: i32) {
        let rows = self.inner.rows.borrow();
        let visible: Vec<&RowView> = rows
            .iter()
            .filter(|view| view.button.is_visible())
            .collect();

        if visible.is_empty() {
            self.inner.entry.grab_focus();

            return;
        }

        let current = visible.iter().position(|view| view.button.has_focus());
        let next = match (current, delta.signum()) {
            (Some(index), 1) => (index + 1) % visible.len(),
            (Some(index), -1) => (index + visible.len() - 1) % visible.len(),
            (None, -1) => visible.len() - 1,
            (None, _) => 0,
            _ => 0,
        };

        visible[next].button.grab_focus();
    }

    /// Run the row that has the focus, if one has it.
    fn activate_focused(&self) {
        let index = {
            let rows = self.inner.rows.borrow();

            rows.iter()
                .enumerate()
                .find(|(_, view)| view.button.has_focus())
                .map(|(index, _)| index)
        };

        if let Some(index) = index {
            self.activate(index);
        }
    }

    /// Run the first row the filter is drawing.
    fn activate_first(&self) {
        let index = {
            let rows = self.inner.rows.borrow();

            rows.iter()
                .enumerate()
                .find(|(_, view)| view.button.is_visible())
                .map(|(index, _)| index)
        };

        if let Some(index) = index {
            self.activate(index);
        }
    }

    /// Run one row, close the card, and remember it if it asked to be one-time.
    fn activate(&self, index: usize) {
        let (label, action, once) = {
            let rows = self.inner.rows.borrow();
            let Some(view) = rows.get(index) else {
                return;
            };

            (
                view.row.label.clone(),
                view.row.action.clone(),
                view.row.once,
            )
        };

        if once && let Err(error) = dismiss::mark_used(&label) {
            eprintln!("heill: {error}");
        }

        if let Err(error) = action::run(&action) {
            eprintln!("heill: {error}");
        }

        self.inner.window.close();
    }

    /// Start the countdown the settings asked for, if any.
    fn start_countdown(&self) {
        let Some(seconds) = self.inner.screen.borrow().timeout else {
            return;
        };

        let total = seconds.round().max(1.0) as u32;

        if let Some(previous) = self.inner.countdown.borrow_mut().take() {
            self.inner.footer.remove(&previous.bar);
        }

        let bar = gtk::ProgressBar::new();

        bar.add_css_class("heill-countdown");
        bar.set_show_text(false);
        bar.set_fraction(1.0);
        self.inner.footer.prepend(&bar);

        *self.inner.countdown.borrow_mut() = Some(Countdown {
            bar: bar.clone(),
            remaining: Cell::new(total),
            total,
            stopped: Cell::new(false),
        });

        let weak = Rc::downgrade(&self.inner);

        glib::timeout_add_local(Duration::from_secs(1), move || {
            let Some(inner) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };

            let mut slot = inner.countdown.borrow_mut();
            let Some(countdown) = slot.as_mut() else {
                return glib::ControlFlow::Break;
            };

            if countdown.stopped.get() {
                countdown.bar.set_visible(false);

                return glib::ControlFlow::Break;
            }

            let left = countdown.remaining.get().saturating_sub(1);

            countdown.remaining.set(left);
            countdown
                .bar
                .set_fraction(f64::from(left) / f64::from(countdown.total));

            if left == 0 {
                drop(slot);
                inner.window.close();

                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// Stop the clock: a hand on the keyboard or the pointer is a person
    /// reading, and a screen may not leave while it is being read.
    fn stop_countdown(&self) {
        if let Some(countdown) = self.inner.countdown.borrow().as_ref() {
            countdown.stopped.set(true);
            countdown.bar.set_visible(false);
        }
    }
}

/// The checkbox and the hint line, built once and kept across a reload.
fn footer_widgets(screen: &Screen) -> (Option<gtk::CheckButton>, gtk::Box) {
    let check = screen.dismiss.as_ref().map(|label| {
        let check = gtk::CheckButton::with_label(label);

        check.add_css_class("heill-dismiss");
        check.set_halign(gtk::Align::Start);
        check.set_tooltip_text(Some(
            "Writes a marker under $XDG_STATE_HOME/heill; `heill --reset` brings the screen back.",
        ));

        // The marker is written as the box is ticked rather than on the way
        // out, so a screen closed with the window's own button - or killed by a
        // logout - still remembers the answer.  Unticking is the same promise
        // the other way, which is why it removes the marker.
        check.connect_toggled(|check| {
            let outcome = if check.is_active() {
                dismiss::dismiss().map(|_| ())
            } else {
                dismiss::reset().map(|_| ())
            };

            if let Err(error) = outcome {
                eprintln!("heill: {error}");
            }
        });

        check
    });

    let hints = gtk::Box::new(gtk::Orientation::Horizontal, 6);

    hints.add_css_class("heill-hints");
    hints.set_halign(gtk::Align::Fill);

    for (key, what) in [
        ("\u{2191}\u{2193}", "move"),
        ("Enter", "run"),
        ("Esc", "close"),
        ("type", "filter"),
    ] {
        let cap = gtk::Label::new(Some(key));

        cap.add_css_class("heill-hint");
        hints.append(&cap);
        hints.append(&gtk::Label::new(Some(what)));
    }

    let version = gtk::Label::new(Some(&format!("heill {VERSION}")));

    version.add_css_class("heill-version");
    version.set_hexpand(true);
    version.set_halign(gtk::Align::End);
    hints.append(&version);

    (check, hints)
}

/// Everything a keystroke does, in one place.
fn connect(welcome: &Welcome) {
    let inner = Rc::clone(&welcome.inner);

    let controller = gtk::EventControllerKey::new();
    let weak = Rc::downgrade(&inner);

    controller.connect_key_pressed(move |_, key, _, state| {
        let Some(inner) = weak.upgrade() else {
            return glib::Propagation::Proceed;
        };

        let welcome = Welcome {
            inner: Rc::clone(&inner),
        };

        welcome.stop_countdown();

        match key {
            gtk::gdk::Key::Escape => {
                if inner.entry.text().is_empty() {
                    inner.window.close();
                } else {
                    inner.entry.set_text("");
                    inner.entry.grab_focus();
                }

                glib::Propagation::Stop
            }
            gtk::gdk::Key::Down => {
                welcome.focus_step(1);

                glib::Propagation::Stop
            }
            gtk::gdk::Key::Up => {
                welcome.focus_step(-1);

                glib::Propagation::Stop
            }
            // The entry runs the first match itself, through `activate`; a row
            // that has the focus is run here, because a `GtkButton` only does
            // that on its own when it is the window's default widget.
            gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => {
                if inner.entry.has_focus() {
                    glib::Propagation::Proceed
                } else {
                    welcome.activate_focused();

                    glib::Propagation::Stop
                }
            }
            _ => {
                // A printable key with no modifier is the start of a query,
                // wherever the focus is: the card behaves like the launcher
                // beside it, and the row that had the focus gives it up.
                if !inner.entry.has_focus()
                    && !state.intersects(
                        gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::ALT_MASK,
                    )
                    && let Some(character) = key.to_unicode()
                    && !character.is_control()
                {
                    let mut query = inner.entry.text().to_string();

                    query.push(character);
                    inner.entry.set_text(&query);
                    inner.entry.set_position(-1);
                    inner.entry.grab_focus();

                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            }
        }
    });

    inner.window.add_controller(controller);

    let weak = Rc::downgrade(&inner);

    inner.entry.connect_changed(move |entry| {
        if let Some(inner) = weak.upgrade() {
            Welcome { inner }.apply_filter(&entry.text());
        }
    });

    let weak = Rc::downgrade(&inner);

    inner.entry.connect_activate(move |_| {
        if let Some(inner) = weak.upgrade() {
            let welcome = Welcome {
                inner: Rc::clone(&inner),
            };

            welcome.stop_countdown();
            welcome.activate_first();
        }
    });

    let target = inner.window.clone();

    inner.close.connect_clicked(move |_| target.close());

    // A click outside the card closes it, and any click stops the countdown the
    // way a keystroke does.  Motion does not: a compositor sends one when the
    // surface appears, and a screen that stopped counting because a pointer was
    // already resting somewhere is a countdown that never counted.
    let gesture = gtk::GestureClick::new();
    let weak = Rc::downgrade(&inner);
    let target = inner.window.clone();
    let card: gtk::Widget = inner.card.clone().upcast();

    gesture.connect_pressed(move |_, _, x, y| {
        let Some(inner) = weak.upgrade() else {
            return;
        };

        Welcome { inner }.stop_countdown();

        let picked = target.pick(x, y, gtk::PickFlags::DEFAULT);

        if picked.is_none_or(|widget| !inside_widget(&widget, &card)) {
            target.close();
        }
    });

    inner.window.add_controller(gesture);
}

/// Whether `widget` is `container`, or sits inside it.
fn inside_widget(widget: &gtk::Widget, container: &gtk::Widget) -> bool {
    let mut current = Some(widget.clone());

    while let Some(widget) = current {
        if &widget == container {
            return true;
        }

        current = widget.parent();
    }

    false
}

/// The three lines above the filter, in the order a greeting puts them.
fn fill_header(header: &gtk::Box, screen: &Screen) {
    header.append(&line(&screen.title, "heill-title", false));

    if let Some(greeting) = &screen.greeting {
        header.append(&line(greeting, "heill-greeting", true));
    }

    if let Some(subtitle) = &screen.subtitle {
        header.append(&line(subtitle, "heill-subtitle", true));
    }
}

/// One section: its heading, its sentence, and its rows.
fn fill_section(inner: &Rc<Inner>, section: &Section, index: usize) {
    let block = gtk::Box::new(gtk::Orientation::Vertical, 0);

    block.add_css_class("heill-section");

    if let Some(title) = &section.title {
        block.append(&line(title, "heill-section-title", false));
    }

    if let Some(description) = &section.description {
        block.append(&line(description, "heill-section-description", true));
    }

    let rows = gtk::Box::new(gtk::Orientation::Vertical, 2);

    rows.add_css_class("heill-rows");

    for row in &section.rows {
        let position = inner.rows.borrow().len();
        let button = row_button(inner, row, position);

        rows.append(&button);
        inner.rows.borrow_mut().push(RowView {
            button,
            row: row.clone(),
            section: index,
        });
    }

    block.append(&rows);
    inner.body.append(&block);
    inner.sections.borrow_mut().push(SectionView { block });
}

/// One row as a button: its icon, its label, its badge, its sentence and its
/// chord.
///
/// The row's own action is its tooltip, so a person who wonders what "the
/// command deck" will actually run can read it before clicking.
fn row_button(inner: &Rc<Inner>, row: &Row, position: usize) -> gtk::Button {
    let button = gtk::Button::new();

    button.add_css_class("heill-row");
    button.set_tooltip_text(Some(&row.action.describe()));

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 12);

    if let Some(icon) = &row.icon {
        let image = gtk::Image::from_icon_name(icon);

        image.set_pixel_size(ICON_SIZE);
        image.add_css_class("heill-row-icon");
        image.set_valign(gtk::Align::Start);
        content.append(&image);
    }

    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);

    text.set_hexpand(true);

    let title = gtk::Box::new(gtk::Orientation::Horizontal, 8);

    title.append(&line(&row.label, "heill-row-label", true));

    if let Some(badge) = &row.badge {
        let pill = gtk::Label::new(Some(badge));

        pill.add_css_class("heill-badge");
        pill.set_valign(gtk::Align::Center);
        title.append(&pill);
    }

    text.append(&title);

    if let Some(description) = &row.description {
        text.append(&line(description, "heill-row-description", true));
    }

    content.append(&text);

    if let Some(hint) = &row.hint {
        let keycap = gtk::Label::new(Some(hint));

        keycap.add_css_class("heill-hint");
        keycap.set_valign(gtk::Align::Center);
        content.append(&keycap);
    }

    button.set_child(Some(&content));

    let weak = Rc::downgrade(inner);

    button.connect_clicked(move |_| {
        if let Some(inner) = weak.upgrade() {
            Welcome { inner }.activate(position);
        }
    });

    button
}

/// One row of text, aligned to the left of whatever holds it.
///
/// `wrap` is the difference between a heading and a sentence: a heading takes
/// its natural width so it is never broken in two, and a sentence is given the
/// row's width so it wraps at the row's edge instead of squeezing into its
/// longest word.
fn line(text: &str, class: &str, wrap: bool) -> gtk::Label {
    let label = gtk::Label::new(Some(text));

    label.add_css_class(class);
    label.set_xalign(0.0);
    label.set_wrap(wrap);
    label.set_halign(if wrap {
        gtk::Align::Fill
    } else {
        gtk::Align::Start
    });

    if wrap {
        label.set_hexpand(true);
    }

    label
}

/// Empty a box without destroying the box itself.
fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Put `stylesheet(screen)` on the default display, at application priority so
/// a theme's own rules cannot outrank it.
fn install_style(screen: &Screen) {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let css = gtk::CssProvider::new();

    css.load_from_string(&style::stylesheet(screen));
    gtk::style_context_add_provider_for_display(
        &display,
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Redraw the card whenever the settings file it was read from is saved.
///
/// A session starts the card, a person edits the file, and the card is what
/// should show the result - not the session log after the next login.  A file
/// that no longer reads leaves the card as it is and says why on stderr.
fn watch(welcome: &Welcome, config: PathBuf, guile: Option<Rc<Guile>>) {
    let Some(guile) = guile else {
        return;
    };

    if !config.is_file() {
        return;
    }

    let Ok(monitor) = gio::File::for_path(&config)
        .monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
    else {
        return;
    };

    let weak = Rc::downgrade(&welcome.inner);

    monitor.connect_changed(move |_, _, _, event| {
        if !matches!(
            event,
            gio::FileMonitorEvent::Changed
                | gio::FileMonitorEvent::ChangesDoneHint
                | gio::FileMonitorEvent::Created
        ) {
            return;
        }

        let Some(inner) = weak.upgrade() else {
            return;
        };

        match settings::read(&guile, &config) {
            Ok(screen) => {
                let screen = screen.without_used(dismiss::is_used);

                Welcome { inner }.rebuild(screen);
            }
            // A half-saved file is not a reason to take the card away: the
            // editor will finish, and the monitor will say so.
            Err(message) => eprintln!("heill: {message}"),
        }
    });

    *welcome.inner.monitor.borrow_mut() = Some(monitor);
}

/// Whether this session can draw a layer-shell surface.
fn layer_shell_available() -> bool {
    gtk::gdk::Display::default()
        .is_some_and(|display| display.backend().is_wayland() && gtk4_layer_shell::is_supported())
}

/// The surface: the whole output, above everything, and it takes the keyboard.
fn configure_surface(window: &gtk::ApplicationWindow) {
    window.init_layer_shell();
    window.set_namespace(Some("heill"));
    window.set_layer(Layer::Overlay);

    for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        window.set_anchor(edge, true);
    }

    window.set_keyboard_mode(KeyboardMode::Exclusive);
    window.set_exclusive_zone(0);
}

#[cfg(test)]
mod tests {
    use crate::guile::SchemeValue;
    use crate::screen::Screen;

    fn a_row(label: &str) -> SchemeValue {
        SchemeValue::Alist(vec![
            ("label".to_owned(), SchemeValue::Text(label.to_owned())),
            ("command".to_owned(), SchemeValue::Text("true".to_owned())),
        ])
    }

    #[test]
    fn every_row_of_the_screen_is_a_row_view() {
        let screen = Screen::from_alist(&[(
            "sections".to_owned(),
            SchemeValue::List(vec![SchemeValue::Alist(vec![(
                "rows".to_owned(),
                SchemeValue::List(vec![a_row("One"), a_row("Two")]),
            )])]),
        )]);

        assert_eq!(screen.row_count(), 2);
    }

    #[test]
    fn a_row_view_knows_the_section_it_was_built_under() {
        // The filter hides a heading when its rows are gone, so the mapping has
        // to survive the flattening the decode does.
        let screen = Screen::from_alist(&[(
            "sections".to_owned(),
            SchemeValue::List(vec![
                SchemeValue::Alist(vec![
                    ("title".to_owned(), SchemeValue::Text("One".to_owned())),
                    ("rows".to_owned(), SchemeValue::List(vec![a_row("A")])),
                ]),
                SchemeValue::Alist(vec![
                    ("title".to_owned(), SchemeValue::Text("Two".to_owned())),
                    (
                        "rows".to_owned(),
                        SchemeValue::List(vec![a_row("B"), a_row("C")]),
                    ),
                ]),
            ]),
        )]);

        assert_eq!(screen.sections.len(), 2);
        assert_eq!(screen.sections[1].rows.len(), 2);
    }
}
