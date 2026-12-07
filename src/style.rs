// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! The screen's stylesheet, written from the [skin](crate::skin::Skin).
//!
//! One function owns the card's whole look, so the material a palette names in
//! Scheme reaches every part of it: the pane, the ink, the keycaps, the filter
//! field, the badges, the countdown and the one filled button.  A skin that
//! names no face inherits the desktop's, which is what a session's fontconfig
//! already decided.
//!
//! Everything is expressed against the skin rather than beside it.  A hover is
//! the ink laid over the pane at a fraction, not a white wash; a keycap is the
//! ink at a fraction; the close button's label is measured against the accent,
//! so a light palette gets dark ink on a light button.  That is why a palette
//! nobody designed this screen for still reads.

use crate::screen::Screen;
use crate::skin::{readable_ink, with_alpha};

/// The whole stylesheet: the skin, then whatever `extra_css` appended.
pub fn stylesheet(screen: &Screen) -> String {
    let skin = &screen.skin;
    let ink = skin.ink();
    let pane = skin.card_background();
    let radius = skin.radius;
    let row_radius = radius.saturating_sub(6).max(8);
    let button_radius = radius.saturating_sub(8).max(8);
    let field_radius = radius.saturating_sub(10).max(8);
    let on_accent = readable_ink(&skin.accent);
    let face = match &skin.font {
        Some(face) => format!("font-family: {};", css_string(face)),
        None => String::new(),
    };

    format!(
        r#"
window.heill-window {{
    background-color: transparent;
    border-radius: 0;
}}

.heill-surface {{
    background-color: {veil};
    border-radius: 0;
    padding: 24px;
}}

.heill-card {{
    background-color: {pane};
    border: 1px solid {border};
    border-radius: {radius}px;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.42);
    color: {ink};
    padding: 30px 32px 18px 32px;
    {face}
    font-size: {font_size};
}}

.heill-title {{
    font-size: 2.05em;
    font-weight: 800;
    color: {ink};
    letter-spacing: 0.01em;
}}

.heill-greeting {{
    font-size: 1.16em;
    color: {ink};
    opacity: 0.92;
    margin-top: 10px;
}}

.heill-subtitle {{
    font-size: 0.92em;
    color: {ink};
    opacity: 0.60;
    margin-top: 6px;
}}

.heill-filter {{
    margin-top: 18px;
    min-height: 36px;
    padding: 0 10px;
    border-radius: {field_radius}px;
    border: 1px solid {border};
    background-color: {field};
    background-image: none;
    color: {ink};
    box-shadow: none;
}}

.heill-filter:focus,
.heill-filter:focus-within {{
    border-color: {accent};
    box-shadow: 0 0 0 2px {accent_ring};
}}

.heill-filter text {{
    color: {ink};
}}

.heill-filter image {{
    color: {ink};
    opacity: 0.55;
}}

.heill-body {{
    margin-top: 4px;
}}

.heill-section {{
    margin-top: 20px;
}}

.heill-section-title {{
    font-size: 0.80em;
    font-weight: 800;
    color: {accent};
    letter-spacing: 0.09em;
}}

.heill-section-description {{
    font-size: 0.90em;
    color: {ink};
    opacity: 0.58;
    margin-top: 4px;
}}

.heill-rows {{
    margin-top: 8px;
}}

.heill-row {{
    background-color: transparent;
    background-image: none;
    box-shadow: none;
    border: none;
    border-radius: {row_radius}px;
    padding: 10px 12px;
    min-height: 34px;
    transition: background-color 120ms ease-in-out;
}}

.heill-row:hover {{
    background-color: {hover};
}}

.heill-row:focus,
.heill-row:focus-visible {{
    background-color: {hover};
    box-shadow: inset 0 0 0 2px {accent};
}}

.heill-row-label {{
    font-size: 1.00em;
    font-weight: 600;
    color: {ink};
}}

.heill-row-description {{
    font-size: 0.86em;
    color: {ink};
    opacity: 0.58;
}}

.heill-row-icon {{
    color: {accent};
    opacity: 0.92;
}}

.heill-hint {{
    font-size: 0.78em;
    font-weight: 600;
    color: {ink};
    background-color: {keycap};
    border: 1px solid {keycap_border};
    border-radius: 6px;
    padding: 1px 7px;
    opacity: 0.86;
}}

.heill-badge {{
    font-size: 0.70em;
    font-weight: 800;
    color: {on_accent};
    background-color: {accent};
    border-radius: 6px;
    padding: 1px 6px;
}}

.heill-hints {{
    font-size: 0.84em;
    color: {ink};
    opacity: 0.55;
    margin-top: 10px;
}}

.heill-hints label {{
    margin-right: 4px;
}}

.heill-countdown {{
    margin-top: 10px;
    min-height: 3px;
}}

.heill-countdown trough {{
    min-height: 3px;
    border-radius: 2px;
    background-color: {track};
}}

.heill-countdown progress {{
    min-height: 3px;
    border-radius: 2px;
    background-color: {accent};
}}

.heill-scroll {{
    background-color: transparent;
}}

.heill-scroll scrollbar {{
    background-color: transparent;
    border: none;
}}

.heill-scroll scrollbar slider {{
    background-color: {slider};
    border-radius: 999px;
    min-width: 6px;
    min-height: 32px;
}}

.heill-footer {{
    border-top: 1px solid {border};
    margin-top: 20px;
    padding-top: 12px;
}}

.heill-dismiss {{
    font-size: 0.90em;
    color: {ink};
    opacity: 0.78;
}}

.heill-dismiss check {{
    border-radius: 5px;
}}

.heill-version {{
    font-size: 0.76em;
    color: {ink};
    opacity: 0.38;
}}

.heill-close {{
    background-color: {accent};
    background-image: none;
    box-shadow: none;
    color: {on_accent};
    border: none;
    border-radius: {button_radius}px;
    padding: 8px 18px;
    font-weight: 700;
}}

.heill-close:hover {{
    background-color: {accent_hover};
}}

.heill-close:focus,
.heill-close:focus-visible {{
    box-shadow: inset 0 0 0 2px {on_accent};
}}{extra}"#,
        veil = skin.veil,
        pane = pane,
        border = skin.border_color,
        radius = radius,
        ink = ink,
        face = face,
        font_size = skin.font_size,
        accent = skin.accent,
        hover = with_alpha(&ink, 0.07),
        keycap = with_alpha(&ink, 0.10),
        keycap_border = with_alpha(&ink, 0.18),
        slider = with_alpha(&ink, 0.28),
        track = with_alpha(&ink, 0.10),
        field = with_alpha(&ink, 0.05),
        accent_ring = with_alpha(&skin.accent, 0.35),
        on_accent = on_accent,
        accent_hover = with_alpha(&skin.accent, 0.86),
        extra = screen.extra_css,
    )
}

/// A CSS double-quoted string, so a face whose name has a quote in it cannot
/// end the declaration early.
fn css_string(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);

    quoted.push('"');

    for character in value.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' | '\r' => quoted.push(' '),
            other => quoted.push(other),
        }
    }

    quoted.push('"');

    quoted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Screen;

    #[test]
    fn the_accent_reaches_the_headings_and_the_button() {
        let screen = Screen::default();
        let css = stylesheet(&screen);
        let accent = screen.skin.accent.clone();

        assert!(
            css.contains(&format!("color: {accent};")),
            "the section heading wears the accent"
        );
        assert!(
            css.contains(&format!("background-color: {accent};")),
            "the close button wears it too"
        );
    }

    #[test]
    fn the_veil_fills_the_surface_it_is_drawn_on() {
        // The wash is the whole screen, not a panel laid on it: a margin would
        // leave an undimmed band around the edge, and a radius would dim a
        // rounded rectangle instead of the output.
        let css = stylesheet(&Screen::default());
        let start = css.find(".heill-surface {").expect("the wash has a rule");
        let block = &css[start..][..css[start..].find('}').expect("a rule ends")];

        assert!(block.contains("background-color:"), "{block}");
        assert!(
            !block.contains("margin"),
            "a margin on the surface leaves the veil short of the edge: {block}"
        );
        assert!(
            block.contains("border-radius: 0;"),
            "the veil has square corners: {block}"
        );
    }

    #[test]
    fn the_radius_is_the_skins() {
        let mut screen = Screen::default();

        screen.skin.radius = 12;

        assert!(stylesheet(&screen).contains("border-radius: 12px;"));
    }

    #[test]
    fn extra_css_lands_after_what_it_overrides() {
        let screen = Screen {
            extra_css: "\n.heill-title { color: red; }\n".to_owned(),
            ..Screen::default()
        };

        let css = stylesheet(&screen);

        assert!(css.trim_end().ends_with(".heill-title { color: red; }"));
    }

    #[test]
    fn a_face_with_a_quote_cannot_end_the_declaration() {
        let mut screen = Screen::default();

        screen.skin.font = Some("Odd \"Face\"".to_owned());

        assert!(stylesheet(&screen).contains(r#"font-family: "Odd \"Face\"";"#));
    }

    #[test]
    fn a_light_palette_gets_dark_ink_on_its_button() {
        let mut screen = Screen::default();

        screen.skin.accent = "#f9f4e8".to_owned();

        assert!(stylesheet(&screen).contains("color: #10131a;"));
    }

    #[test]
    fn the_filter_and_the_badge_are_drawn_in_the_skins_colours() {
        let screen = Screen::default();
        let css = stylesheet(&screen);

        assert!(css.contains(".heill-filter {"), "the filter has a rule");
        assert!(css.contains(".heill-badge {"), "a badge has a rule");
        assert!(
            css.contains(".heill-countdown progress {"),
            "the countdown fills"
        );
    }
}
