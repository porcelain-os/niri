//! Porcelain: settings for Porcelain OS's own additions to niri.
//!
//! ```kdl
//! porcelain {
//!     dark-mode
//!     reduce-transparency
//!     reduce-motion
//! }
//! ```

pub use porcelain_theme as theme;

use crate::animations::Curve;
use crate::appearance::{BackgroundEffect, Blur, Color, Glass, Hold};
use crate::utils::{Flag, MergeWith};

/// Porcelain OS appearance settings.
///
/// They style what the compositor draws itself, such as the title bars of windows that use
/// server-side decorations.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Porcelain {
    /// Dark mode instead of the default light mode.
    pub dark_mode: bool,
    /// Draw glass as a solid color, without blur or translucency.
    pub reduce_transparency: bool,
    /// Replace scaling, sliding and settling with plain fades.
    pub reduce_motion: bool,
    /// The user's own accent color, instead of Porcelain's.
    pub accent: Option<theme::Accent>,
}

#[derive(knuffel::Decode, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PorcelainPart {
    #[knuffel(child)]
    pub dark_mode: Option<Flag>,
    #[knuffel(child)]
    pub reduce_transparency: Option<Flag>,
    #[knuffel(child)]
    pub reduce_motion: Option<Flag>,
}

impl MergeWith<PorcelainPart> for Porcelain {
    fn merge_with(&mut self, part: &PorcelainPart) {
        merge!((self, part), dark_mode, reduce_transparency, reduce_motion);
    }
}

/// Porcelain: Reduce motion's fade, which replaces scales, slides and settles.
pub const REDUCED_MOTION_MS: u32 = theme::motion::REDUCED_FADE_MS;

/// Porcelain: "calm glide", the curve for everything.
pub const GLIDE: Curve = curve(theme::motion::GLIDE);

/// Porcelain: a design token curve, as niri's.
pub const fn curve(curve: theme::Curve) -> Curve {
    Curve::CubicBezier(curve.x1, curve.y1, curve.x2, curve.y2)
}

/// Porcelain: a design token color, as niri's.
pub const fn color(color: theme::Color) -> Color {
    Color::new_unpremul(color.r, color.g, color.b, color.a)
}

impl Blur {
    /// The glass of the top bar and the dock: clearer in light mode. Menus keep the strong
    /// blur, so that words behind them don't show through.
    pub fn large(self) -> Self {
        if self.hold != Hold::Dark {
            return self;
        }
        Self {
            offset: theme::glass::LIGHT_BLUR_OFFSET as f64,
            noise: theme::glass::LIGHT_NOISE,
            saturation: theme::glass::LIGHT_SATURATION,
            ..self
        }
    }

    /// The glass of windows: like [`Self::large`], but clearer still in light mode, where it holds
    /// back less.
    pub fn window(self) -> Self {
        let mut blur = self.large();
        if blur.hold == Hold::Dark {
            blur.hold = Hold::WindowDark;
        }
        blur
    }
}

impl BackgroundEffect {
    /// The glass to draw: the one that a rule asks for, or else the `usual` one of the surface.
    /// `blur` is the config's.
    pub fn glass_config(&self, blur: Blur, usual: fn(Blur) -> Blur) -> Blur {
        match self.glass {
            Some(Glass::Window) => blur.window(),
            None => usual(blur),
        }
    }
}

impl Porcelain {
    /// The colors of the mode, with the user's accent.
    pub fn palette(&self) -> theme::Palette {
        theme::Palette::of(self.dark_mode, self.accent)
    }

    /// The desktop's base color to use, from the config's: it follows dark mode if it's
    /// Porcelain's own. It shows before the wallpaper does, so the wrong one would flash at login.
    pub fn background_color(&self, configured: Color) -> Color {
        let light = color(theme::LIGHT.desktop_bottom);
        if configured == light {
            color(self.palette().desktop_bottom)
        } else {
            configured
        }
    }

    /// The glass to use: it keeps text readable in light or dark mode. With Reduce transparency
    /// there is none.
    pub fn blur(&self, configured: Blur) -> Blur {
        Blur {
            off: configured.off || self.reduce_transparency,
            hold: if self.dark_mode {
                Hold::Bright
            } else {
                Hold::Dark
            },
            ..configured
        }
    }

    /// The animations to use: with Reduce motion, every window animation is a plain 120 ms
    /// fade, and workspace switches and the overview crossfade the whole screen instead of
    /// sliding or zooming.
    pub fn animations(&self, animations: &crate::Animations) -> crate::Animations {
        use crate::animations::{Curve, EasingParams, Kind};

        let mut animations = animations.clone();
        if !self.reduce_motion {
            return animations;
        }
        let fade = Kind::Easing(EasingParams {
            duration_ms: REDUCED_MOTION_MS,
            curve: Curve::Linear,
        });
        animations.window_open.anim.kind = fade;
        animations.window_open.custom_shader = None;
        animations.window_close.anim.kind = fade;
        animations.window_close.custom_shader = None;
        animations.window_movement.0.off = true;
        animations.window_resize.anim.off = true;
        animations.horizontal_view_movement.0.off = true;
        animations.workspace_switch.0.off = true;
        animations.overview_open_close.0.off = true;
        animations
    }
}
