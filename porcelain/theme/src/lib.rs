//! Porcelain's design tokens: every color, size and timing the desktop draws with.
//!
//! Generated from Porcelain's design tokens (`tokens.toml` in the design repository) and copied
//! into each repository that builds with it. Don't edit it: change the tokens and sync. A test
//! (`tests/untouched.rs`) fails if a file here was edited by hand. The crate has no
//! dependencies, so the compositor, the shell and apps can all use it.
//!
//! Units: sizes are logical pixels (`f64`), times are milliseconds (`u32`, names end in `_MS`),
//! amounts are fractions (`f64`, 35% is `0.35`), counts are `usize`.

mod accent;
#[rustfmt::skip]
mod tokens;

pub use accent::Accent;
#[cfg(feature = "serde")]
pub use accent::text as accent_text;
pub use tokens::*;

/// The niri configuration generated from the same tokens: blur, window animations and corner
/// radii. Installed as `porcelain.kdl` next to niri's `config.kdl`, which includes it.
pub const NIRI_KDL: &str = include_str!("../niri/porcelain.kdl");

/// The folder with `tokens.slint`: the same tokens as a Slint global called `Tokens`, for build
/// scripts that compile Slint files.
pub const SLINT_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/slint");

/// The text of `tokens.slint`.
pub const SLINT: &str = include_str!("../slint/tokens.slint");

/// An sRGB color with straight (not premultiplied) alpha, each channel 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    /// An opaque color from `0xRRGGBB`.
    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xff) as f32 / 255.,
            g: ((rgb >> 8) & 0xff) as f32 / 255.,
            b: (rgb & 0xff) as f32 / 255.,
            a: 1.,
        }
    }

    /// This color with opacity `a`.
    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// This color with its opacity multiplied by `factor`.
    pub const fn fade(self, factor: f32) -> Self {
        Self {
            a: self.a * factor,
            ..self
        }
    }

    /// Red, green, blue and alpha, with the colors multiplied by alpha.
    pub const fn premultiplied(self) -> [f32; 4] {
        [self.r * self.a, self.g * self.a, self.b * self.a, self.a]
    }

    /// The color `t` of the way from this one to `other`: exactly this one at 0, `other` at 1.
    pub const fn mix(self, other: Self, t: f32) -> Self {
        Self {
            r: self.r * (1. - t) + other.r * t,
            g: self.g * (1. - t) + other.g * t,
            b: self.b * (1. - t) + other.b * t,
            a: self.a * (1. - t) + other.a * t,
        }
    }
}

impl Palette {
    /// The palette `t` of the way from this one to `other`, for crossfading light and dark.
    pub const fn mix(&self, other: &Self, t: f32) -> Self {
        tokens::mix_palettes(self, other, t)
    }
}

/// A cubic Bézier easing curve from (0, 0) to (1, 1), written as in CSS's `cubic-bezier()`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Curve {
    pub const fn new(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self { x1, y1, x2, y2 }
    }

    const fn bezier(t: f64, p1: f64, p2: f64) -> f64 {
        let u = 1. - t;
        3. * u * u * t * p1 + 3. * u * t * t * p2 + t * t * t
    }

    /// Progress at time `x`, both 0 to 1. Progress may pass 1 on a curve that overshoots.
    pub const fn y(&self, x: f64) -> f64 {
        if x <= 0. {
            return 0.;
        }
        if x >= 1. {
            return 1.;
        }
        // x(t) only rises for control points inside 0..1: bisect for t.
        let (mut lo, mut hi) = (0., 1.);
        let mut i = 0;
        while i < 32 {
            let mid = (lo + hi) / 2.;
            if Self::bezier(mid, self.x1, self.x2) < x {
                lo = mid;
            } else {
                hi = mid;
            }
            i += 1;
        }
        Self::bezier((lo + hi) / 2., self.y1, self.y2)
    }
}

/// A timed animation on a curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Animation {
    pub ms: u32,
    pub curve: Curve,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glide_never_overshoots() {
        let glide = motion::GLIDE;
        assert_eq!(glide.y(0.), 0.);
        assert_eq!(glide.y(1.), 1.);
        assert!(glide.y(0.25) > 0.6);
        assert!((1..100).all(|i| glide.y(f64::from(i) / 100.) <= 1.));
    }

    #[test]
    fn settle_passes_its_end_by_two_percent() {
        let mut peak: f64 = 0.;
        for i in 1..1000 {
            peak = peak.max(motion::SETTLE.y(f64::from(i) / 1000.));
        }
        assert!(peak > 1.015 && peak < 1.025, "{peak}");
    }

    #[test]
    fn colors_read_as_written() {
        let text = LIGHT.text;
        assert_eq!(text, Color::hex(0x223149));
        assert_eq!(DARK.secondary_text, Color::hex(0xFFFFFF).with_alpha(0.85));
        assert_eq!(LIGHT.status_red, DARK.status_red);
        assert_eq!(LIGHT.mix(&DARK, 0.), LIGHT);
        assert_eq!(LIGHT.mix(&DARK, 1.), DARK);
    }
}
