use std::sync::{Arc, Mutex};

use niri_config::porcelain::theme::glass;
use niri_config::CornerRadius;
use smithay::backend::renderer::element::utils::{
    Relocate, RelocateRenderElement, RescaleRenderElement,
};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::utils::{Logical, Physical, Point, Rectangle, Scale};
use smithay::wayland::compositor::{with_states, SurfaceData};
use wayland_server::protocol::wl_surface::WlSurface;

use crate::handlers::background_effect::{get_cached_blur_region, get_cached_blur_shapes};
use crate::niri_render_elements;
use crate::render_helpers::blur::BlurOptions;
use crate::render_helpers::damage::ExtraDamage;
use crate::render_helpers::framebuffer_effect::{FramebufferEffect, FramebufferEffectElement};
use crate::render_helpers::xray::{XrayElement, XrayPos};
use crate::render_helpers::RenderCtx;
use crate::utils::region::{RoundedRect, TransformedRegion};
use crate::utils::surface_geo;

#[derive(Debug)]
pub struct BackgroundEffect {
    nonxray: FramebufferEffect,
    /// Damage when options change.
    damage: ExtraDamage,
    /// Corner radius for clipping.
    ///
    /// Stored here in addition to `RenderParams` to damage when it changes.
    // FIXME: would be good to remove this duplication of radius.
    corner_radius: CornerRadius,
    blur_config: niri_config::Blur,
    options: Options,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Options {
    pub blur: bool,
    pub xray: bool,
    pub noise: Option<f64>,
    pub saturation: Option<f64>,
}

impl Options {
    fn is_visible(&self) -> bool {
        self.xray
            || self.blur
            || self.noise.is_some_and(|x| x > 0.)
            || self.saturation.is_some_and(|x| x != 1.)
    }
}

/// Render-time parameters.
#[derive(Debug, Clone)]
pub struct RenderParams {
    /// Geometry of the background effect.
    pub geometry: Rectangle<f64, Logical>,
    /// Effect subregion, will be clipped to `geometry`.
    ///
    /// `subregion.iter()` should return `geometry`-relative rectangles.
    pub subregion: Option<TransformedRegion>,
    /// Geometry and radius for clipping in the same coordinate space as `geometry`.
    pub clip: Option<(Rectangle<f64, Logical>, CornerRadius)>,
    /// Scale to use for rounding to physical pixels.
    pub scale: f64,
    /// Porcelain: how visible it is, for fades.
    pub alpha: f32,
}

impl RenderParams {
    fn fit_clip_radius(&mut self) {
        if let Some((geo, radius)) = &mut self.clip {
            // HACK: increase radius to avoid slight bleed on rounded corners.
            *radius = radius.expanded_by(1.);

            *radius = radius.fit_to(geo.size.w as f32, geo.size.h as f32);
        }
    }
}

niri_render_elements! {
    BackgroundEffectElement => {
        FramebufferEffect = FramebufferEffectElement,
        Xray = XrayElement,
        ExtraDamage = ExtraDamage,
    }
}

impl BackgroundEffect {
    pub fn new() -> Self {
        Self {
            nonxray: FramebufferEffect::new(),
            damage: ExtraDamage::new(),
            corner_radius: CornerRadius::default(),
            blur_config: niri_config::Blur::default(),
            options: Options::default(),
        }
    }

    /// Damage the background effect, for example when a blur subregion changes.
    pub fn damage(&mut self) {
        self.damage.damage_all();
        self.nonxray.damage();
    }

    pub fn update_config(&mut self, config: niri_config::Blur) {
        if self.blur_config == config {
            return;
        }

        self.blur_config = config;
        self.damage.damage_all();
        self.nonxray.damage();
    }

    pub fn update_render_elements(
        &mut self,
        corner_radius: CornerRadius,
        effect: niri_config::BackgroundEffect,
        has_blur_region: bool,
    ) {
        // If the surface explicitly requests a blur region, default blur to true.
        let blur = if has_blur_region {
            effect.blur != Some(false)
        } else {
            effect.blur == Some(true)
        };

        let mut options = Options {
            blur,
            xray: effect.xray == Some(true),
            noise: effect.noise,
            saturation: effect.saturation,
        };

        // If we have some background effect but xray wasn't explicitly set, default it to true
        // since it's cheaper.
        if options.is_visible() && effect.xray.is_none() {
            options.xray = true;
        }

        if self.options == options && self.corner_radius == corner_radius {
            return;
        }

        self.options = options;
        self.corner_radius = corner_radius;
        self.damage.damage_all();
        self.nonxray.damage();
    }

    pub fn is_visible(&self) -> bool {
        self.options.is_visible()
    }

    pub fn render(
        &self,
        ctx: RenderCtx<GlesRenderer>,
        ns: Option<usize>,
        mut params: RenderParams,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(BackgroundEffectElement),
    ) {
        if !self.is_visible() {
            return;
        }

        if let Some(clip) = &mut params.clip {
            clip.1 = self.corner_radius;
        }
        params.fit_clip_radius();

        let damage = self.damage.render(params.geometry);

        // Use noise/saturation from options, falling back to blur defaults if blurred, and
        // to no effect if not blurred.
        let blur = self.options.blur && !self.blur_config.off;
        let blur_options = blur.then_some(BlurOptions::from(self.blur_config));
        let noise = if blur { self.blur_config.noise } else { 0. };
        let noise = self.options.noise.unwrap_or(noise) as f32;
        let saturation = if blur {
            self.blur_config.saturation
        } else {
            1.
        };
        let saturation = self.options.saturation.unwrap_or(saturation) as f32;

        // Porcelain: with Reduce transparency nothing is blurred.
        if self.options.blur && !blur && noise == 0. && saturation == 1. {
            return;
        }

        if self.options.xray {
            if pass() == Pass::OnlyGlass {
                return;
            }
            let Some(xray) = ctx.xray else {
                return;
            };

            push(damage.into());
            xray.render(
                ctx,
                params,
                xray_pos,
                blur,
                noise,
                saturation,
                &mut |elem| push(elem.into()),
            );
        } else {
            // Porcelain: offscreen (a window opening or fading) there is nothing behind the window
            // to blur. The glass is drawn apart from the rest then, on the screen.
            if pass() == Pass::Offscreen {
                return;
            }

            // Render non-xray effect.
            let hold = if blur {
                hold(self.blur_config.hold, params.subregion.is_some())
            } else {
                [0.; 3]
            };
            let elem = self
                .nonxray
                .render(ns, params, blur_options, noise, saturation, hold);
            push(elem.into());
        }
    }
}

/// Porcelain: the `hold` uniform of postprocess.frag.
///
/// `clear` is for surfaces that say themselves which parts are glass, like the control center:
/// they may have less tint of their own.
fn hold(hold: niri_config::Hold, clear: bool) -> [f32; 3] {
    let hold = match hold {
        niri_config::Hold::Nothing => [0.; 3],
        niri_config::Hold::Bright => [1., glass::DARK_HOLD_FROM, glass::DARK_HOLD_MAX],
        niri_config::Hold::Dark if clear => [
            2.,
            glass::CLEAR_LIGHT_HOLD_FROM,
            glass::CLEAR_LIGHT_HOLD_MAX,
        ],
        niri_config::Hold::Dark => [2., glass::LIGHT_HOLD_FROM, glass::LIGHT_HOLD_MAX],
        niri_config::Hold::WindowDark => [
            2.,
            glass::WINDOW_LIGHT_HOLD_FROM,
            glass::WINDOW_LIGHT_HOLD_MAX,
        ],
    };
    hold.map(|x| x as f32)
}

#[allow(clippy::too_many_arguments)]
fn render_params_for_tile(
    geometry: Rectangle<f64, Logical>,
    scale: f64,
    clip_to_geometry: bool,
    block_out: bool,
    blur_region: Option<Arc<Vec<Rectangle<i32, Logical>>>>,
    blur_shapes: Option<Arc<Vec<RoundedRect>>>,
    surface_geo: Rectangle<f64, Logical>,
    surface_anim_scale: Scale<f64>,
) -> Option<RenderParams> {
    // Effects not requested by the surface itself are drawn to match the geometry.
    let mut clip = true;

    let mut effect_geometry = geometry;
    let mut subregion = None;
    if let Some(rects) = blur_region {
        if rects.is_empty() {
            // Surface has a set, but empty blur region.
            return None;
        } else {
            // If the surface itself requests the effects, apply different defaults.
            clip = clip_to_geometry;

            // Use geometry-shaped blur for blocked-out windows to avoid unintentionally
            // leaking any surface shapes. We render those windows as geometry-shaped solid
            // rectangles anyway.
            if block_out {
                clip = true;
            } else {
                let mut surface_geo = surface_geo.upscale(surface_anim_scale);
                surface_geo.loc += geometry.loc;

                subregion = Some(TransformedRegion {
                    rects,
                    scale: surface_anim_scale,
                    offset: surface_geo.loc,
                    // Clipped to the window, its corners are what counts.
                    shapes: blur_shapes.filter(|_| !clip),
                });

                surface_geo = surface_geo
                    .to_physical_precise_round(scale)
                    .to_logical(scale);
                effect_geometry = surface_geo;
            }
        }
    }

    // This corner radius is reset to self.corner_radius in render().
    let clip = clip.then_some((geometry, CornerRadius::default()));

    Some(RenderParams {
        geometry: effect_geometry,
        subregion,
        clip,
        scale,
        alpha: 1.,
    })
}

/// Per-surface background effect stored in its data map.
struct SurfaceBackgroundEffect(Mutex<BackgroundEffect>);

impl SurfaceBackgroundEffect {
    fn get(states: &SurfaceData) -> &Self {
        states
            .data_map
            .get_or_insert(|| SurfaceBackgroundEffect(Mutex::new(BackgroundEffect::new())))
    }
}

pub fn damage_surface(states: &SurfaceData) {
    if let Some(effect) = states.data_map.get::<SurfaceBackgroundEffect>() {
        effect.0.lock().unwrap().damage();
    }
}

// Silence, Clippy
// A Smithay user is talking
#[allow(clippy::too_many_arguments)]
pub fn render_for_tile(
    ctx: RenderCtx<GlesRenderer>,
    ns: Option<usize>,
    geometry: Rectangle<f64, Logical>,
    scale: f64,
    clip_to_geometry: bool,
    surface: &WlSurface,
    surface_off: Point<f64, Logical>,
    surface_anim_scale: Scale<f64>,
    blur_config: niri_config::Blur,
    radius: CornerRadius,
    effect: niri_config::BackgroundEffect,
    should_block_out: bool,
    alpha: f32,
    xray_pos: XrayPos,
    push: &mut dyn FnMut(BackgroundEffectElement),
) {
    with_states(surface, |states| {
        let background_effect = SurfaceBackgroundEffect::get(states);
        let mut background_effect = background_effect.0.lock().unwrap();

        let blur_region = get_cached_blur_region(states);
        let blur_shapes = get_cached_blur_shapes(states);
        let has_blur_region = blur_region.as_ref().is_some_and(|r| !r.is_empty());

        background_effect.update_config(blur_config);
        background_effect.update_render_elements(radius, effect, has_blur_region);

        if !background_effect.is_visible() {
            return;
        }

        let mut surface_geo = surface_geo(states).unwrap_or_default().to_f64();
        surface_geo.loc += surface_off;

        let Some(mut params) = render_params_for_tile(
            geometry,
            scale,
            clip_to_geometry,
            should_block_out,
            blur_region,
            blur_shapes,
            surface_geo,
            surface_anim_scale,
        ) else {
            return;
        };

        params.alpha = alpha;

        let xray_pos = xray_pos.offset(params.geometry.loc - geometry.loc);
        background_effect.render(ctx, ns, params, xray_pos, push);
    });
}

/// Porcelain: the glass of a window or menu that is gone, to fade it out.
#[derive(Debug)]
pub struct LastGlass {
    effect: BackgroundEffect,
    params: RenderParams,
}

impl LastGlass {
    /// Glass of this shape. `geometry` is relative to what it belongs to.
    pub fn new(
        blur_config: niri_config::Blur,
        effect: niri_config::BackgroundEffect,
        geometry: Rectangle<f64, Logical>,
        radius: CornerRadius,
        scale: f64,
    ) -> Self {
        let params = RenderParams {
            geometry,
            subregion: None,
            clip: Some((geometry, radius)),
            scale,
            alpha: 1.,
        };
        Self::with_params(blur_config, effect, radius, params)
    }

    fn with_params(
        blur_config: niri_config::Blur,
        effect: niri_config::BackgroundEffect,
        radius: CornerRadius,
        params: RenderParams,
    ) -> Self {
        let mut background = BackgroundEffect::new();
        background.update_config(blur_config);
        background.update_render_elements(radius, effect, params.subregion.is_some());
        Self {
            effect: background,
            params,
        }
    }

    /// The glass of a surface drawn with [`render_for_tile()`], if it has any.
    pub fn of_surface(
        geometry: Rectangle<f64, Logical>,
        scale: f64,
        surface: &WlSurface,
        surface_off: Point<f64, Logical>,
        blur_config: niri_config::Blur,
        radius: CornerRadius,
        effect: niri_config::BackgroundEffect,
    ) -> Option<Self> {
        let params = with_states(surface, |states| {
            let mut surface_geo = surface_geo(states).unwrap_or_default().to_f64();
            surface_geo.loc += surface_off;
            let region = get_cached_blur_region(states);
            let shapes = get_cached_blur_shapes(states);
            let anim_scale = Scale::from(1.);
            render_params_for_tile(
                geometry,
                scale,
                false,
                false,
                region,
                shapes,
                surface_geo,
                anim_scale,
            )
        })?;
        let glass = Self::with_params(blur_config, effect, radius, params);
        (glass.effect.is_visible() && !glass.effect.options.xray).then_some(glass)
    }

    /// Draws it with what it belongs to at `location`.
    pub fn render(
        &self,
        ctx: RenderCtx<GlesRenderer>,
        location: Point<f64, Logical>,
        alpha: f32,
        push: &mut dyn FnMut(BackgroundEffectElement),
    ) {
        let mut params = self.params.clone();
        params.alpha = alpha;
        params.geometry.loc += location;
        if let Some((clip, _)) = &mut params.clip {
            clip.loc += location;
        }
        if let Some(region) = &mut params.subregion {
            region.offset += location;
        }
        self.effect
            .render(ctx, None, params, XrayPos::default(), push);
    }
}

/// Porcelain: glass that moves, scales and fades along with an animated window or menu.
pub type AnimatedGlass = RelocateRenderElement<RescaleRenderElement<BackgroundEffectElement>>;

/// Scales `glass` by `zoom` around `origin`, then moves it by `shift`.
pub fn animate_glass(
    glass: BackgroundEffectElement,
    origin: Point<i32, Physical>,
    zoom: f64,
    shift: Point<i32, Physical>,
) -> AnimatedGlass {
    let glass = RescaleRenderElement::from_element(glass, origin, zoom);
    RelocateRenderElement::from_element(glass, shift, Relocate::Relative)
}

/// Porcelain: which part of a window is being drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// Everything, onto the screen.
    Normal,
    /// Everything but the glass, into an offscreen buffer.
    Offscreen,
    /// Only the glass, behind what was drawn offscreen.
    OnlyGlass,
}

thread_local! {
    static PASS: std::cell::Cell<Pass> = const { std::cell::Cell::new(Pass::Normal) };
}

fn pass() -> Pass {
    PASS.get()
}

/// Porcelain: marks a special way of drawing a window while it lives.
pub struct PassGuard {
    was: Pass,
}

impl PassGuard {
    /// Drawing into an offscreen buffer: there is nothing behind the glass there.
    pub fn offscreen() -> Self {
        Self {
            was: PASS.replace(Pass::Offscreen),
        }
    }

    /// Drawing the glass that was left out offscreen.
    pub fn only_glass() -> Self {
        Self {
            was: PASS.replace(Pass::OnlyGlass),
        }
    }
}

impl Drop for PassGuard {
    fn drop(&mut self) {
        PASS.set(self.was);
    }
}
