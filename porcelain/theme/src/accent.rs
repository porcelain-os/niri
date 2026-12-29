//! The user's own accent color, instead of Porcelain's quiet green-blue. Every color that leans to
//! that green-blue follows it: what is pressed, on or chosen takes the color itself, and text,
//! lines and glass only its hue. How light each one is hardly changes, so words stay readable.

use crate::{Color, DARK, LIGHT, Palette};

/// An opaque color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Accent {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Accent {
    /// Reads `#RRGGBB`.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let rgb = u32::from_str_radix(digits, 16).ok()?;
        let [_, r, g, b] = rgb.to_be_bytes();
        Some(Self { r, g, b })
    }

    pub fn color(self) -> Color {
        Color::hex(u32::from_be_bytes([0, self.r, self.g, self.b]))
    }
}

impl std::fmt::Display for Accent {
    /// Writes `#RRGGBB`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// A color as people see it (Oklch): how light it is, how strong, and which hue, in radians.
#[derive(Debug, Clone, Copy)]
struct Seen {
    light: f32,
    strong: f32,
    hue: f32,
}

impl Seen {
    fn of(color: Color) -> Self {
        let linear = |v: f32| {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let (r, g, b) = (linear(color.r), linear(color.g), linear(color.b));
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
        let b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
        Self {
            light: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
            strong: a.hypot(b),
            hue: b.atan2(a),
        }
    }

    /// Straight red, green and blue; outside 0 to 1 if a screen can't show it.
    fn rgb(self) -> [f32; 3] {
        let (a, b) = (self.strong * self.hue.cos(), self.strong * self.hue.sin());
        let l = (self.light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (self.light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (self.light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
        .map(|v| {
            if v <= 0.003_130_8 {
                v * 12.92
            } else {
                1.055 * v.powf(1. / 2.4) - 0.055
            }
        })
    }

    /// The closest color that a screen can show, with this lightness and hue.
    fn color(self, a: f32) -> Color {
        let shows = |rgb: [f32; 3]| rgb.iter().all(|v| (-0.001..=1.001).contains(v));
        let mut rgb = self.rgb();
        if !shows(rgb) {
            let (mut weak, mut strong) = (0., self.strong);
            for _ in 0..12 {
                let middle = (weak + strong) / 2.;
                let tried = Self {
                    strong: middle,
                    ..self
                };
                if shows(tried.rgb()) {
                    weak = middle;
                } else {
                    strong = middle;
                }
            }
            rgb = Self {
                strong: weak,
                ..self
            }
            .rgb();
        }
        let [r, g, b] = rgb.map(|v| v.clamp(0., 1.));
        Color { r, g, b, a }
    }

    /// Whether it leans to the green-blue or blue of Porcelain's light mode: not white, not a
    /// status color.
    fn is_ours(self) -> bool {
        let degrees = self.hue.to_degrees().rem_euclid(360.);
        self.strong > 0.001 && (190.0..=290.).contains(&degrees)
    }
}

/// What is filled with the accent stays at least this dark in light mode, so that white on it can
/// be seen; words in the accent are darker still, to be read on glass.
const LIGHTEST_FILL: f32 = 0.62;
const LIGHTEST_WORDS: f32 = 0.48;
/// And in dark mode at least this light, against dark glass.
const DARKEST_IN_DARK: f32 = 0.74;
const LIGHTEST_IN_DARK: f32 = 0.86;

impl Palette {
    /// The colors of a mode, with the user's own accent if there is one.
    pub fn of(dark: bool, accent: Option<Accent>) -> Self {
        thread_local! {
            /// The last one for each mode: it is asked for all the time and rarely changes.
            static LAST: std::cell::Cell<[Option<(Accent, Palette)>; 2]> =
                const { std::cell::Cell::new([None; 2]) };
        }
        let Some(accent) = accent else {
            return if dark { DARK } else { LIGHT };
        };
        let mut last = LAST.get();
        if let Some((_, palette)) = last[usize::from(dark)].filter(|(of, _)| *of == accent) {
            return palette;
        }
        let palette = if dark {
            in_dark(accent)
        } else {
            in_light(accent)
        };
        last[usize::from(dark)] = Some((accent, palette));
        LAST.set(last);
        palette
    }

    /// The colors that are the accent, or filled with it.
    fn fills(&mut self) -> [&mut Color; 17] {
        [
            &mut self.glow,
            &mut self.bar_glow,
            &mut self.bar_accent,
            &mut self.main_start,
            &mut self.main_end,
            &mut self.main_edge,
            &mut self.main_pressed,
            &mut self.app_tile_opposite_start,
            &mut self.app_tile_opposite_end,
            &mut self.app_tile_glow,
            &mut self.chip,
            &mut self.bud,
            &mut self.ink,
            &mut self.switch_on,
            &mut self.selection,
            &mut self.ring,
            &mut self.accent,
        ]
    }
}

fn in_light(accent: Accent) -> Palette {
    let (chosen, ours) = (Seen::of(accent.color()), Seen::of(LIGHT.accent));
    let gray = chosen.strong < 0.01;
    let strength = if gray {
        0.
    } else {
        chosen.strong / ours.strong
    };

    // Quiet colors take the hue, but never become stronger than they were.
    let quiet = |color: Color| {
        let seen = Seen::of(color);
        if !seen.is_ours() {
            return color;
        }
        let strong = seen.strong * strength.min(1.);
        Seen {
            strong,
            hue: chosen.hue,
            ..seen
        }
        .color(color.a)
    };
    let mut palette = LIGHT.map(quiet);
    let mut original = LIGHT;
    for (to, from) in palette.fills().into_iter().zip(original.fills()) {
        let seen = Seen::of(*from);
        let light =
            (seen.light + chosen.light - ours.light).clamp(seen.light.min(0.4), LIGHTEST_FILL);
        *to = Seen {
            light,
            strong: seen.strong * strength,
            hue: chosen.hue,
        }
        .color(from.a);
    }
    let accent_words = Seen::of(palette.accent);
    palette.accent = Seen {
        light: accent_words.light.min(LIGHTEST_WORDS),
        ..accent_words
    }
    .color(1.);
    palette
}

/// Dark mode has white where light mode has the accent, so only those colors change.
fn in_dark(accent: Accent) -> Palette {
    let chosen = Seen::of(accent.color());
    let mut palette = DARK;
    if chosen.strong < 0.01 {
        return palette;
    }
    let color = Seen {
        light: chosen.light.clamp(DARKEST_IN_DARK, LIGHTEST_IN_DARK),
        ..chosen
    }
    .color(1.);
    for fill in palette.fills() {
        *fill = color.with_alpha(fill.a);
    }
    palette
}

/// For a field `Option<Accent>` in a file: `#[serde(with = "porcelain_theme::accent_text")]`.
#[cfg(feature = "serde")]
pub mod text {
    use serde::{Deserialize as _, Deserializer, Serializer};

    use super::Accent;

    #[allow(clippy::missing_errors_doc)]
    pub fn serialize<S: Serializer>(accent: &Option<Accent>, to: S) -> Result<S::Ok, S::Error> {
        match accent {
            Some(accent) => to.collect_str(accent),
            None => to.serialize_none(),
        }
    }

    /// Something that isn't a color is no reason to lose the rest of the file.
    #[allow(clippy::missing_errors_doc)]
    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Accent>, D::Error> {
        let text = Option::<String>::deserialize(from)?;
        Ok(text.as_deref().and_then(Accent::parse))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Accent = Accent {
        r: 0xC8,
        g: 0x32,
        b: 0x3C,
    };
    const YELLOW: Accent = Accent {
        r: 0xF2,
        g: 0xD0,
        b: 0x20,
    };
    const GRAY: Accent = Accent {
        r: 0x70,
        g: 0x70,
        b: 0x70,
    };

    /// How well two colors stand apart (WCAG): 1 is not at all, 21 is black on white.
    fn contrast(a: Color, b: Color) -> f32 {
        let light = |c: Color| {
            let linear = |v: f32| ((v + 0.055) / 1.055).powf(2.4);
            0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn it_is_read_and_written() {
        assert_eq!(Accent::parse("#C8323C"), Some(RED));
        assert_eq!(RED.to_string(), "#C8323C");
        for wrong in ["C8323C", "#C8323", "#C8323CFF", "#+8323C", "red", ""] {
            assert_eq!(Accent::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_color_survives_the_way_there_and_back() {
        for hex in [0x223149, 0xC8323C, 0xF2D020, 0xFFFFFF, 0x000000] {
            let color = Color::hex(hex);
            let back = Seen::of(color).color(1.);
            for (a, b) in [(color.r, back.r), (color.g, back.g), (color.b, back.b)] {
                assert!((a - b).abs() < 0.004, "{hex:06X}: {color:?} {back:?}");
            }
        }
    }

    #[test]
    fn without_one_nothing_changes() {
        assert_eq!(Palette::of(false, None), LIGHT);
        assert_eq!(Palette::of(true, None), DARK);
    }

    #[test]
    fn nothing_blue_is_left() {
        for accent in [RED, YELLOW, GRAY] {
            Palette::of(false, Some(accent)).map(|color| {
                let seen = Seen::of(color);
                assert!(
                    !seen.is_ours() || seen.strong < 0.004,
                    "{accent}: {color:?}"
                );
                color
            });
        }
    }

    #[test]
    fn status_colors_stay() {
        for dark in [false, true] {
            let palette = Palette::of(dark, Some(RED));
            assert_eq!(palette.status_red, LIGHT.status_red);
            assert_eq!(palette.status_yellow, LIGHT.status_yellow);
            assert_eq!(palette.status_green, LIGHT.status_green);
        }
        assert_eq!(Palette::of(false, Some(YELLOW)).red_words, LIGHT.red_words);
    }

    #[test]
    fn everything_can_be_read() {
        let white = Color::hex(0xFFFFFF);
        for r in (0..=255).step_by(51) {
            for g in (0..=255).step_by(51) {
                for b in (0..=255).step_by(51) {
                    let accent = Accent { r, g, b };
                    let light = Palette::of(false, Some(accent));
                    assert!(contrast(light.text, white) > 9., "{accent}");
                    assert!(contrast(light.secondary_text, white) > 6., "{accent}");
                    assert!(contrast(light.accent, white) > 5., "{accent}");
                    assert!(contrast(light.ink.with_alpha(1.), white) > 3., "{accent}");
                    assert!(contrast(light.bar_accent, white) > 3., "{accent}");
                    let dark = Palette::of(true, Some(accent));
                    assert!(contrast(dark.accent, dark.solid) > 5., "{accent}");
                    assert!(contrast(dark.bar_accent, dark.on_accent) > 5., "{accent}");
                }
            }
        }
    }
}
