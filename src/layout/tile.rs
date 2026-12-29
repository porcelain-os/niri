use core::f64;
use std::cmp::min;
use std::rc::Rc;
use std::time::Duration;

use niri_config::porcelain::theme;
use niri_config::utils::MergeWith as _;
use niri_config::{Color, CornerRadius, GradientInterpolation};
use niri_ipc::WindowLayout;
use smithay::backend::renderer::element::utils::{
    Relocate, RelocateRenderElement, RescaleRenderElement,
};
use smithay::backend::renderer::element::{Element, Kind};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::utils::{Logical, Point, Rectangle, Scale, Size};

use super::focus_ring::{FocusRing, FocusRingRenderElement};
use super::opening_window::{OpenAnimation, OpeningWindowRenderElement, OPEN_FROM_SCALE};
use super::shadow::Shadow;
use super::title_bar::{self, TitleBar, TitleBarHit, TitleBarRenderElement};
use super::{
    HitType, LayoutElement, LayoutElementRenderElement, LayoutElementRenderSnapshot, Options,
    SizeFrac, RESIZE_ANIMATION_THRESHOLD,
};
use crate::animation::{Animation, Clock};
use crate::layout::SizingMode;
use crate::niri_render_elements;
use crate::render_helpers::background_effect::{
    animate_glass, AnimatedGlass, BackgroundEffect, BackgroundEffectElement, LastGlass, PassGuard,
    RenderParams,
};
use crate::render_helpers::border::BorderRenderElement;
use crate::render_helpers::clipped_surface::{ClippedSurfaceRenderElement, RoundedCornerDamage};
use crate::render_helpers::damage::ExtraDamage;
use crate::render_helpers::offscreen::{OffscreenBuffer, OffscreenRenderElement};
use crate::render_helpers::renderer::NiriRenderer;
use crate::render_helpers::resize::ResizeRenderElement;
use crate::render_helpers::shadow::ShadowRenderElement;
use crate::render_helpers::snapshot::RenderSnapshot;
use crate::render_helpers::solid_color::{SolidColorBuffer, SolidColorRenderElement};
use crate::render_helpers::window_frame::{Cover, WindowFrame, WindowFrameRenderElement};
use crate::render_helpers::xray::{Xray, XrayPos};
use crate::render_helpers::{RenderCtx, RenderTarget};
use crate::utils::transaction::Transaction;
use crate::utils::{
    baba_is_float_offset, round_logical_in_physical, round_logical_in_physical_max1, ResizeEdge,
};

/// Toplevel window with decorations.
#[derive(Debug)]
pub struct Tile<W: LayoutElement> {
    /// The toplevel window itself.
    window: W,

    /// The border around the window.
    border: FocusRing,

    /// The focus ring around the window.
    focus_ring: FocusRing,

    /// The shadow around the window.
    shadow: Shadow,

    /// Porcelain: the compositor-drawn title bar, for windows with server-side decorations.
    title_bar: TitleBar,

    /// Porcelain: the glass behind the title bar and, if it is glass all over, the window: one
    /// piece, so there is no seam.
    glass: BackgroundEffect,

    /// Porcelain: what the glass covers, relative to the tile.
    glass_area: Option<GlassArea>,

    /// Porcelain: the solid color behind a glass window with Reduce transparency.
    solid_backing: BorderRenderElement,

    /// Porcelain: the soft shadow and the light along the edge.
    window_frame: WindowFrame,

    /// Porcelain: how strong the shadow is, 0 to 1. See `set_shadow_strength()`.
    shadow_strength: f64,

    /// Porcelain: whether the window uses server-side decorations and so gets a title bar.
    ///
    /// Cached from the window's committed decoration mode in `update_window()`.
    has_title_bar: bool,

    /// This tile's current sizing mode.
    ///
    /// This will update only when the `window` actually goes maximized or fullscreen, rather than
    /// right away, to avoid black backdrop flicker before the window has had a chance to resize.
    sizing_mode: SizingMode,

    /// The black backdrop for fullscreen windows.
    fullscreen_backdrop: SolidColorBuffer,

    /// Whether the tile should float upon unfullscreening.
    pub(super) restore_to_floating: bool,

    /// The size that the window should assume when going floating.
    ///
    /// This is generally the last size the window had when it was floating. It can be unknown if
    /// the window starts out in the tiling layout or fullscreen.
    pub(super) floating_window_size: Option<Size<i32, Logical>>,

    /// The position that the tile should assume when going floating, relative to the floating
    /// space working area.
    ///
    /// This is generally the last position the tile had when it was floating. It can be unknown if
    /// the window starts out in the tiling layout.
    pub(super) floating_pos: Option<Point<f64, SizeFrac>>,

    /// Currently selected preset width index when this tile is floating.
    pub(super) floating_preset_width_idx: Option<usize>,

    /// Currently selected preset height index when this tile is floating.
    pub(super) floating_preset_height_idx: Option<usize>,

    /// The animation upon opening a window.
    open_animation: Option<OpenAnimation>,

    /// The animation of the window resizing.
    resize_animation: Option<ResizeAnimation>,

    /// The animation of a tile visually moving horizontally.
    move_x_animation: Option<MoveAnimation>,

    /// The animation of a tile visually moving vertically.
    move_y_animation: Option<MoveAnimation>,

    /// Porcelain: a move that waits for the window to resize (see
    /// [`Self::move_with_next_resize`]).
    waiting_move: Option<WaitingMove>,

    /// The animation of the tile's opacity.
    pub(super) alpha_animation: Option<AlphaAnimation>,

    /// Porcelain: minimizing or restoring.
    minimize_animation: Option<MinimizeAnimation>,

    /// Offset during the initial interactive move rubberband.
    pub(super) interactive_move_offset: Point<f64, Logical>,

    /// Snapshot of the last render for use in the close animation.
    unmap_snapshot: Option<TileRenderSnapshot>,

    /// Extra damage for clipped surface corner radius changes.
    rounded_corner_damage: RoundedCornerDamage,

    /// The view size for the tile's workspace.
    ///
    /// Used as the fullscreen target size.
    view_size: Size<f64, Logical>,

    /// Scale of the output the tile is on (and rounds its sizes to).
    scale: f64,

    /// Clock for driving animations.
    pub(super) clock: Clock,

    /// Configurable properties of the layout.
    pub(super) options: Rc<Options>,
}

niri_render_elements! {
    TileRenderElement<R> => {
        LayoutElement = LayoutElementRenderElement<R>,
        FocusRing = FocusRingRenderElement,
        SolidColor = SolidColorRenderElement,
        Opening = OpeningWindowRenderElement,
        Resize = ResizeRenderElement,
        Border = BorderRenderElement,
        Shadow = ShadowRenderElement,
        ClippedSurface = ClippedSurfaceRenderElement<R>,
        Offscreen = OffscreenRenderElement,
        ExtraDamage = ExtraDamage,
        BackgroundEffect = BackgroundEffectElement,
        // Porcelain: compositor-drawn title bar.
        TitleBar = TitleBarRenderElement,
        // Porcelain: glass behind an animated window, and the shadow and edge light.
        AnimatedGlass = AnimatedGlass,
        WindowFrame = WindowFrameRenderElement,
    }
}

/// Porcelain: what a tile's glass covers.
#[derive(Debug, Clone, Copy)]
struct GlassArea {
    area: Rectangle<f64, Logical>,
    radius: CornerRadius,
    effect: niri_config::BackgroundEffect,
    /// Whether the window is part of it, or only the title bar.
    with_window: bool,
}

pub type TileRenderSnapshot =
    RenderSnapshot<TileRenderElement<GlesRenderer>, TileRenderElement<GlesRenderer>>;

#[derive(Debug)]
struct ResizeAnimation {
    anim: Animation,
    size_from: Size<f64, Logical>,
    snapshot: LayoutElementRenderSnapshot,
    offscreen: OffscreenBuffer,
    tile_size_from: Size<f64, Logical>,
    // If the resize involved the fullscreen state at some point, this is the progress toward the
    // fullscreen state. Used for things like fullscreen backdrop alpha.
    //
    // Note that this can be set even if this specific resize is between two non-fullscreen states,
    // for example when issuing a new resize during an unfullscreen resize.
    fullscreen_progress: Option<Animation>,
    // Similar to above but for fullscreen-or-maximized.
    expanded_progress: Option<Animation>,
}

#[derive(Debug, Clone)]
struct MoveAnimation {
    anim: Animation,
    from: f64,
}

/// Porcelain: a move that starts once the window resizes.
#[derive(Debug, Clone, Copy)]
struct WaitingMove {
    /// When it starts even if the window hasn't resized.
    until: Duration,
    /// From the new place back to the one the window is still in (or still moving to).
    back: Point<f64, Logical>,
}

/// Porcelain: what a tile was in the middle of when it was given a new place.
#[derive(Debug)]
pub struct OngoingMove {
    x: Option<MoveAnimation>,
    y: Option<MoveAnimation>,
    waiting: Option<WaitingMove>,
}

/// Porcelain: how long a maximize or unmaximize waits for the app to redraw at its new size before
/// the glide starts anyway. Only an app that hangs takes this long: gliding without it would move
/// the window at its old size, then stretch it.
const MOVE_WAIT_FOR_RESIZE: Duration = Duration::from_millis(1000); // not a design value

/// Porcelain: how long that wait goes on once the app has answered without changing its size (it
/// can't, or it will in its next frame).
const MOVE_WAIT_AFTER_ANSWER: Duration = Duration::from_millis(100); // not a design value

/// Porcelain: minimizing shrinks the window toward the dock (the bottom centre of the screen
/// until there is one) while it fades out; restoring plays it backwards.
const MINIMIZE_MS: u32 = theme::motion::MINIMIZE_MS;
/// How small a minimized window gets as it reaches the dock.
const MINIMIZE_TO_SCALE: f64 = theme::motion::MINIMIZE_TO_SCALE;

#[derive(Debug)]
struct MinimizeAnimation {
    /// 0 shown, 1 minimized.
    anim: Animation,
    /// Where it shrinks to, relative to the tile's top left corner.
    target: Point<f64, Logical>,
    offscreen: OffscreenBuffer,
}

#[derive(Debug)]
pub(super) struct AlphaAnimation {
    pub(super) anim: Animation,
    /// Whether the animation should persist after it's done.
    ///
    /// This is used by things like interactive move which need to animate alpha to
    /// semitransparent, then hold it at semitransparent for a while, until the operation
    /// completes.
    pub(super) hold_after_done: bool,
    offscreen: OffscreenBuffer,
}

impl<W: LayoutElement> Tile<W> {
    pub fn new(
        window: W,
        view_size: Size<f64, Logical>,
        scale: f64,
        clock: Clock,
        options: Rc<Options>,
    ) -> Self {
        let rules = window.rules();
        let border_config = options.layout.border.merged_with(&rules.border);
        let focus_ring_config = options.layout.focus_ring.merged_with(&rules.focus_ring);
        let shadow_config = options.layout.shadow.merged_with(&rules.shadow);
        let sizing_mode = window.sizing_mode();

        // Porcelain: title bar for windows with server-side decorations.
        let has_title_bar = window.has_ssd();
        let mut title_bar = TitleBar::new(clock.clone());
        title_bar.update_config(options.porcelain, options.animations.off);
        let mut glass = BackgroundEffect::new();
        glass.update_config(options.blur.window());

        Self {
            window,
            border: FocusRing::new(border_config.into()),
            focus_ring: FocusRing::new(focus_ring_config),
            shadow: Shadow::new(shadow_config),
            title_bar,
            glass,
            glass_area: None,
            solid_backing: BorderRenderElement::empty(),
            window_frame: WindowFrame::new(),
            shadow_strength: 1.,
            has_title_bar,
            sizing_mode,
            fullscreen_backdrop: SolidColorBuffer::new((0., 0.), [0., 0., 0., 1.]),
            restore_to_floating: false,
            floating_window_size: None,
            floating_pos: None,
            floating_preset_width_idx: None,
            floating_preset_height_idx: None,
            open_animation: None,
            resize_animation: None,
            move_x_animation: None,
            move_y_animation: None,
            waiting_move: None,
            alpha_animation: None,
            minimize_animation: None,
            interactive_move_offset: Point::from((0., 0.)),
            unmap_snapshot: None,
            rounded_corner_damage: Default::default(),
            view_size,
            scale,
            clock,
            options,
        }
    }

    pub fn update_config(
        &mut self,
        view_size: Size<f64, Logical>,
        scale: f64,
        options: Rc<Options>,
    ) {
        // If preset widths or heights changed, clear our stored preset index.
        if self.options.layout.preset_column_widths != options.layout.preset_column_widths {
            self.floating_preset_width_idx = None;
        }
        if self.options.layout.preset_window_heights != options.layout.preset_window_heights {
            self.floating_preset_height_idx = None;
        }

        self.view_size = view_size;
        self.scale = scale;
        self.options = options;

        let round_max1 = |logical| round_logical_in_physical_max1(self.scale, logical);

        let rules = self.window.rules();

        let mut border_config = self.options.layout.border.merged_with(&rules.border);
        border_config.width = round_max1(border_config.width);
        self.border.update_config(border_config.into());

        let mut focus_ring_config = self
            .options
            .layout
            .focus_ring
            .merged_with(&rules.focus_ring);
        focus_ring_config.width = round_max1(focus_ring_config.width);
        self.focus_ring.update_config(focus_ring_config);

        let shadow_config = self.options.layout.shadow.merged_with(&rules.shadow);
        self.shadow.update_config(shadow_config);

        // Porcelain: light/dark mode, Reduce transparency and blur settings.
        self.title_bar
            .update_config(self.options.porcelain, self.options.animations.off);
        self.glass.update_config(self.options.blur.window());

        self.window.update_config(self.options.blur);
    }

    pub fn update_shaders(&mut self) {
        self.border.update_shaders();
        self.focus_ring.update_shaders();
        self.shadow.update_shaders();
        self.window_frame.update_shaders();
    }

    pub fn update_window(&mut self) {
        let prev_sizing_mode = self.sizing_mode;
        self.sizing_mode = self.window.sizing_mode();

        // Porcelain: the window may have switched between client- and server-side decorations.
        self.has_title_bar = self.window.has_ssd();

        if let Some(animate_from) = self.window.take_animation_snapshot() {
            let params = if let Some(resize) = self.resize_animation.take() {
                // Compute like in animated_window_size(), but using the snapshot geometry (since
                // the current one is already overwritten).
                let mut size = animate_from.size;

                let val = resize.anim.value();
                let size_from = resize.size_from;
                let tile_size_from = resize.tile_size_from;

                size.w = size_from.w + (size.w - size_from.w) * val;
                size.h = size_from.h + (size.h - size_from.h) * val;

                let mut tile_size = animate_from.size;
                if prev_sizing_mode.is_fullscreen() {
                    tile_size.w = f64::max(tile_size.w, self.view_size.w);
                    tile_size.h = f64::max(tile_size.h, self.view_size.h);
                } else if prev_sizing_mode.is_normal() && !self.border.is_off() {
                    let width = self.border.width();
                    tile_size.w += width * 2.;
                    tile_size.h += width * 2.;
                }
                // Porcelain: the title bar is part of the tile outside fullscreen.
                if !prev_sizing_mode.is_fullscreen() {
                    tile_size.h += self.title_bar_height_nonfullscreen().unwrap_or(0.);
                }

                tile_size.w = tile_size_from.w + (tile_size.w - tile_size_from.w) * val;
                tile_size.h = tile_size_from.h + (tile_size.h - tile_size_from.h) * val;

                let fullscreen_from = resize
                    .fullscreen_progress
                    .map(|anim| anim.clamped_value().clamp(0., 1.))
                    .unwrap_or(if prev_sizing_mode.is_fullscreen() {
                        1.
                    } else {
                        0.
                    });

                let expanded_from = resize
                    .expanded_progress
                    .map(|anim| anim.clamped_value().clamp(0., 1.))
                    .unwrap_or(if prev_sizing_mode.is_normal() { 0. } else { 1. });

                // Also try to reuse the existing offscreen buffer if we have one.
                (
                    size,
                    tile_size,
                    fullscreen_from,
                    expanded_from,
                    resize.offscreen,
                )
            } else {
                let size = animate_from.size;

                // Compute like in tile_size().
                let mut tile_size = size;
                if prev_sizing_mode.is_fullscreen() {
                    tile_size.w = f64::max(tile_size.w, self.view_size.w);
                    tile_size.h = f64::max(tile_size.h, self.view_size.h);
                } else if prev_sizing_mode.is_normal() && !self.border.is_off() {
                    let width = self.border.width();
                    tile_size.w += width * 2.;
                    tile_size.h += width * 2.;
                }
                // Porcelain: the title bar is part of the tile outside fullscreen.
                if !prev_sizing_mode.is_fullscreen() {
                    tile_size.h += self.title_bar_height_nonfullscreen().unwrap_or(0.);
                }

                let fullscreen_from = if prev_sizing_mode.is_fullscreen() {
                    1.
                } else {
                    0.
                };

                let expanded_from = if prev_sizing_mode.is_normal() { 0. } else { 1. };

                (
                    size,
                    tile_size,
                    fullscreen_from,
                    expanded_from,
                    OffscreenBuffer::default(),
                )
            };
            let (size_from, tile_size_from, fullscreen_from, expanded_from, offscreen) = params;

            let change = self.window.size().to_f64().to_point() - size_from.to_point();
            let change = f64::max(change.x.abs(), change.y.abs());
            let tile_change = self.tile_size().to_f64().to_point() - tile_size_from.to_point();
            let tile_change = f64::max(tile_change.x.abs(), tile_change.y.abs());
            let change = f64::max(change, tile_change);
            if change > RESIZE_ANIMATION_THRESHOLD {
                let anim = Animation::new(
                    self.clock.clone(),
                    0.,
                    1.,
                    0.,
                    self.options.animations.window_resize.anim,
                );

                let fullscreen_to = if self.sizing_mode.is_fullscreen() {
                    1.
                } else {
                    0.
                };
                let expanded_to = if self.sizing_mode.is_normal() { 0. } else { 1. };
                let fullscreen_progress = (fullscreen_from != fullscreen_to)
                    .then(|| anim.restarted(fullscreen_from, fullscreen_to, 0.));
                let expanded_progress = (expanded_from != expanded_to)
                    .then(|| anim.restarted(expanded_from, expanded_to, 0.));

                self.resize_animation = Some(ResizeAnimation {
                    anim,
                    size_from,
                    snapshot: animate_from,
                    offscreen,
                    tile_size_from,
                    fullscreen_progress,
                    expanded_progress,
                });

                // Porcelain: the window started resizing; the move that waited starts with it. A
                // commit that doesn't change the size (say, the app noticing it was focused)
                // keeps it waiting.
                self.start_waiting_move();
            } else {
                self.resize_animation = None;
            }
        }

        // Porcelain: the app went maximized (or back) but kept its size: don't wait much longer.
        if self.sizing_mode != prev_sizing_mode {
            if let Some(waiting) = &mut self.waiting_move {
                waiting.until = min(waiting.until, self.clock.now() + MOVE_WAIT_AFTER_ANSWER);
            }
        }

        let round_max1 = |logical| round_logical_in_physical_max1(self.scale, logical);

        let rules = self.window.rules();
        let mut border_config = self.options.layout.border.merged_with(&rules.border);
        border_config.width = round_max1(border_config.width);
        self.border.update_config(border_config.into());

        let mut focus_ring_config = self
            .options
            .layout
            .focus_ring
            .merged_with(&rules.focus_ring);
        focus_ring_config.width = round_max1(focus_ring_config.width);
        self.focus_ring.update_config(focus_ring_config);

        let shadow_config = self.options.layout.shadow.merged_with(&rules.shadow);
        self.shadow.update_config(shadow_config);

        let window_size = self.window_size();
        let radius = self
            .window_corner_radius()
            .fit_to(window_size.w as f32, window_size.h as f32);
        self.rounded_corner_damage.set_corner_radius(radius);
    }

    pub fn advance_animations(&mut self) {
        // Porcelain: the title bar's hover fade.
        self.title_bar.advance_animations();

        if let Some(open) = &mut self.open_animation {
            if open.is_done() {
                self.open_animation = None;
            }
        }

        if let Some(resize) = &mut self.resize_animation {
            if resize.anim.is_done() {
                self.resize_animation = None;
            }
        }

        // Porcelain: the app took too long to resize; glide anyway.
        if self
            .waiting_move
            .is_some_and(|waiting| waiting.until <= self.clock.now())
        {
            self.start_waiting_move();
        }

        if let Some(move_) = &mut self.move_x_animation {
            if move_.anim.is_done() {
                self.move_x_animation = None;
            }
        }
        if let Some(move_) = &mut self.move_y_animation {
            if move_.anim.is_done() {
                self.move_y_animation = None;
            }
        }

        if let Some(alpha) = &mut self.alpha_animation {
            if !alpha.hold_after_done && alpha.anim.is_done() {
                self.alpha_animation = None;
            }
        }

        if let Some(minimize) = &self.minimize_animation {
            if minimize.anim.is_done() {
                self.minimize_animation = None;
            }
        }
    }

    /// Porcelain: animates minimizing (toward `target`, relative to the tile) or restoring,
    /// from wherever an unfinished one is.
    pub fn animate_minimize(&mut self, minimized: bool, target: Point<f64, Logical>) {
        let (from, offscreen) = match self.minimize_animation.take() {
            Some(old) => (old.anim.clamped_value().clamp(0., 1.), old.offscreen),
            None => (if minimized { 0. } else { 1. }, OffscreenBuffer::default()),
        };
        let to = if minimized { 1. } else { 0. };
        let kind = if self.options.porcelain.reduce_motion {
            niri_config::animations::Kind::Easing(niri_config::animations::EasingParams {
                duration_ms: niri_config::porcelain::REDUCED_MOTION_MS,
                curve: niri_config::animations::Curve::Linear,
            })
        } else {
            niri_config::animations::Kind::Easing(niri_config::animations::EasingParams {
                duration_ms: MINIMIZE_MS,
                curve: niri_config::porcelain::GLIDE,
            })
        };
        let config = niri_config::Animation {
            off: self.options.animations.off,
            kind,
        };
        self.minimize_animation = Some(MinimizeAnimation {
            anim: Animation::new(self.clock.clone(), from, to, 0., config),
            target,
            offscreen,
        });
    }

    /// Porcelain: whether a minimize or restore is playing (a minimized window is drawn until
    /// it has shrunk away).
    pub fn is_minimize_animating(&self) -> bool {
        self.minimize_animation.is_some()
    }

    pub fn are_animations_ongoing(&self) -> bool {
        self.are_transitions_ongoing()
            || self.window.rules().baba_is_float == Some(true)
            // Porcelain: the title bar's hover fade.
            || self.title_bar.are_animations_ongoing()
    }

    pub fn are_transitions_ongoing(&self) -> bool {
        self.open_animation.is_some()
            || self.minimize_animation.is_some()
            || self.resize_animation.is_some()
            || self.move_x_animation.is_some()
            || self.move_y_animation.is_some()
            || self.waiting_move.is_some()
            || self
                .alpha_animation
                .as_ref()
                .is_some_and(|alpha| !alpha.anim.is_done())
    }

    pub fn update_render_elements(&mut self, is_active: bool, view_rect: Rectangle<f64, Logical>) {
        let rules = self.window.rules();
        let animated_tile_size = self.animated_tile_size();
        let expanded_progress = self.expanded_progress();

        let draw_border_with_background = rules
            .draw_border_with_background
            .unwrap_or_else(|| !self.window.has_ssd());
        let border_width = self.visual_border_width().unwrap_or(0.);

        // Do the inverse of tile_size() in order to handle the unfullscreen animation for windows
        // that were smaller than the fullscreen size, and therefore their animated_window_size() is
        // currently much smaller than the tile size.
        let mut border_window_size = animated_tile_size;
        border_window_size.w -= border_width * 2.;
        border_window_size.h -= border_width * 2.;

        // FIXME: this takes into account the animation from normal sizing mode to
        // maximized/fullscreen, but it doesn't take into account the corner radius animation from
        // the window itself.
        //
        // Currently, an easy way to see the problem is to start from a window with a nonzero
        // radius, then go from windowed fullscreen (that forces 0 radius) to regular fullscreen.
        // At the start of the animation, windowed fullscreen becomes false, but the window hasn't
        // animated to the normal fullscreen yet, so the radius here jumps to its nonzero value,
        // even though it should remain zero throughout.
        //
        // Later, when windows get the surface shape protocol with radii, this issue will happen
        // when that changes between animated commits.
        let radius = self
            .window
            .geometry_corner_radius()
            .expanded_by(border_width as f32)
            .scaled_by(1. - self.corner_progress() as f32);
        self.border.update_render_elements(
            border_window_size,
            is_active,
            !draw_border_with_background,
            self.window.is_urgent(),
            Rectangle::new(
                view_rect.loc - Point::from((border_width, border_width)),
                view_rect.size,
            ),
            radius,
            self.scale,
            1. - expanded_progress as f32,
        );

        let radius = if self.visual_border_width().is_some() {
            radius
        } else {
            self.window
                .geometry_corner_radius()
                .scaled_by(1. - self.corner_progress() as f32)
        };
        self.shadow.update_render_elements(
            animated_tile_size,
            is_active,
            radius,
            self.scale,
            1. - expanded_progress as f32,
        );

        let draw_focus_ring_with_background = if self.border.is_off() {
            draw_border_with_background
        } else {
            false
        };
        let radius = radius.expanded_by(self.focus_ring.width() as f32);
        self.focus_ring.update_render_elements(
            animated_tile_size,
            is_active,
            !draw_focus_ring_with_background,
            self.window.is_urgent(),
            view_rect,
            radius,
            self.scale,
            1. - expanded_progress as f32,
        );

        self.fullscreen_backdrop.resize(animated_tile_size);

        // Porcelain: the title bar takes the window's top corners.
        if self.title_bar_height().is_some() {
            let radius = self.window.geometry_corner_radius();
            let radius = CornerRadius {
                top_left: radius.top_left,
                top_right: radius.top_right,
                bottom_right: 0.,
                bottom_left: 0.,
            }
            .scaled_by(1. - self.corner_progress() as f32);
            self.title_bar.update_render_elements(
                self.animated_window_size().w,
                is_active,
                radius,
                self.scale,
                self.window.title_bar_controls(),
                self.window.has_parent(),
                self.window.glass().is_some(),
            );
        }

        self.update_glass(1. - expanded_progress as f32);
    }

    /// Porcelain: updates the glass, the shadow and the edge light for the current size.
    ///
    /// `frame_alpha` is how visible the shadow and the edge light are.
    fn update_glass(&mut self, frame_alpha: f32) {
        let radius = self
            .window
            .geometry_corner_radius()
            .scaled_by(1. - self.corner_progress() as f32);
        let window = Rectangle::new(self.window_loc(), self.animated_window_size());
        let bar_height = self.title_bar_height();
        let window_glass = self.window.glass();

        self.glass_area = match (window_glass, bar_height) {
            (None, None) => None,
            (Some(effect), bar_height) => {
                let mut area = window;
                let bar_height = bar_height.unwrap_or(0.);
                area.loc.y -= bar_height;
                area.size.h += bar_height;
                Some(GlassArea {
                    area,
                    radius,
                    effect,
                    with_window: true,
                })
            }
            (None, Some(bar_height)) => Some(GlassArea {
                area: Rectangle::new(
                    window.loc - Point::from((0., bar_height)),
                    Size::from((window.size.w, bar_height)),
                ),
                radius: CornerRadius {
                    bottom_left: 0.,
                    bottom_right: 0.,
                    ..radius
                },
                effect: niri_config::BackgroundEffect {
                    blur: Some(true),
                    xray: Some(false),
                    noise: None,
                    saturation: None,
                    glass: None,
                },
                with_window: false,
            }),
        };
        if let Some(glass) = &self.glass_area {
            self.glass
                .update_render_elements(glass.radius, glass.effect, false);

            if self.options.porcelain.reduce_transparency && glass.with_window {
                let size = glass.area.size;
                let color = title_bar::solid_color(self.options.porcelain);
                self.solid_backing.update(
                    size,
                    Rectangle::from_size(size),
                    GradientInterpolation::default(),
                    color,
                    color,
                    0.,
                    Rectangle::from_size(size),
                    0.,
                    glass.radius.fit_to(size.w as f32, size.h as f32),
                    self.scale as f32,
                    1.,
                );
            }
        }

        self.window_frame.update(
            self.animated_tile_size(),
            radius,
            self.scale,
            self.options.porcelain.dark_mode,
            self.shadow_strength,
            frame_alpha,
        );
    }

    /// Porcelain: how strong the shadow is, 0 to 1. Weaker under a window that covers this one, so
    /// the shadows of stacked windows don't add up to a black rim.
    pub fn set_shadow_strength(&mut self, strength: f64) {
        self.shadow_strength = strength;
    }

    /// Porcelain: the windows in front, relative to this one. Its shadow doesn't show behind them.
    pub fn set_covers(&mut self, covers: Vec<Cover>) {
        self.window_frame.set_covers(covers);
    }

    /// Porcelain: what this window hides of the shadows behind it, when it is at `loc`.
    pub fn cover(&self, loc: Point<f64, Logical>) -> Cover {
        let alpha = self.alpha_animation.as_ref();
        let open = self.open_animation.as_ref();
        let amount = alpha.map_or(1., |alpha| alpha.anim.clamped_value() as f32)
            * open.map_or(1., |open| open.zoom_and_alpha().1);
        Cover {
            area: Rectangle::new(loc, self.animated_tile_size()),
            radius: self.window_frame.radius(),
            amount: amount.clamp(0., 1.),
        }
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn render_offset(&self) -> Point<f64, Logical> {
        let mut offset = Point::from((0., 0.));

        if let Some(move_) = &self.move_x_animation {
            offset.x += move_.from * move_.anim.value();
        }
        if let Some(move_) = &self.move_y_animation {
            offset.y += move_.from * move_.anim.value();
        }

        // Porcelain
        if let Some(waiting) = &self.waiting_move {
            offset += waiting.back;
        }

        offset += self.interactive_move_offset;

        offset
    }

    pub fn start_open_animation(&mut self) {
        // Porcelain: fade in growing from 94%, or just fade in with Reduce motion.
        let from_scale = if self.options.porcelain.reduce_motion {
            1.
        } else {
            OPEN_FROM_SCALE
        };
        self.open_animation = Some(OpenAnimation::new(
            Animation::new(
                self.clock.clone(),
                0.,
                1.,
                0.,
                self.options.animations.window_open.anim,
            ),
            from_scale,
        ));
    }

    pub fn resize_animation(&self) -> Option<&Animation> {
        self.resize_animation.as_ref().map(|resize| &resize.anim)
    }

    pub fn animate_move_from(&mut self, from: Point<f64, Logical>) {
        self.animate_move_x_from(from.x);
        self.animate_move_y_from(from.y);
    }

    pub fn animate_move_x_from(&mut self, from: f64) {
        self.animate_move_x_from_with_config(from, self.options.animations.window_movement.0);
    }

    pub fn animate_move_x_from_with_config(&mut self, from: f64, config: niri_config::Animation) {
        // Porcelain: a waiting move will start from wherever the window is drawn.
        if let Some(waiting) = &mut self.waiting_move {
            waiting.back.x += from;
            return;
        }

        let current_offset = self.render_offset().x;

        // Preserve the previous config if ongoing.
        let anim = self.move_x_animation.take().map(|move_| move_.anim);
        let anim = anim
            .map(|anim| anim.restarted(1., 0., 0.))
            .unwrap_or_else(|| Animation::new(self.clock.clone(), 1., 0., 0., config));

        self.move_x_animation = Some(MoveAnimation {
            anim,
            from: from + current_offset,
        });
    }

    pub fn animate_move_y_from(&mut self, from: f64) {
        self.animate_move_y_from_with_config(from, self.options.animations.window_movement.0);
    }

    pub fn animate_move_y_from_with_config(&mut self, from: f64, config: niri_config::Animation) {
        // Porcelain: a waiting move will start from wherever the window is drawn.
        if let Some(waiting) = &mut self.waiting_move {
            waiting.back.y += from;
            return;
        }

        let current_offset = self.render_offset().y;

        // Preserve the previous config if ongoing.
        let anim = self.move_y_animation.take().map(|move_| move_.anim);
        let anim = anim
            .map(|anim| anim.restarted(1., 0., 0.))
            .unwrap_or_else(|| Animation::new(self.clock.clone(), 1., 0., 0., config));

        self.move_y_animation = Some(MoveAnimation {
            anim,
            from: from + current_offset,
        });
    }

    pub fn offset_move_y_anim_current(&mut self, offset: f64) {
        if let Some(move_) = self.move_y_animation.as_mut() {
            // If the anim is almost done, there's little point trying to offset it; we can let
            // things jump. If it turns out like a bad idea, we could restart the anim instead.
            let value = move_.anim.value();
            if value > 0.001 {
                move_.from += offset / value;
            }
        }
    }

    pub fn stop_move_animations(&mut self) {
        self.move_x_animation = None;
        self.move_y_animation = None;
        self.waiting_move = None;
    }

    /// Porcelain: the move the tile is in the middle of.
    pub fn ongoing_move(&self) -> OngoingMove {
        OngoingMove {
            x: self.move_x_animation.clone(),
            y: self.move_y_animation.clone(),
            waiting: self.waiting_move,
        }
    }

    /// Porcelain: the tile's place just changed; the window glides there once it resizes, so that
    /// it moves and changes size together.
    ///
    /// For maximize and unmaximize: the place changes at once, but the app redraws at its new size
    /// a frame, or many, later. If the window moved first, its far edges would go one way, then
    /// back. Until then it goes on with what it was doing: usually nothing, or the rest of the
    /// `ongoing` move.
    ///
    /// `back` is from the new place to the previous one.
    pub fn move_with_next_resize(&mut self, ongoing: OngoingMove, back: Point<f64, Logical>) {
        let back = back + ongoing.waiting.map_or(Point::default(), |w| w.back);
        self.move_x_animation = ongoing.x;
        self.move_y_animation = ongoing.y;
        self.waiting_move = Some(WaitingMove {
            until: self.clock.now() + MOVE_WAIT_FOR_RESIZE,
            back,
        });
    }

    /// Porcelain: starts the move that waited for a resize, from where the window is drawn.
    fn start_waiting_move(&mut self) {
        if self.waiting_move.is_none() {
            return;
        }
        let from = self.render_offset() - self.interactive_move_offset;
        self.stop_move_animations();
        self.animate_move_from(from);
    }

    pub fn animate_alpha(&mut self, from: f64, to: f64, config: niri_config::Animation) {
        let from = from.clamp(0., 1.);
        let to = to.clamp(0., 1.);

        let (current, offscreen) = if let Some(alpha) = self.alpha_animation.take() {
            (alpha.anim.clamped_value(), alpha.offscreen)
        } else {
            (from, OffscreenBuffer::default())
        };

        self.alpha_animation = Some(AlphaAnimation {
            anim: Animation::new(self.clock.clone(), current, to, 0., config),
            hold_after_done: false,
            offscreen,
        });
    }

    pub fn ensure_alpha_animates_to_1(&mut self) {
        if let Some(alpha) = &self.alpha_animation {
            if alpha.anim.to() != 1. {
                // Cancel animation instead of starting a new one because the user likely wants to
                // see the tile right away.
                self.alpha_animation = None;
            }
        }
    }

    pub fn hold_alpha_animation_after_done(&mut self) {
        if let Some(alpha) = &mut self.alpha_animation {
            alpha.hold_after_done = true;
        }
    }

    pub fn window(&self) -> &W {
        &self.window
    }

    pub fn window_mut(&mut self) -> &mut W {
        &mut self.window
    }

    pub fn sizing_mode(&self) -> SizingMode {
        self.sizing_mode
    }

    fn fullscreen_progress(&self) -> f64 {
        if let Some(resize) = &self.resize_animation {
            if let Some(anim) = &resize.fullscreen_progress {
                return anim.clamped_value().clamp(0., 1.);
            }
        }

        if self.sizing_mode.is_fullscreen() {
            1.
        } else {
            0.
        }
    }

    /// Porcelain: how far the corners have gone square.
    ///
    /// Upstream squares them for maximized windows too; the deck says maximized windows keep
    /// their corners, so only fullscreen squares them.
    fn corner_progress(&self) -> f64 {
        self.fullscreen_progress()
    }

    fn expanded_progress(&self) -> f64 {
        if let Some(resize) = &self.resize_animation {
            if let Some(anim) = &resize.expanded_progress {
                return anim.clamped_value().clamp(0., 1.);
            }
        }

        if self.sizing_mode.is_normal() {
            0.
        } else {
            1.
        }
    }

    /// Returns `None` if the border is hidden and `Some(width)` if it should be shown.
    pub fn effective_border_width(&self) -> Option<f64> {
        if !self.sizing_mode.is_normal() {
            return None;
        }

        if self.border.is_off() {
            return None;
        }

        Some(self.border.width())
    }

    fn visual_border_width(&self) -> Option<f64> {
        if self.border.is_off() {
            return None;
        }

        let expanded_progress = self.expanded_progress();

        // Only hide the border when fully expanded to avoid jarring border appearance.
        if expanded_progress == 1. {
            return None;
        }

        // FIXME: would be cool to, like, gradually resize the border from full width to 0 during
        // fullscreening, but the rest of the code isn't quite ready for that yet. It needs to
        // handle things like computing intermediate tile size when an animated resize starts during
        // an animated unfullscreen resize.
        Some(self.border.width())
    }

    /// Returns the location of the window's visual geometry within this Tile.
    pub fn window_loc(&self) -> Point<f64, Logical> {
        let mut loc = Point::from((0., 0.));

        let window_size = self.animated_window_size();
        let target_size = self.animated_tile_size();

        // Center the window within its tile.
        //
        // - Without borders, the sizes match, so this difference is zero.
        // - Borders always match from all sides, so this difference is pre-rounded to physical.
        // - In fullscreen, if the window is smaller than the tile, then it gets centered, otherwise
        //   the tile size matches the window.
        // - During animations, the window remains centered within the tile; this is important for
        //   the to/from fullscreen animation.
        loc.x += (target_size.w - window_size.w) / 2.;
        // Porcelain: the window sits below its title bar.
        let title_bar = self.title_bar_height().unwrap_or(0.);
        loc.y += title_bar + (target_size.h - title_bar - window_size.h) / 2.;

        // Round to physical pixels.
        loc = loc
            .to_physical_precise_round(self.scale)
            .to_logical(self.scale);

        loc
    }

    pub fn tile_size(&self) -> Size<f64, Logical> {
        let mut size = self.window_size();

        if self.sizing_mode.is_fullscreen() {
            // Normally we'd just return the fullscreen size here, but this makes things a bit
            // nicer if a fullscreen window is bigger than the fullscreen size for some reason.
            size.w = f64::max(size.w, self.view_size.w);
            size.h = f64::max(size.h, self.view_size.h);
            return size;
        }

        if let Some(width) = self.effective_border_width() {
            size.w += width * 2.;
            size.h += width * 2.;
        }

        // Porcelain: the title bar is part of the tile.
        size.h += self.title_bar_height().unwrap_or(0.);

        size
    }

    pub fn tile_expected_or_current_size(&self) -> Size<f64, Logical> {
        let mut size = self.window_expected_or_current_size();

        if self.sizing_mode.is_fullscreen() {
            // Normally we'd just return the fullscreen size here, but this makes things a bit
            // nicer if a fullscreen window is bigger than the fullscreen size for some reason.
            size.w = f64::max(size.w, self.view_size.w);
            size.h = f64::max(size.h, self.view_size.h);
            return size;
        }

        if let Some(width) = self.effective_border_width() {
            size.w += width * 2.;
            size.h += width * 2.;
        }

        // Porcelain: the title bar is part of the tile.
        size.h += self.title_bar_height().unwrap_or(0.);

        size
    }

    pub fn window_size(&self) -> Size<f64, Logical> {
        let mut size = self.window.size().to_f64();
        size = size
            .to_physical_precise_round(self.scale)
            .to_logical(self.scale);
        size
    }

    pub fn window_expected_or_current_size(&self) -> Size<f64, Logical> {
        let size = self.window.expected_size();
        let mut size = size.unwrap_or_else(|| self.window.size()).to_f64();
        size = size
            .to_physical_precise_round(self.scale)
            .to_logical(self.scale);
        size
    }

    pub fn animated_window_size(&self) -> Size<f64, Logical> {
        let mut size = self.window_size();

        if let Some(resize) = &self.resize_animation {
            let val = resize.anim.value();
            let size_from = resize.size_from.to_f64();

            size.w = f64::max(1., size_from.w + (size.w - size_from.w) * val);
            size.h = f64::max(1., size_from.h + (size.h - size_from.h) * val);
            size = size
                .to_physical_precise_round(self.scale)
                .to_logical(self.scale);
        }

        size
    }

    pub fn animated_tile_size(&self) -> Size<f64, Logical> {
        let mut size = self.tile_size();

        if let Some(resize) = &self.resize_animation {
            let val = resize.anim.value();
            let size_from = resize.tile_size_from.to_f64();

            size.w = f64::max(1., size_from.w + (size.w - size_from.w) * val);
            size.h = f64::max(1., size_from.h + (size.h - size_from.h) * val);
            size = size
                .to_physical_precise_round(self.scale)
                .to_logical(self.scale);
        }

        size
    }

    pub fn buf_loc(&self) -> Point<f64, Logical> {
        let mut loc = Point::from((0., 0.));
        loc += self.window_loc();
        loc += self.window.buf_loc().to_f64();
        loc
    }

    /// Returns a partially-filled [`WindowLayout`].
    ///
    /// Only the sizing properties that a [`Tile`] can fill are filled.
    pub fn ipc_layout_template(&self) -> WindowLayout {
        WindowLayout {
            pos_in_scrolling_layout: None,
            tile_size: self.tile_size().into(),
            window_size: self.window().size().into(),
            tile_pos_in_workspace_view: None,
            window_offset_in_tile: self.window_loc().into(),
        }
    }

    fn is_in_input_region(&self, mut point: Point<f64, Logical>) -> bool {
        point -= self.window_loc().to_f64();
        self.window.is_in_input_region(point)
    }

    fn is_in_activation_region(&self, point: Point<f64, Logical>) -> bool {
        let activation_region = Rectangle::from_size(self.tile_size());
        activation_region.contains(point)
    }

    pub fn hit(&self, point: Point<f64, Logical>) -> Option<HitType> {
        let offset = self.bob_offset();
        let point = point - offset;

        if self.is_in_input_region(point) {
            let win_pos = self.buf_loc() + offset;
            Some(HitType::Input { win_pos })
        } else if self.is_in_activation_region(point) {
            Some(HitType::Activate {
                is_tab_indicator: false,
            })
        } else {
            None
        }
    }

    pub fn request_tile_size(
        &mut self,
        mut size: Size<f64, Logical>,
        animate: bool,
        transaction: Option<Transaction>,
    ) {
        // Can't go through effective_border_width() because we might be fullscreen.
        if !self.border.is_off() {
            let width = self.border.width();
            size.w = f64::max(1., size.w - width * 2.);
            size.h = f64::max(1., size.h - width * 2.);
        }

        // Porcelain: leave room for the title bar.
        if let Some(height) = self.title_bar_height_nonfullscreen() {
            size.h = f64::max(1., size.h - height);
        }

        // The size request has to be i32 unfortunately, due to Wayland. We floor here instead of
        // round to avoid situations where proportionally-sized columns don't fit on the screen
        // exactly.
        self.window.request_size(
            size.to_i32_floor(),
            SizingMode::Normal,
            animate,
            transaction,
        );
    }

    pub fn tile_width_for_window_width(&self, size: f64) -> f64 {
        if self.border.is_off() {
            size
        } else {
            size + self.border.width() * 2.
        }
    }

    pub fn tile_height_for_window_height(&self, size: f64) -> f64 {
        // Porcelain: the title bar adds to the tile height.
        let size = size + self.title_bar_height_nonfullscreen().unwrap_or(0.);
        if self.border.is_off() {
            size
        } else {
            size + self.border.width() * 2.
        }
    }

    pub fn window_width_for_tile_width(&self, size: f64) -> f64 {
        if self.border.is_off() {
            size
        } else {
            size - self.border.width() * 2.
        }
    }

    pub fn window_height_for_tile_height(&self, size: f64) -> f64 {
        // Porcelain: the title bar takes part of the tile height.
        let size = size - self.title_bar_height_nonfullscreen().unwrap_or(0.);
        if self.border.is_off() {
            size
        } else {
            size - self.border.width() * 2.
        }
    }

    pub fn request_maximized(
        &mut self,
        mut size: Size<f64, Logical>,
        animate: bool,
        transaction: Option<Transaction>,
    ) {
        // Porcelain: maximized windows keep their title bar.
        if let Some(height) = self.title_bar_height_nonfullscreen() {
            size.h = f64::max(1., size.h - height);
        }

        self.window.request_size(
            size.to_i32_round(),
            SizingMode::Maximized,
            animate,
            transaction,
        );
    }

    pub fn request_fullscreen(&mut self, animate: bool, transaction: Option<Transaction>) {
        self.window.request_size(
            self.view_size.to_i32_round(),
            SizingMode::Fullscreen,
            animate,
            transaction,
        );
    }

    pub fn min_size_nonfullscreen(&self) -> Size<f64, Logical> {
        let mut size = self.window.min_size().to_f64();

        // Can't go through effective_border_width() because we might be fullscreen.
        if !self.border.is_off() {
            let width = self.border.width();

            size.w = f64::max(1., size.w);
            size.h = f64::max(1., size.h);

            size.w += width * 2.;
            size.h += width * 2.;
        }

        // Porcelain: the title bar adds to the minimum height.
        if let Some(height) = self.title_bar_height_nonfullscreen() {
            size.h = f64::max(1., size.h) + height;
        }

        size
    }

    pub fn max_size_nonfullscreen(&self) -> Size<f64, Logical> {
        let mut size = self.window.max_size().to_f64();

        // Can't go through effective_border_width() because we might be fullscreen.
        if !self.border.is_off() {
            let width = self.border.width();

            if size.w > 0. {
                size.w += width * 2.;
            }
            if size.h > 0. {
                size.h += width * 2.;
            }
        }

        // Porcelain: the title bar adds to the maximum height.
        if let Some(height) = self.title_bar_height_nonfullscreen() {
            if size.h > 0. {
                size.h += height;
            }
        }

        size
    }

    /// Porcelain: height of the title bar if the window has one in its current sizing mode.
    ///
    /// Fullscreen windows have no title bar; maximized ones keep it.
    pub fn title_bar_height(&self) -> Option<f64> {
        if self.sizing_mode.is_fullscreen() {
            return None;
        }
        self.title_bar_height_nonfullscreen()
    }

    /// Porcelain: how much of the top of the floating tile must stay on screen, clear of the top
    /// bar and the dock, so it can be grabbed: its title bar, or as much for an app that draws its
    /// own. Zero keeps niri's own limits (`floating-by-default false`).
    pub fn floating_reach(&self) -> f64 {
        if !self.options.layout.floating_by_default {
            return 0.;
        }
        self.title_bar_height_nonfullscreen()
            .unwrap_or_else(|| round_logical_in_physical_max1(self.scale, title_bar::HEIGHT))
    }

    /// Porcelain: height of the title bar if the window has one outside fullscreen.
    fn title_bar_height_nonfullscreen(&self) -> Option<f64> {
        self.has_title_bar
            .then(|| round_logical_in_physical_max1(self.scale, title_bar::HEIGHT))
    }

    /// Porcelain: the window's own corner radius, with the top corners taken by the title bar.
    fn window_corner_radius(&self) -> CornerRadius {
        let radius = self.window.geometry_corner_radius();
        if self.title_bar_height().is_none() {
            return radius;
        }
        CornerRadius {
            top_left: 0.,
            top_right: 0.,
            ..radius
        }
    }

    /// Porcelain: which edges a point within the tile would resize, if it is on the invisible
    /// resize band around the window.
    ///
    /// Only windows with a compositor-drawn title bar get the band: apps that draw their own
    /// decorations have their own resize handles. Maximized and fullscreen windows have none.
    pub fn resize_band_edges(&self, point: Point<f64, Logical>) -> Option<ResizeEdge> {
        self.title_bar_height()?;
        if !self.sizing_mode.is_normal() {
            return None;
        }

        let point = point - self.bob_offset();
        let size = self.tile_size();
        resize_band_edges(size, point)
    }

    /// Porcelain: what a point within the tile hits on the title bar, if anything.
    pub fn title_bar_hit(&self, point: Point<f64, Logical>) -> Option<TitleBarHit> {
        let height = self.title_bar_height()?;
        let point = point - self.bob_offset();
        let window_loc = self.window_loc();
        let bar_loc = Point::from((window_loc.x, window_loc.y - height));
        title_bar::hit(
            self.animated_window_size().w,
            self.window.has_parent(),
            point - bar_loc,
        )
    }

    pub fn bob_offset(&self) -> Point<f64, Logical> {
        if self.window.rules().baba_is_float != Some(true) {
            return Point::from((0., 0.));
        }

        let y = baba_is_float_offset(self.clock.now(), self.view_size.h);
        let y = round_logical_in_physical(self.scale, y);
        Point::from((0., y))
    }

    fn render_inner<R: NiriRenderer>(
        &self,
        mut ctx: RenderCtx<R>,
        location: Point<f64, Logical>,
        mut xray_pos: XrayPos,
        focus_ring: bool,
        push: &mut dyn FnMut(TileRenderElement<R>),
    ) {
        let _span = tracy_client::span!("Tile::render_inner");

        let scale = Scale::from(self.scale);
        let fullscreen_progress = self.fullscreen_progress();
        let expanded_progress = self.expanded_progress();

        let win_alpha = if self.window.is_ignoring_opacity_window_rule() {
            1.
        } else {
            let alpha = self.window.rules().opacity.unwrap_or(1.).clamp(0., 1.);

            // Interpolate towards alpha = 1. at fullscreen.
            let p = fullscreen_progress as f32;
            alpha * (1. - p) + 1. * p
        };

        // This is here rather than in render_offset() because render_offset() is currently assumed
        // by the code to be temporary. So, for example, interactive move will try to "grab" the
        // tile at its current render offset and reset the render offset to zero by cancelling the
        // tile move animations. On the other hand, bob_offset() is not resettable, so adding it in
        // render_offset() would cause obvious animation glitches.
        //
        // This isn't to say that adding it here is perfect; indeed, it kind of breaks view_rect
        // passed to update_render_elements(). But, it works well enough for what it is.
        let bob_offset = self.bob_offset();
        let location = location + bob_offset;
        xray_pos = xray_pos.offset(bob_offset);
        let window_loc = self.window_loc();
        let window_size = self.window_size();
        let animated_window_size = self.animated_window_size();
        let window_render_loc = location + window_loc;
        let area = Rectangle::new(window_render_loc, animated_window_size);
        xray_pos = xray_pos.offset(window_loc);

        let rules = self.window.rules();

        // Clip to geometry including during the fullscreen animation to help with buggy clients
        // that submit a full-sized buffer before acking the fullscreen state (Firefox).
        let clip_to_geometry = fullscreen_progress < 1. && rules.clip_to_geometry == Some(true);
        // Porcelain: with a title bar, the window keeps only its bottom corners rounded.
        let radius = self
            .window_corner_radius()
            .scaled_by(1. - self.corner_progress() as f32);

        // Popups go on top, whether it's resize or not.
        self.window.render_popups(
            ctx.r(),
            window_render_loc,
            scale,
            win_alpha,
            xray_pos,
            &mut |elem| push(elem.into()),
        );

        // Porcelain: the shadow and the edge light.
        if self.options.layout.floating_by_default && fullscreen_progress == 0. {
            if let Some(elem) = self.window_frame.render(location) {
                push(elem.into());
            }
        }

        // If we're resizing, try to render a shader, or a fallback.
        let mut pushed_resize = false;
        if let Some(resize) = &self.resize_animation {
            if ResizeRenderElement::has_shader(ctx.renderer) {
                let mut ctx = ctx.as_gles();

                if let Some(texture_from) = resize.snapshot.texture(ctx.r(), scale) {
                    let mut window_elements = Vec::new();
                    self.window.render_normal(
                        ctx.r(),
                        Point::from((0., 0.)),
                        scale,
                        1.,
                        &mut |elem| window_elements.push(elem),
                    );

                    let current = resize
                        .offscreen
                        .render(ctx.renderer, scale, &window_elements)
                        .map_err(|err| warn!("error rendering window to texture: {err:?}"))
                        .ok();

                    // Clip blocked-out resizes unconditionally because they use solid color render
                    // elements.
                    let clip_to_geometry =
                        if ctx.target.should_block_out(resize.snapshot.block_out_from)
                            && ctx.target.should_block_out(rules.block_out_from)
                        {
                            true
                        } else {
                            clip_to_geometry
                        };

                    if let Some((elem_current, _sync_point, mut data)) = current {
                        let texture_current = elem_current.texture().clone();
                        // The offset and size are computed in physical pixels and converted to
                        // logical with the same `scale`, so converting them back with rounding
                        // inside the geometry() call gives us the same physical result back.
                        let texture_current_geo = elem_current.geometry(scale);

                        let elem = ResizeRenderElement::new(
                            area,
                            scale,
                            texture_from.clone(),
                            resize.snapshot.size,
                            (texture_current, texture_current_geo),
                            window_size,
                            resize.anim.value() as f32,
                            resize.anim.clamped_value().clamp(0., 1.) as f32,
                            radius,
                            clip_to_geometry,
                            win_alpha,
                        );

                        // We're drawing the resize shader, not the offscreen directly.
                        data.id = elem.id().clone();

                        // This is not a problem for split popups as the code will look for them by
                        // original id when it doesn't find them on the offscreen.
                        self.window.set_offscreen_data(Some(data));
                        push(elem.into());
                        pushed_resize = true;
                    }
                }
            }

            if !pushed_resize {
                let fallback_buffer = SolidColorBuffer::new(area.size, [1., 0., 0., 1.]);
                let elem = SolidColorRenderElement::from_buffer(
                    &fallback_buffer,
                    area.loc,
                    win_alpha,
                    Kind::Unspecified,
                );
                push(elem.into());
                pushed_resize = true;
            }
        }

        // If we're not resizing, render the window itself.
        let has_border_shader = BorderRenderElement::has_shader(ctx.renderer);
        if !pushed_resize {
            let geo = Rectangle::new(window_render_loc, window_size);
            let radius = radius.fit_to(window_size.w as f32, window_size.h as f32);

            let clip_shader = ClippedSurfaceRenderElement::shader(ctx.renderer).cloned();
            let clip = |elem| match elem {
                LayoutElementRenderElement::Wayland(elem) => {
                    // If we should clip to geometry, render a clipped window.
                    if clip_to_geometry {
                        if let Some(shader) = clip_shader.clone() {
                            if ClippedSurfaceRenderElement::will_clip(&elem, scale, geo, radius) {
                                return ClippedSurfaceRenderElement::new(
                                    elem,
                                    scale,
                                    geo,
                                    shader.clone(),
                                    radius,
                                )
                                .into();
                            }
                        }
                    }

                    // Otherwise, render it normally.
                    LayoutElementRenderElement::Wayland(elem).into()
                }
                LayoutElementRenderElement::SolidColor(elem) => {
                    // In this branch we're rendering a blocked-out window with a solid
                    // color. We need to render it with a rounded corner shader even if
                    // clip_to_geometry is false, because in this case we're assuming that
                    // the unclipped window CSD already has corners rounded to the
                    // user-provided radius, so our blocked-out rendering should match that
                    // radius.
                    if radius != CornerRadius::default() && has_border_shader {
                        return BorderRenderElement::new(
                            geo.size,
                            Rectangle::from_size(geo.size),
                            GradientInterpolation::default(),
                            Color::from_color32f(elem.color()),
                            Color::from_color32f(elem.color()),
                            0.,
                            Rectangle::from_size(geo.size),
                            0.,
                            radius,
                            scale.x as f32,
                            1.,
                        )
                        .with_location(geo.loc)
                        .into();
                    }

                    // Otherwise, render the solid color as is.
                    LayoutElementRenderElement::SolidColor(elem).into()
                }
                elem @ LayoutElementRenderElement::BackgroundEffect(_) => {
                    // This is only used on popups for now. If subsurface blur is implemented, this
                    // will need to be handled somehow.
                    error!("background effect clipping is unimplemented");
                    elem.into()
                }
            };

            if clip_to_geometry && clip_shader.is_some() {
                let damage = self.rounded_corner_damage.render(geo);
                push(damage.into());
            }

            self.window
                .render_normal(ctx.r(), window_render_loc, scale, win_alpha, &mut |elem| {
                    push(clip(elem))
                });
        }

        // Porcelain: the title bar above the window, for windows with server-side decorations.
        if let Some(height) = self.title_bar_height() {
            let bar_loc = Point::from((window_loc.x, window_loc.y - height));
            // Like MRU titles, hide the title of windows blocked out from this render target.
            let title = if ctx.target.should_block_out(rules.block_out_from) {
                None
            } else {
                self.window.title()
            };
            self.title_bar.render(
                ctx.r(),
                location + bar_loc,
                title.as_deref(),
                self.scale,
                &mut |elem| push(elem.into()),
            );
        }

        if fullscreen_progress > 0. {
            let alpha = fullscreen_progress as f32;

            // During the un/fullscreen animation, render a border element in order to use the
            // animated corner radius.
            if fullscreen_progress < 1. && has_border_shader {
                let border_width = self.visual_border_width().unwrap_or(0.);
                let radius = self
                    .window
                    .geometry_corner_radius()
                    .expanded_by(border_width as f32)
                    .scaled_by(1. - self.corner_progress() as f32);

                let size = self.fullscreen_backdrop.size();
                let color = self.fullscreen_backdrop.color();
                let elem = BorderRenderElement::new(
                    size,
                    Rectangle::from_size(size),
                    GradientInterpolation::default(),
                    Color::from_color32f(color),
                    Color::from_color32f(color),
                    0.,
                    Rectangle::from_size(size),
                    0.,
                    radius,
                    scale.x as f32,
                    alpha,
                )
                .with_location(location);
                push(elem.into());
            } else {
                let elem = SolidColorRenderElement::from_buffer(
                    &self.fullscreen_backdrop,
                    location,
                    alpha,
                    Kind::Unspecified,
                );
                push(elem.into());
            }
        }

        if let Some(width) = self.visual_border_width() {
            self.border.render(
                ctx.renderer,
                location + Point::from((width, width)),
                &mut |elem| push(elem.into()),
            );
        }

        // Hide the focus ring when maximized/fullscreened. It's not normally visible anyway due to
        // being outside the monitor or obscured by a solid colored bar, but it is visible under
        // semitransparent bars in maximized state (which is a bit weird) and in the overview (also
        // a bit weird).
        if focus_ring && expanded_progress < 1. {
            self.focus_ring
                .render(ctx.renderer, location, &mut |elem| push(elem.into()));
        }

        if expanded_progress < 1. {
            self.shadow
                .render(ctx.renderer, location, &mut |elem| push(elem.into()));
        }

        // Porcelain: a glass window is solid with Reduce transparency.
        if self.options.porcelain.reduce_transparency {
            if let Some(glass) = self.glass_area.filter(|glass| glass.with_window) {
                let location = location + glass.area.loc;
                push(self.solid_backing.clone().with_location(location).into());
            }
        }

        self.render_glass(
            ctx.as_gles(),
            location,
            1.,
            xray_pos.offset(window_loc.upscale(-1.)),
            &mut |elem| push(elem.into()),
        );
    }

    /// Porcelain: draws only what is blurred behind the tile, with the tile at `location`.
    fn render_glass(
        &self,
        mut ctx: RenderCtx<GlesRenderer>,
        location: Point<f64, Logical>,
        alpha: f32,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(BackgroundEffectElement),
    ) {
        if let Some(glass) = &self.glass_area {
            let mut geometry = glass.area;
            geometry.loc += location;
            let params = RenderParams {
                geometry,
                subregion: None,
                clip: Some((geometry, glass.radius)),
                scale: self.scale,
                alpha,
            };
            let xray_pos = xray_pos.offset(glass.area.loc);
            self.glass.render(ctx.r(), None, params, xray_pos, push);
            if glass.with_window {
                return;
            }
        }

        let fullscreen_progress = self.fullscreen_progress();
        let clip_to_geometry =
            fullscreen_progress < 1. && self.window.rules().clip_to_geometry == Some(true);
        let window_loc = self.window_loc();
        let animated_window_size = self.animated_window_size();
        self.window.render_background_effect(
            ctx,
            Rectangle::new(location + window_loc, animated_window_size),
            self.scale,
            clip_to_geometry,
            animated_window_size / self.window_size(),
            self.window_corner_radius()
                .scaled_by(1. - self.corner_progress() as f32),
            alpha,
            xray_pos.offset(window_loc),
            push,
        );
    }

    /// Porcelain: draws the glass behind a tile whose other parts were drawn offscreen, so that it
    /// blurs what is really behind it all through the animation.
    #[allow(clippy::too_many_arguments)]
    fn render_animated_glass(
        &self,
        ctx: RenderCtx<GlesRenderer>,
        location: Point<f64, Logical>,
        alpha: f32,
        origin: Point<f64, Logical>,
        zoom: f64,
        shift: Point<f64, Logical>,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(AnimatedGlass),
    ) {
        let scale = Scale::from(self.scale);
        let origin = origin.to_physical_precise_round(scale);
        let shift = shift.to_physical_precise_round(scale);
        let _pass = PassGuard::only_glass();
        self.render_glass(
            ctx,
            location + self.bob_offset(),
            alpha,
            xray_pos,
            &mut |elem| push(animate_glass(elem, origin, zoom, shift)),
        );
    }

    pub fn render<R: NiriRenderer>(
        &self,
        mut ctx: RenderCtx<R>,
        location: Point<f64, Logical>,
        xray_pos: XrayPos,
        focus_ring: bool,
        push: &mut dyn FnMut(TileRenderElement<R>),
    ) {
        let _span = tracy_client::span!("Tile::render");

        let scale = Scale::from(self.scale);

        let tile_alpha = self
            .alpha_animation
            .as_ref()
            .map_or(1., |alpha| alpha.anim.clamped_value()) as f32;

        let mut pushed = false;
        self.window().set_offscreen_data(None);

        // Porcelain: minimizing shrinks toward the dock and fades; restoring reverses it.
        if let Some(minimize) = &self.minimize_animation {
            let mut ctx = ctx.as_gles();
            let mut elements = Vec::new();
            let offscreen = PassGuard::offscreen();
            self.render_inner(
                ctx.r(),
                Point::new(0., 0.),
                xray_pos,
                focus_ring,
                &mut |elem| elements.push(elem),
            );
            drop(offscreen);
            match minimize.offscreen.render(ctx.renderer, scale, &elements) {
                Ok((elem, _sync, data)) => {
                    let progress = minimize.anim.value();
                    let clamped = minimize.anim.clamped_value().clamp(0., 1.);
                    let offset = elem.offset();
                    let elem = elem
                        .with_alpha(tile_alpha * (1. - clamped as f32))
                        .with_offset(location + offset);
                    let reduce = self.options.porcelain.reduce_motion;
                    let (zoom, shift) = if reduce {
                        (1., Point::new(0., 0.))
                    } else {
                        let size = self.animated_tile_size();
                        let center = location + size.to_point().downscale(2.);
                        let zoom = 1. - (1. - MINIMIZE_TO_SCALE) * progress;
                        let shift = (location + minimize.target - center).upscale(progress);
                        (zoom, shift)
                    };
                    let center = location + self.animated_tile_size().to_point().downscale(2.);
                    let elem = RescaleRenderElement::from_element(
                        elem,
                        center.to_physical_precise_round(scale),
                        zoom.max(0.),
                    );
                    let elem = RelocateRenderElement::from_element(
                        elem,
                        shift.to_physical_precise_round(scale),
                        Relocate::Relative,
                    );
                    self.window().set_offscreen_data(Some(data));
                    push(OpeningWindowRenderElement::Offscreen(elem).into());
                    self.render_animated_glass(
                        ctx.r(),
                        location,
                        tile_alpha * (1. - clamped as f32),
                        center,
                        zoom.max(0.),
                        shift,
                        xray_pos,
                        &mut |elem| push(elem.into()),
                    );
                    pushed = true;
                }
                Err(err) => {
                    warn!("error rendering a minimizing window: {err:?}");
                }
            }
        } else if let Some(open) = &self.open_animation {
            let mut ctx = ctx.as_gles();
            let mut elements = Vec::new();
            let offscreen = PassGuard::offscreen();
            self.render_inner(
                ctx.r(),
                Point::new(0., 0.),
                xray_pos,
                focus_ring,
                &mut |elem| elements.push(elem),
            );
            drop(offscreen);
            match open.render(
                ctx.renderer,
                &elements,
                self.animated_tile_size(),
                location,
                scale,
                tile_alpha,
            ) {
                Ok((elem, data)) => {
                    self.window().set_offscreen_data(Some(data));
                    push(elem.into());
                    let (zoom, alpha) = open.zoom_and_alpha();
                    self.render_animated_glass(
                        ctx.r(),
                        Point::new(0., 0.),
                        alpha * tile_alpha,
                        self.animated_tile_size().to_point().downscale(2.),
                        zoom,
                        location,
                        xray_pos,
                        &mut |elem| push(elem.into()),
                    );
                    pushed = true;
                }
                Err(err) => {
                    warn!("error rendering window opening animation: {err:?}");
                }
            }
        } else if let Some(alpha) = &self.alpha_animation {
            let mut ctx = ctx.as_gles();
            let mut elements = Vec::new();
            let offscreen = PassGuard::offscreen();
            self.render_inner(
                ctx.r(),
                Point::new(0., 0.),
                xray_pos,
                focus_ring,
                &mut |elem| elements.push(elem),
            );
            drop(offscreen);
            match alpha.offscreen.render(ctx.renderer, scale, &elements) {
                Ok((elem, _sync, data)) => {
                    let offset = elem.offset();
                    let elem = elem.with_alpha(tile_alpha).with_offset(location + offset);

                    self.window().set_offscreen_data(Some(data));
                    push(elem.into());
                    self.render_animated_glass(
                        ctx.r(),
                        location,
                        tile_alpha,
                        location,
                        1.,
                        Point::new(0., 0.),
                        xray_pos,
                        &mut |elem| push(elem.into()),
                    );
                    pushed = true;
                }
                Err(err) => {
                    warn!("error rendering tile to offscreen for alpha animation: {err:?}");
                }
            }
        }

        if !pushed {
            self.render_inner(ctx, location, xray_pos, focus_ring, &mut |elem| push(elem));
        }
    }

    pub fn store_unmap_snapshot_if_empty(
        &mut self,
        renderer: &mut GlesRenderer,
        xray: Option<&mut Xray>,
        xray_has_blocked_out_layers: bool,
        xray_pos: XrayPos,
    ) {
        if self.unmap_snapshot.is_some() {
            return;
        }

        self.unmap_snapshot =
            Some(self.render_snapshot(renderer, xray, xray_has_blocked_out_layers, xray_pos));
    }

    fn render_snapshot(
        &self,
        renderer: &mut GlesRenderer,
        mut xray: Option<&mut Xray>,
        xray_has_blocked_out_layers: bool,
        xray_pos: XrayPos,
    ) -> TileRenderSnapshot {
        let _span = tracy_client::span!("Tile::render_snapshot");

        // Porcelain: the snapshot is drawn from a texture (closing animation). Its glass isn't part
        // of it, but fades out with it.
        let _offscreen = PassGuard::offscreen();

        let mut contents = Vec::new();
        self.render(
            RenderCtx {
                target: RenderTarget::Output,
                renderer,
                xray: xray.as_deref(),
            },
            Point::from((0., 0.)),
            xray_pos,
            false,
            &mut |elem| contents.push(elem),
        );

        let mut contents_with_blocked_out_bg = None;

        // Do a bit of pointer surgery on Xray.
        //
        // The idea is to avoid the combinatorial combination of rendering snapshots for target
        // (Output, Screencast) × Xray target (Output, Screencast, ScreenCapture).
        //
        // Our main goals:
        // - Everything must look unblocked for RenderTarget::Output.
        // - If anything is potentially blocked-out, it must not show up on any screen capture.
        //
        // Right above we rendered a fully-unblocked snapshot for the Output, so that's covered.
        //
        // Next, *only if Xray has any blocked-out surfaces* (which is a rare case), we will render
        // a snapshot where the window itself is unblocked, but the Xray background is blocked. To
        // do this, we swap the Output target buffers in Xray with the Screencast target buffers
        // (which were prepared for us higher up the stack).
        //
        // Finally, we render a fully blocked-out snapshot. If Xray has blocked-out surfaces, then
        // Xray's Screencast buffers are already filled-in, but if not, then we swap in the Output
        // buffers, to avoid an extra render. This is safe since we know there are no blocked
        // surfaces there.
        let output_idx = RenderTarget::Output as usize;
        let screencast_idx = RenderTarget::Screencast as usize;
        let mut screencast_background = None;
        let mut screencast_backdrop = None;
        let mut output_background = None;
        let mut output_backdrop = None;
        if let Some(xray) = &mut xray {
            screencast_background = Some(Rc::clone(&xray.background[screencast_idx]));
            screencast_backdrop = Some(Rc::clone(&xray.backdrop[screencast_idx]));
            output_background = Some(Rc::clone(&xray.background[output_idx]));
            output_backdrop = Some(Rc::clone(&xray.backdrop[output_idx]));

            if xray_has_blocked_out_layers {
                xray.background[output_idx] = screencast_background.clone().unwrap();
                xray.backdrop[output_idx] = screencast_backdrop.clone().unwrap();

                let mut contents = Vec::new();
                self.render(
                    RenderCtx {
                        target: RenderTarget::Output,
                        renderer,
                        xray: Some(xray),
                    },
                    Point::from((0., 0.)),
                    xray_pos,
                    false,
                    &mut |elem| contents.push(elem),
                );
                contents_with_blocked_out_bg = Some(contents);
            } else {
                xray.background[screencast_idx] = output_background.clone().unwrap();
                xray.backdrop[screencast_idx] = output_backdrop.clone().unwrap();
            }
        }

        // A bit of a hack to render blocked out as for screencast, but I think it's fine here.
        let mut blocked_out_contents = Vec::new();
        self.render(
            RenderCtx {
                target: RenderTarget::Screencast,
                renderer,
                xray: xray.as_deref(),
            },
            Point::from((0., 0.)),
            xray_pos,
            false,
            &mut |elem| blocked_out_contents.push(elem),
        );

        // Put everything back to normal.
        if let Some(xray) = &mut xray {
            if xray_has_blocked_out_layers {
                xray.background[output_idx] = output_background.take().unwrap();
                xray.backdrop[output_idx] = output_backdrop.take().unwrap();
            } else {
                xray.background[screencast_idx] = screencast_background.take().unwrap();
                xray.backdrop[screencast_idx] = screencast_backdrop.take().unwrap();
            }
        }

        RenderSnapshot {
            contents,
            contents_with_blocked_out_bg,
            blocked_out_contents,
            block_out_from: self.window.rules().block_out_from,
            glass: self.last_glass(),
            size: self.animated_tile_size(),
            texture: Default::default(),
            texture_with_blocked_out_bg: Default::default(),
            blocked_out_texture: Default::default(),
        }
    }

    /// Porcelain: the glass to fade out once the window is gone.
    fn last_glass(&self) -> Option<LastGlass> {
        let glass = self.glass_area?;
        let xray = glass.effect.xray != Some(false);
        (!xray && !self.options.porcelain.reduce_transparency).then(|| {
            LastGlass::new(
                self.options.blur.window(),
                glass.effect,
                glass.area,
                glass.radius,
                self.scale,
            )
        })
    }

    pub fn take_unmap_snapshot(&mut self) -> Option<TileRenderSnapshot> {
        self.unmap_snapshot.take()
    }

    pub fn border(&self) -> &FocusRing {
        &self.border
    }

    pub fn focus_ring(&self) -> &FocusRing {
        &self.focus_ring
    }

    pub fn options(&self) -> &Rc<Options> {
        &self.options
    }

    #[cfg(test)]
    pub fn view_size(&self) -> Size<f64, Logical> {
        self.view_size
    }

    #[cfg(test)]
    pub fn verify_invariants(&self) {
        use approx::assert_abs_diff_eq;

        assert_eq!(self.sizing_mode, self.window.sizing_mode());

        let scale = self.scale;
        let size = self.tile_size();
        let rounded = size.to_physical_precise_round(scale).to_logical(scale);
        assert_abs_diff_eq!(size.w, rounded.w, epsilon = 1e-5);
        assert_abs_diff_eq!(size.h, rounded.h, epsilon = 1e-5);
    }
}

/// Porcelain: how far the invisible resize band reaches outside a window's edges.
pub const RESIZE_BAND_OUTSIDE: f64 = theme::window::RESIZE_BAND_OUTSIDE;
/// Porcelain: how far the resize band reaches inside a window's edges.
pub const RESIZE_BAND_INSIDE: f64 = theme::window::RESIZE_BAND_INSIDE;
/// Porcelain: how far from a corner, along an edge, the band resizes both edges (the windows'
/// corner radius).
pub const RESIZE_BAND_CORNER: f64 = theme::window::RESIZE_BAND_CORNER;

/// Porcelain: which edges a point resizes on the band around a rectangle of `size` at (0, 0).
fn resize_band_edges(size: Size<f64, Logical>, point: Point<f64, Logical>) -> Option<ResizeEdge> {
    let (x, y) = (point.x, point.y);
    let outside = RESIZE_BAND_OUTSIDE;
    if x < -outside || y < -outside || size.w + outside < x || size.h + outside < y {
        return None;
    }

    let inside = RESIZE_BAND_INSIDE;
    let near_left = x < inside;
    let near_right = size.w - inside < x;
    let near_top = y < inside;
    let near_bottom = size.h - inside < y;
    let near_x = near_left || near_right;
    let near_y = near_top || near_bottom;
    if !near_x && !near_y {
        return None;
    }

    let corner = RESIZE_BAND_CORNER;
    let mut edges = ResizeEdge::empty();
    if near_left || (near_y && x < corner) {
        edges |= ResizeEdge::LEFT;
    }
    if near_right || (near_y && size.w - corner < x) {
        edges |= ResizeEdge::RIGHT;
    }
    if near_top || (near_x && y < corner) {
        edges |= ResizeEdge::TOP;
    }
    if near_bottom || (near_x && size.h - corner < y) {
        edges |= ResizeEdge::BOTTOM;
    }
    Some(edges)
}

#[cfg(test)]
mod porcelain_resize_band_tests {
    use super::*;

    fn at(x: f64, y: f64) -> Option<ResizeEdge> {
        resize_band_edges(Size::from((800., 636.)), Point::from((x, y)))
    }

    #[test]
    fn edges_resize_from_just_outside_and_just_inside() {
        assert_eq!(at(-5., 300.), Some(ResizeEdge::LEFT));
        assert_eq!(at(1., 300.), Some(ResizeEdge::LEFT));
        assert_eq!(at(804., 300.), Some(ResizeEdge::RIGHT));
        assert_eq!(at(400., -3.), Some(ResizeEdge::TOP));
        assert_eq!(at(400., 640.), Some(ResizeEdge::BOTTOM));
    }

    #[test]
    fn corners_resize_both_edges() {
        assert_eq!(at(-3., -3.), Some(ResizeEdge::TOP_LEFT));
        assert_eq!(at(10., -3.), Some(ResizeEdge::TOP_LEFT));
        assert_eq!(at(803., 630.), Some(ResizeEdge::BOTTOM_RIGHT));
        assert_eq!(at(790., 640.), Some(ResizeEdge::BOTTOM_RIGHT));
    }

    #[test]
    fn inside_and_far_outside_resize_nothing() {
        assert_eq!(at(400., 300.), None);
        assert_eq!(at(5., 300.), None);
        assert_eq!(at(-7., 300.), None);
        assert_eq!(at(400., 643.), None);
    }
}
