// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! The card, its rows and the way out of it.
//!
//! One overlay surface, drawn the way the rest of the desktop is: a layer-shell
//! surface on the overlay layer, keyboard-exclusive, covering the output, with
//! the card centred on a wash of the skin's veil.  Everything below the surface
//! is GTK and the stylesheet [`crate::style`] writes from the same skin, so a
//! palette reaches the card without this module naming a colour.
//!
//! Three ways out, because a welcome screen is a thing to be rid of: the
//! footer's button, `Esc`, and a click on the wash outside the card.  Every row
//! closes the card as it runs, so what a row opened is what the session is
//! looking at afterwards.  The checkbox does not close anything - it is an
//! answer about the next login, not about this one.

use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use gtk::prelude::*;

use crate::action;
use crate::dismiss;
use crate::screen::{Action, Row, Screen, Section};

/// How many pixels a row's icon is drawn at.  A menu-bar desktop reads 22.
const ICON_SIZE: i32 = 22;

/// Build the welcome screen for `screen` in `application`.
///
/// On a Wayland session with layer-shell the surface is the whole output; on
/// anything else it is an ordinary undecorated window, so the program still
/// says what it has to say over X11, in a nested compositor, or under a test
/// harness with no compositor at all.
pub fn build(application: &gtk::Application, screen: &Screen) -> gtk::ApplicationWindow {
    install_style(screen);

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
    wash.set_margin_top(24);
    wash.set_margin_bottom(24);
    wash.set_margin_start(24);
    wash.set_margin_end(24);

    let card = card(screen, &window);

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

    if layer_shell_available(&window) {
        configure_surface(&window);
    } else {
        window.set_default_size(screen.width + 160, screen.height.min(880) + 80);
    }

    connect_escape(&window);
    connect_wash_click(&window, &card);

    window
}

/// The card itself: the wordmark, the sections, and the footer.
fn card(screen: &Screen, window: &gtk::ApplicationWindow) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);

    card.add_css_class("heill-card");
    card.set_halign(gtk::Align::Center);
    card.set_valign(gtk::Align::Center);
    card.set_size_request(screen.width, -1);

    card.append(&heading(screen));

    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);

    for section in &screen.sections {
        body.append(&section_widget(section, window));
    }

    let scrolled = gtk::ScrolledWindow::new();

    scrolled.add_css_class("heill-scroll");
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_propagate_natural_height(true);
    scrolled.set_max_content_height(screen.height);
    scrolled.set_child(Some(&body));

    card.append(&scrolled);
    card.append(&footer(screen, window));

    card
}

/// The three lines above the sections, in the order a greeting puts them.
fn heading(screen: &Screen) -> gtk::Box {
    let heading = gtk::Box::new(gtk::Orientation::Vertical, 0);

    heading.append(&line(&screen.title, "heill-title", false));

    if let Some(greeting) = &screen.greeting {
        heading.append(&line(greeting, "heill-greeting", true));
    }

    if let Some(subtitle) = &screen.subtitle {
        heading.append(&line(subtitle, "heill-subtitle", true));
    }

    heading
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

/// One section: its heading, its sentence, and its rows.
fn section_widget(section: &Section, window: &gtk::ApplicationWindow) -> gtk::Box {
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
        rows.append(&row_button(row, window));
    }

    block.append(&rows);
    block
}

/// One row as a button: its icon, its label, its sentence and its chord.
///
/// The row's own action is its tooltip, so a person who wonders what "the
/// command deck" will actually run can read it before clicking.
fn row_button(row: &Row, window: &gtk::ApplicationWindow) -> gtk::Button {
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
    text.append(&line(&row.label, "heill-row-label", true));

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

    let action = row.action.clone();
    let window = window.clone();

    button.connect_clicked(move |_| {
        if let Err(error) = action::run(&action) {
            eprintln!("heill: {error}");
        }

        window.close();
    });

    button
}

/// The footer: the checkbox that answers the next login, and the way out.
fn footer(screen: &Screen, window: &gtk::ApplicationWindow) -> gtk::Box {
    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 12);

    footer.add_css_class("heill-footer");

    if let Some(label) = &screen.dismiss {
        let check = gtk::CheckButton::with_label(label);

        check.add_css_class("heill-dismiss");
        check.set_halign(gtk::Align::Start);
        check.set_hexpand(true);
        check.set_tooltip_text(Some(
            "Writes a marker under $XDG_STATE_HOME/heill; `heill --reset` brings the screen back.",
        ));

        // The marker is written as the box is ticked rather than on the way
        // out, so a screen closed with the window's own button - or killed by
        // a logout - still remembers the answer.  Unticking is the same
        // promise the other way, which is why it removes the marker.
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

        footer.append(&check);
    }

    let close = gtk::Button::with_label(&screen.close);

    close.add_css_class("heill-close");
    close.set_halign(gtk::Align::End);

    let target = window.clone();

    close.connect_clicked(move |_| target.close());

    footer.append(&close);
    footer
}

/// Put `stylesheet(screen)` on the default display, at application priority so
/// a theme's own rules cannot outrank it.
fn install_style(screen: &Screen) {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let css = gtk::CssProvider::new();

    css.load_from_string(&crate::style::stylesheet(screen));
    gtk::style_context_add_provider_for_display(
        &display,
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

/// Whether this session can draw a layer-shell surface.
fn layer_shell_available(_window: &gtk::ApplicationWindow) -> bool {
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

/// `Esc` closes the card from anywhere in it, focused row or not.
fn connect_escape(window: &gtk::ApplicationWindow) {
    let controller = gtk::EventControllerKey::new();
    let target = window.clone();

    controller.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            target.close();

            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });

    window.add_controller(controller);
}

/// A click outside the card closes it; a click on the card does not.
///
/// The answer is a walk up from the widget `pick` found rather than one
/// comparison, because the wash has children of its own: the spacers above and
/// below the card are as much "outside" as the wash is.
fn connect_wash_click(window: &gtk::ApplicationWindow, card: &gtk::Box) {
    let gesture = gtk::GestureClick::new();
    let target = window.clone();
    let card: gtk::Widget = card.clone().upcast();

    gesture.connect_pressed(move |_, _, x, y| {
        let picked = target.pick(x, y, gtk::PickFlags::DEFAULT);
        let outside = picked.is_none_or(|widget| !inside(&widget, &card));

        if outside {
            target.close();
        }
    });

    window.add_controller(gesture);
}

/// Whether `widget` is `container`, or sits inside it.
fn inside(widget: &gtk::Widget, container: &gtk::Widget) -> bool {
    let mut current = Some(widget.clone());

    while let Some(widget) = current {
        if &widget == container {
            return true;
        }

        current = widget.parent();
    }

    false
}

/// The rows a decoded screen can run, for the printed forms of it.
pub fn actions(screen: &Screen) -> Vec<&Action> {
    screen
        .sections
        .iter()
        .flat_map(|section| section.rows.iter().map(|row| &row.action))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guile::SchemeValue;

    fn a_row(label: &str) -> SchemeValue {
        SchemeValue::Alist(vec![
            ("label".to_owned(), SchemeValue::Text(label.to_owned())),
            ("command".to_owned(), SchemeValue::Text("true".to_owned())),
        ])
    }

    #[test]
    fn every_row_of_the_screen_is_an_action() {
        let screen = Screen::from_alist(&[(
            "sections".to_owned(),
            SchemeValue::List(vec![SchemeValue::Alist(vec![(
                "rows".to_owned(),
                SchemeValue::List(vec![a_row("One"), a_row("Two")]),
            )])]),
        )]);

        assert_eq!(actions(&screen).len(), 2);
    }
}
