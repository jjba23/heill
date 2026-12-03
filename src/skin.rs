// heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
//
// SPDX-License-Identifier: MIT
// Copyright © Josep Bigorra <jjbigorra@gmail.com>

//! The screen's material: the colours, the corner and the glass.
//!
//! A skin is what a session's palette renderer hands over, so it names colours
//! and never a stylesheet: `(skin #:background "#161a24" #:accent "#7aa2f7")`
//! is the whole of it.  The defaults here are the ones
//! `scheme/heill/config.scm` starts with, so a settings file that names one key
//! changes one thing.
//!
//! Two decisions keep a generated palette legible without a second table.  A
//! skin with no `foreground` takes whichever ink reads against its own
//! background, measured here rather than guessed.  And `background` is drawn
//! with `opacity` through [`Skin::card_background`], so a palette that is a
//! bare `#rrggbb` is still a pane the compositor can blur behind.

use crate::guile::SchemeValue;

#[derive(Debug, Clone, PartialEq)]
pub struct Skin {
    /// The card's own background, as a CSS colour.
    pub background: String,
    /// The ink on it; `None` means "whichever reads against `background`".
    pub foreground: Option<String>,
    /// The colour the accent and the focus ring are drawn in.
    pub accent: String,
    /// The hairline around the card.
    pub border_color: String,
    /// The wash between the desktop and the card, so the card is modal.
    pub veil: String,
    /// The card's corner, in pixels.
    pub radius: u32,
    /// How opaque the card is, between 0 and 1.
    pub opacity: f64,
    /// The interface face, as a CSS font family name.
    pub font: Option<String>,
    /// The body size, as a CSS font size.
    pub font_size: String,
}

impl Default for Skin {
    fn default() -> Self {
        Self {
            background: "#161a24".to_owned(),
            foreground: None,
            accent: "#7aa2f7".to_owned(),
            border_color: "rgba(255, 255, 255, 0.10)".to_owned(),
            veil: "rgba(0, 0, 0, 0.45)".to_owned(),
            radius: 20,
            opacity: 0.95,
            font: None,
            font_size: "11pt".to_owned(),
        }
    }
}

impl Skin {
    /// The keys a skin names itself, as they appear in the alist the settings
    /// module builds.  A key outside this list is a setting doing nothing, and
    /// the decoder reports it.
    pub const KEYS: &'static [&'static str] = &[
        "background",
        "foreground",
        "accent",
        "border_color",
        "veil",
        "radius",
        "opacity",
        "font",
        "font_size",
        "unknown",
    ];

    /// Apply the alist `(skin ...)` returned.  Unknown keys are ignored, so a
    /// newer Scheme module can carry keys an older Rust side does not know.
    pub fn from_alist(entries: &[(String, SchemeValue)]) -> Self {
        let mut skin = Self::default();

        for (key, value) in entries {
            match (key.as_str(), value) {
                ("background", SchemeValue::Text(colour)) if !colour.trim().is_empty() => {
                    skin.background = colour.clone();
                }
                ("foreground", SchemeValue::Text(colour)) if !colour.trim().is_empty() => {
                    skin.foreground = Some(colour.clone());
                }
                ("accent", SchemeValue::Text(colour)) if !colour.trim().is_empty() => {
                    skin.accent = colour.clone();
                }
                ("border_color", SchemeValue::Text(colour)) if !colour.trim().is_empty() => {
                    skin.border_color = colour.clone();
                }
                ("veil", SchemeValue::Text(colour)) if !colour.trim().is_empty() => {
                    skin.veil = colour.clone();
                }
                ("radius", SchemeValue::Integer(pixels)) => {
                    skin.radius = (*pixels).clamp(0, 48) as u32;
                }
                ("opacity", SchemeValue::Number(fraction)) => {
                    skin.opacity = fraction.clamp(0.0, 1.0);
                }
                ("font", SchemeValue::Text(face)) if !face.trim().is_empty() => {
                    skin.font = Some(face.clone());
                }
                ("font_size", SchemeValue::Text(size)) if !size.trim().is_empty() => {
                    skin.font_size = size.clone();
                }
                _ => {}
            }
        }

        skin
    }

    /// The ink this skin draws its text in.
    pub fn ink(&self) -> String {
        self.foreground
            .clone()
            .unwrap_or_else(|| readable_ink(&self.background))
    }

    /// The card's background with the skin's opacity applied.
    pub fn card_background(&self) -> String {
        with_alpha(&self.background, self.opacity)
    }
}

/// `colour` with `alpha` laid over it, for the `#rrggbb` and `#rrggbbaa`
/// spellings a palette hands over.
///
/// Anything else - a named colour, an `rgb()`, an `rgba()` - is returned as it
/// was written: GTK parses it, and rewriting a shape this function does not own
/// is how a palette loses a colour it did name.
pub fn with_alpha(colour: &str, alpha: f64) -> String {
    let alpha = alpha.clamp(0.0, 1.0);

    match hex_rgb(colour) {
        Some((red, green, blue, own)) => {
            let alpha = (alpha * own).clamp(0.0, 1.0);

            format!("rgba({red}, {green}, {blue}, {alpha:.3})")
        }
        None => colour.to_owned(),
    }
}

/// The ink that reads against `colour`: light on a dark pane, dark on a light
/// one.
///
/// The measure is WCAG's relative luminance, which is why the threshold is a
/// luminance and not an average of the channels: a saturated blue and a
/// saturated green have very different brightness at the same "average".
pub fn readable_ink(colour: &str) -> String {
    match hex_rgb(colour) {
        Some((red, green, blue, _)) => {
            let luminance =
                0.2126 * channel(red) + 0.7152 * channel(green) + 0.0722 * channel(blue);

            if luminance > 0.45 {
                "#10131a".to_owned()
            } else {
                "#f4f6fb".to_owned()
            }
        }
        // A colour this function cannot measure is one it does not get to
        // choose ink for: light ink is the desktop's habit, and the settings
        // file can name a foreground instead.
        None => "#f4f6fb".to_owned(),
    }
}

/// `#rrggbb` or `#rrggbbaa` as channels and the alpha they came with.
fn hex_rgb(colour: &str) -> Option<(u8, u8, u8, f64)> {
    let hex = colour.trim().strip_prefix('#')?;

    if !hex.chars().all(|character| character.is_ascii_hexdigit()) {
        return None;
    }

    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    let (red, green, blue) = match hex.len() {
        3 => {
            let nibble = |at: usize| {
                u8::from_str_radix(&hex[at..at + 1], 16)
                    .ok()
                    .map(|value| value * 17)
            };

            (nibble(0)?, nibble(1)?, nibble(2)?)
        }
        6 | 8 => (byte(0)?, byte(2)?, byte(4)?),
        _ => return None,
    };
    let alpha = if hex.len() == 8 {
        f64::from(byte(6)?) / 255.0
    } else {
        1.0
    };

    Some((red, green, blue, alpha))
}

/// One sRGB channel as a linear fraction, the way WCAG's luminance is defined.
fn channel(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;

    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dark_background_takes_light_ink() {
        assert_eq!(readable_ink("#161a24"), "#f4f6fb");
        assert_eq!(readable_ink("#000000"), "#f4f6fb");
    }

    #[test]
    fn a_light_background_takes_dark_ink() {
        assert_eq!(readable_ink("#ffffff"), "#10131a");
        assert_eq!(readable_ink("#f5f0e6"), "#10131a");
    }

    #[test]
    fn a_colour_it_cannot_measure_keeps_the_desktops_ink() {
        assert_eq!(readable_ink("rebeccapurple"), "#f4f6fb");
    }

    #[test]
    fn a_hex_background_is_drawn_with_the_skins_opacity() {
        assert_eq!(with_alpha("#161a24", 0.5), "rgba(22, 26, 36, 0.500)");
    }

    #[test]
    fn a_colour_that_is_not_hex_is_left_alone() {
        assert_eq!(with_alpha("rgba(1, 2, 3, 0.4)", 0.5), "rgba(1, 2, 3, 0.4)");
    }

    #[test]
    fn a_skin_names_the_colour_it_was_given_and_falls_back_for_the_rest() {
        let skin = Skin::from_alist(&[
            (
                "background".to_owned(),
                SchemeValue::Text("#000000".to_owned()),
            ),
            ("radius".to_owned(), SchemeValue::Integer(24)),
        ]);

        assert_eq!(skin.background, "#000000");
        assert_eq!(skin.radius, 24);
        assert_eq!(skin.ink(), "#f4f6fb");
        assert_eq!(skin.accent, Skin::default().accent);
    }

    #[test]
    fn a_radius_outside_the_card_is_clamped() {
        let skin = Skin::from_alist(&[("radius".to_owned(), SchemeValue::Integer(400))]);

        assert_eq!(skin.radius, 48);
    }
}
