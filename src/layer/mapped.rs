use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use niri_config::animations::{Curve, EasingParams, Kind as AnimKind};
use niri_config::porcelain::theme;
use niri_config::utils::MergeWith as _;
use niri_config::{Config, LayerRule};
use smithay::backend::renderer::element::surface::WaylandSurfaceRenderElement;
use smithay::backend::renderer::element::utils::{
    Relocate, RelocateRenderElement, RescaleRenderElement,
};
use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::desktop::{LayerSurface, PopupKind, PopupManager};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_positioner::Gravity;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, Rectangle, Scale, Size};
use smithay::wayland::compositor::{remove_pre_commit_hook, HookId};
use smithay::wayland::shell::wlr_layer::{ExclusiveZone, KeyboardInteractivity, Layer};

use super::ResolvedLayerRules;
use crate::animation::{Animation, Clock};
use crate::layout::shadow::Shadow;
use crate::niri_render_elements;
use crate::porcelain_password::is_password_surface;
use crate::render_helpers::background_effect::{
    animate_glass, AnimatedGlass, BackgroundEffectElement, LastGlass, PassGuard,
};
use crate::render_helpers::offscreen::{OffscreenBuffer, OffscreenRenderElement};
use crate::render_helpers::renderer::NiriRenderer;
use crate::render_helpers::shadow::ShadowRenderElement;
use crate::render_helpers::solid_color::{SolidColorBuffer, SolidColorRenderElement};
use crate::render_helpers::surface::push_elements_from_surface_tree;
use crate::render_helpers::xray::XrayPos;
use crate::render_helpers::{background_effect, RenderCtx, RenderTarget};
use crate::utils::{
    baba_is_float_offset, get_monotonic_time, is_mapped, round_logical_in_physical,
};

#[derive(Debug)]
pub struct MappedLayer {
    /// The surface itself.
    surface: LayerSurface,

    /// Pre-commit hook that we have on all mapped layer surfaces.
    pre_commit_hook: HookId,

    /// Up-to-date rules.
    rules: ResolvedLayerRules,

    /// Whether to recompute layer rules on the next commit.
    ///
    /// Set in the pre-commit hook when the layer changes; consumed in the commit handler.
    recompute_rules_on_commit: bool,

    /// Buffer to draw instead of the surface when it should be blocked out.
    block_out_buffer: SolidColorBuffer,

    /// The shadow around the surface.
    shadow: Shadow,

    /// The blur config, passed for background effect rendering.
    blur_config: niri_config::Blur,

    /// The view size for the layer surface's output.
    view_size: Size<f64, Logical>,

    /// Scale of the output the layer surface is on (and rounds its sizes to).
    scale: f64,

    /// Clock for driving animations.
    clock: Clock,

    /// Porcelain: menus (popups) fading and growing in, and fading out after they close.
    popup_motion: RefCell<PopupMotion>,

    /// Porcelain: Reduce motion, from the `porcelain {}` settings.
    reduce_motion: bool,

    /// Whether animations are off.
    animations_off: bool,

    /// Porcelain: when it opened, if it's of the program that asks for the password.
    password_since: Option<Duration>,

    /// Porcelain: what the password window was doing at its last commit.
    password_stage: PasswordStage,
}

/// Porcelain: see [`MappedLayer::update_password_stage`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum PasswordStage {
    /// Below the overlay layer it's something else.
    Elsewhere,
    /// Before it asks for the keyboard the first time, it's about to.
    Opening,
    Asking,
    /// It has its answer and only fades out.
    Over,
}

/// Porcelain: how a popup comes and goes (the deck's Motion · Shell slide). It always fades.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PopupStyle {
    open_ms: u32,
    close_ms: u32,
    /// It grows from this size, out of the corner it hangs from.
    from_scale: f64,
    /// It slides in from this far to the right, in logical pixels.
    slide: f64,
}

const MENU_STYLE: PopupStyle = PopupStyle {
    open_ms: theme::motion::POPUP_OPEN_MS,
    close_ms: theme::motion::POPUP_CLOSE_MS,
    from_scale: theme::motion::POPUP_FROM_SCALE,
    slide: 0.,
};

const NOTICE_STYLE: PopupStyle = PopupStyle {
    open_ms: theme::notice::SLIDE_IN_MS,
    close_ms: theme::notice::FADE_OUT_MS,
    from_scale: 1.,
    slide: theme::notice::SLIDE,
};

/// The shell's notifications.
const NOTICE_NAMESPACE: &str = "porcelain-notice";

#[derive(Debug, Default)]
struct PopupMotion {
    /// Popups drawn so far, by surface.
    shown: HashMap<WlSurface, ShownPopup>,
    /// Snapshots of closed popups, fading out.
    closing: Vec<ClosingPopup>,
}

#[derive(Debug)]
struct ShownPopup {
    /// Fading and growing in; `None` once open.
    open: Option<Animation>,
    buffer: OffscreenBuffer,
    /// Where it was last drawn, relative to the layer surface, to snapshot it when it closes.
    offset: Point<i32, Logical>,
    xray_pos: XrayPos,
    /// When it had its first picture.
    since: Duration,
    /// When the first frame that shows it reached the screen.
    seen: Option<Duration>,
}

#[derive(Debug)]
struct ClosingPopup {
    anim: Animation,
    /// When the first frame that showed it reached the screen, if one did.
    seen: Option<Duration>,
    /// Keeps the snapshot's texture.
    _buffer: OffscreenBuffer,
    /// The snapshot, relative to the layer surface.
    elem: OffscreenRenderElement,
    /// The glass behind it.
    glass: Option<LastGlass>,
}

niri_render_elements! {
    LayerSurfaceRenderElement<R> => {
        Wayland = WaylandSurfaceRenderElement<R>,
        SolidColor = SolidColorRenderElement,
        Shadow = ShadowRenderElement,
        BackgroundEffect = BackgroundEffectElement,
        Animated = RelocateRenderElement<RescaleRenderElement<OffscreenRenderElement>>,
        AnimatedGlass = AnimatedGlass,
    }
}

impl MappedLayer {
    pub fn new(
        surface: LayerSurface,
        pre_commit_hook: HookId,
        rules: ResolvedLayerRules,
        view_size: Size<f64, Logical>,
        scale: f64,
        clock: Clock,
        config: &Config,
    ) -> Self {
        let mut shadow_config = config.layout.shadow;
        // Shadows for layer surfaces need to be explicitly enabled.
        shadow_config.on = false;
        shadow_config.merge_with(&rules.shadow);

        let password_since = is_password_surface(surface.wl_surface()).then(get_monotonic_time);

        let mut rv = Self {
            surface,
            pre_commit_hook,
            rules,
            recompute_rules_on_commit: false,
            block_out_buffer: SolidColorBuffer::new((0., 0.), [0., 0., 0., 1.]),
            view_size,
            scale,
            shadow: Shadow::new(shadow_config),
            blur_config: config.porcelain.blur(config.blur),
            clock,
            popup_motion: RefCell::new(PopupMotion::default()),
            reduce_motion: config.porcelain.reduce_motion,
            animations_off: config.animations.off,
            password_since,
            password_stage: PasswordStage::Elsewhere,
        };
        rv.update_password_stage();
        rv
    }

    /// Porcelain: call this after every commit.
    pub fn update_password_stage(&mut self) {
        let state = self.surface.cached_state();
        self.password_stage = if state.layer != Layer::Overlay {
            PasswordStage::Elsewhere
        } else if state.keyboard_interactivity != KeyboardInteractivity::None {
            PasswordStage::Asking
        } else {
            match self.password_stage {
                PasswordStage::Elsewhere | PasswordStage::Opening => PasswordStage::Opening,
                PasswordStage::Asking | PasswordStage::Over => PasswordStage::Over,
            }
        };
    }

    /// Porcelain: whether this password window has its answer and only fades out.
    pub fn is_password_over(&self) -> bool {
        self.password_stage == PasswordStage::Over
    }

    /// Porcelain: when this password window opened. `None` for every other surface.
    pub fn password_since(&self) -> Option<Duration> {
        self.password_since
            .filter(|_| self.password_stage != PasswordStage::Elsewhere)
    }

    /// Porcelain: whether to leave it out of a picture of the screen, whatever the rules say.
    fn is_password_in_picture(&self, target: RenderTarget) -> bool {
        self.password_since.is_some() && target != RenderTarget::Output
    }

    pub fn update_config(&mut self, config: &Config) {
        let mut shadow_config = config.layout.shadow;
        // Shadows for layer surfaces need to be explicitly enabled.
        shadow_config.on = false;
        shadow_config.merge_with(&self.rules.shadow);
        self.shadow.update_config(shadow_config);

        self.blur_config = config.porcelain.blur(config.blur);
        self.reduce_motion = config.porcelain.reduce_motion;
        self.animations_off = config.animations.off;
    }

    pub fn update_shaders(&mut self) {
        self.shadow.update_shaders();
    }

    pub fn update_sizes(&mut self, view_size: Size<f64, Logical>, scale: f64) {
        self.view_size = view_size;
        self.scale = scale;
    }

    pub fn update_render_elements(&mut self, size: Size<f64, Logical>) {
        self.update_popups();

        // Round to physical pixels.
        let size = size
            .to_physical_precise_round(self.scale)
            .to_logical(self.scale);

        self.block_out_buffer.resize(size);

        let radius = self.rules.geometry_corner_radius.unwrap_or_default();
        // FIXME: is_active based on keyboard focus?
        self.shadow
            .update_render_elements(size, true, radius, self.scale, 1.);
    }

    /// Porcelain: starts opening the popups that have their first picture, and forgets the ones
    /// that are gone.
    ///
    /// Before drawing, not while drawing them: niri asks first whether anything is animating. The
    /// frame that starts the animation is still see-through, so nothing would draw the next one,
    /// and on a still screen the popup would show only when it closes.
    fn update_popups(&mut self) {
        let mut motion = self.popup_motion.borrow_mut();
        let mut present = Vec::new();
        for (popup, offset) in PopupManager::popups_for_surface(self.surface.wl_surface()) {
            if !is_mapped(popup.wl_surface()) {
                continue;
            }
            present.push(popup.wl_surface().clone());
            let shown = motion
                .shown
                .entry(popup.wl_surface().clone())
                .or_insert_with(|| ShownPopup {
                    open: matches!(popup, PopupKind::Xdg(_))
                        .then(|| self.popup_animation(self.popup_style().open_ms)),
                    buffer: OffscreenBuffer::default(),
                    offset,
                    xray_pos: XrayPos::new(Point::default(), 1.),
                    since: get_monotonic_time(),
                    seen: None,
                });
            if shown.open.as_ref().is_some_and(|anim| anim.is_done()) {
                shown.open = None;
            }
        }
        motion.shown.retain(|key, _| present.contains(key));

        motion.closing.retain(|closing| {
            if closing.anim.is_done() {
                let name = self.surface.namespace();
                match closing.seen {
                    Some(seen) => {
                        let time = self.clock.now_unadjusted().saturating_sub(seen);
                        debug!("popup of {name} gone after {} ms", time.as_millis());
                    }
                    None => debug!("popup of {name} gone, only its closing was on screen"),
                }
            }
            !closing.anim.is_done()
        });
    }

    /// Porcelain: a frame reaches the screen at `time`: logs the popups that show for the first
    /// time.
    pub fn popups_presented(&self, time: Duration) {
        for shown in self.popup_motion.borrow_mut().shown.values_mut() {
            let visible = shown.open.as_ref().is_none_or(|anim| anim.value() > 0.);
            if visible && shown.seen.is_none() {
                shown.seen = Some(time);
                debug!(
                    "popup of {} on screen {} ms after its first picture",
                    self.surface.namespace(),
                    time.saturating_sub(shown.since).as_millis(),
                );
            }
        }
    }

    pub fn are_animations_ongoing(&self) -> bool {
        let motion = self.popup_motion.borrow();
        self.rules.baba_is_float
            || !motion.closing.is_empty()
            || motion.shown.values().any(|p| p.open.is_some())
    }

    /// Porcelain: how this layer surface's popups come and go.
    fn popup_style(&self) -> PopupStyle {
        let style = if self.surface.namespace() == NOTICE_NAMESPACE {
            NOTICE_STYLE
        } else {
            MENU_STYLE
        };
        if self.reduce_motion {
            PopupStyle {
                from_scale: 1.,
                slide: 0.,
                ..style
            }
        } else {
            style
        }
    }

    /// Porcelain: a popup animation: the deck's glide curve, or a plain fade with Reduce motion.
    fn popup_animation(&self, duration_ms: u32) -> Animation {
        let kind = if self.reduce_motion {
            AnimKind::Easing(EasingParams {
                duration_ms: niri_config::porcelain::REDUCED_MOTION_MS,
                curve: Curve::Linear,
            })
        } else {
            AnimKind::Easing(EasingParams {
                duration_ms,
                curve: niri_config::porcelain::GLIDE,
            })
        };
        let config = niri_config::Animation {
            off: self.animations_off,
            kind,
        };
        Animation::new(self.clock.clone(), 0., 1., 0., config)
    }

    /// Porcelain: whether this layer surface has drawn this popup.
    pub fn has_popup(&self, surface: &WlSurface) -> bool {
        self.popup_motion.borrow().shown.contains_key(surface)
    }

    /// Porcelain: a popup closed (its surface still holds its last frame). Snapshots it to fade
    /// out.
    pub fn popup_closed(&self, mut ctx: RenderCtx<GlesRenderer>, popup: &PopupKind) {
        let Some(shown) = self
            .popup_motion
            .borrow_mut()
            .shown
            .remove(popup.wl_surface())
        else {
            return;
        };
        let buffer = OffscreenBuffer::default();
        let mut elements = Vec::new();
        {
            let _offscreen = PassGuard::offscreen();
            self.push_popup(
                ctx.r(),
                None,
                popup,
                Point::default(),
                shown.offset,
                shown.xray_pos,
                &mut |elem| elements.push(elem),
            );
        }
        if elements.is_empty() {
            return;
        }
        match buffer.render(ctx.renderer, Scale::from(self.scale), &elements) {
            Ok((elem, _, _)) => self.popup_motion.borrow_mut().closing.push(ClosingPopup {
                anim: self.popup_animation(self.popup_style().close_ms),
                seen: shown.seen,
                _buffer: buffer,
                elem,
                glass: self.last_popup_glass(popup, shown.offset),
            }),
            Err(err) => warn!("error snapshotting a closing popup: {err:?}"),
        }
    }

    /// Pushes a popup's surfaces and background effect, with the layer surface at `location`
    /// and the popup's geometry at `offset` from it.
    #[allow(clippy::too_many_arguments)]
    fn push_popup<R: NiriRenderer>(
        &self,
        mut ctx: RenderCtx<R>,
        ns: Option<usize>,
        popup: &PopupKind,
        location: Point<f64, Logical>,
        offset: Point<i32, Logical>,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(LayerSurfaceRenderElement<R>),
    ) {
        let scale = Scale::from(self.scale);
        let alpha = self.rules.opacity.unwrap_or(1.).clamp(0., 1.);
        let popup_rules = match popup {
            PopupKind::Xdg(_) => self.rules.popups,
            // IME popups aren't affected by rules for regular popups.
            PopupKind::InputMethod(_) => niri_config::ResolvedPopupsRules::default(),
        };
        let alpha = alpha * popup_rules.opacity.unwrap_or(1.).clamp(0., 1.);

        let surface = popup.wl_surface();
        let popup_geo = popup.geometry();
        let surface_loc = location + (offset - popup_geo.loc).to_f64();

        push_elements_from_surface_tree(
            ctx.renderer,
            surface,
            surface_loc.to_physical_precise_round(scale),
            scale,
            alpha,
            Kind::ScanoutCandidate,
            &mut |elem| push(elem.into()),
        );

        self.push_popup_glass(
            ctx.as_gles(),
            ns,
            popup,
            location,
            offset,
            1.,
            xray_pos,
            &mut |elem| push(elem.into()),
        );
    }

    /// Porcelain: the glass behind a popup that closed, relative to the layer surface.
    fn last_popup_glass(
        &self,
        popup: &PopupKind,
        offset: Point<i32, Logical>,
    ) -> Option<LastGlass> {
        let PopupKind::Xdg(_) = popup else {
            return None;
        };
        let popup_rules = self.rules.popups;
        let popup_geo = popup.geometry();
        let mut effect = popup_rules.background_effect;
        if effect.xray.is_none() {
            effect.xray = Some(false);
        }
        LastGlass::of_surface(
            Rectangle::new(offset.to_f64(), popup_geo.size.to_f64()),
            self.scale,
            popup.wl_surface(),
            popup_geo.loc.upscale(-1).to_f64(),
            effect.glass_config(self.blur_config, |blur| blur),
            popup_rules.geometry_corner_radius.unwrap_or_default(),
            effect,
        )
    }

    /// Pushes only what is blurred behind a popup.
    #[allow(clippy::too_many_arguments)]
    fn push_popup_glass(
        &self,
        ctx: RenderCtx<GlesRenderer>,
        ns: Option<usize>,
        popup: &PopupKind,
        location: Point<f64, Logical>,
        offset: Point<i32, Logical>,
        alpha: f32,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(BackgroundEffectElement),
    ) {
        let popup_rules = match popup {
            PopupKind::Xdg(_) => self.rules.popups,
            PopupKind::InputMethod(_) => niri_config::ResolvedPopupsRules::default(),
        };
        let surface = popup.wl_surface();
        let popup_geo = popup.geometry();
        let geometry = Rectangle::new(location + offset.to_f64(), popup_geo.size.to_f64());
        let surface_off = popup_geo.loc.upscale(-1).to_f64();
        let surface_anim_scale = Scale::from(1.);
        let mut effect = popup_rules.background_effect;
        // Default xray to false for pop-ups since they're always on top of something.
        if effect.xray.is_none() {
            effect.xray = Some(false);
        }
        let xray_pos = xray_pos.offset(offset.to_f64());
        background_effect::render_for_tile(
            ctx,
            ns,
            geometry,
            self.scale,
            false,
            surface,
            surface_off,
            surface_anim_scale,
            effect.glass_config(self.blur_config, |blur| blur),
            popup_rules.geometry_corner_radius.unwrap_or_default(),
            effect,
            false,
            alpha,
            xray_pos,
            push,
        );
    }

    /// The point a popup grows from: the corner it hangs from (a menu under the bar's icon
    /// grows out of its top right corner), relative to the layer surface.
    fn popup_origin(popup: &PopupKind, offset: Point<i32, Logical>) -> Point<f64, Logical> {
        let size = popup.geometry().size.to_f64();
        let gravity = match popup {
            PopupKind::Xdg(popup) => popup.with_pending_state(|state| state.positioner.gravity),
            PopupKind::InputMethod(_) => Gravity::None,
        };
        let x = match gravity {
            Gravity::Left | Gravity::TopLeft | Gravity::BottomLeft => size.w,
            Gravity::Right | Gravity::TopRight | Gravity::BottomRight => 0.,
            _ => size.w / 2.,
        };
        let y = match gravity {
            Gravity::Bottom | Gravity::BottomLeft | Gravity::BottomRight => 0.,
            Gravity::Top | Gravity::TopLeft | Gravity::TopRight => size.h,
            _ => size.h / 2.,
        };
        offset.to_f64() + Point::from((x, y))
    }

    pub fn surface(&self) -> &LayerSurface {
        &self.surface
    }

    pub fn rules(&self) -> &ResolvedLayerRules {
        &self.rules
    }

    /// Recomputes the resolved layer rules and returns whether they changed.
    pub fn recompute_layer_rules(&mut self, rules: &[LayerRule], is_at_startup: bool) -> bool {
        let new_rules = ResolvedLayerRules::compute(rules, &self.surface, is_at_startup);
        if new_rules == self.rules {
            return false;
        }

        self.rules = new_rules;
        true
    }

    pub fn set_recompute_rules_on_commit(&mut self) {
        self.recompute_rules_on_commit = true;
    }

    pub fn take_recompute_rules_on_commit(&mut self) -> bool {
        std::mem::take(&mut self.recompute_rules_on_commit)
    }

    pub fn place_within_backdrop(&self) -> bool {
        if !self.rules.place_within_backdrop {
            return false;
        }

        if self.surface.layer() != Layer::Background {
            return false;
        }

        let state = self.surface.cached_state();
        if state.exclusive_zone != ExclusiveZone::DontCare {
            return false;
        }

        true
    }

    pub fn bob_offset(&self) -> Point<f64, Logical> {
        if !self.rules.baba_is_float {
            return Point::from((0., 0.));
        }

        let y = baba_is_float_offset(self.clock.now(), self.view_size.h);
        let y = round_logical_in_physical(self.scale, y);
        Point::from((0., y))
    }

    pub fn render_normal<R: NiriRenderer>(
        &self,
        mut ctx: RenderCtx<R>,
        ns: Option<usize>,
        location: Point<f64, Logical>,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(LayerSurfaceRenderElement<R>),
    ) {
        // Porcelain
        if self.is_password_in_picture(ctx.target) {
            return;
        }

        let scale = Scale::from(self.scale);
        let alpha = self.rules.opacity.unwrap_or(1.).clamp(0., 1.);

        let bob_offset = self.bob_offset();
        let location = location + bob_offset;
        let xray_pos = xray_pos.offset(bob_offset);

        let surface = self.surface.wl_surface();

        let should_block_out = ctx.target.should_block_out(self.rules.block_out_from);
        if should_block_out {
            // Round to physical pixels.
            let location = location.to_physical_precise_round(scale).to_logical(scale);

            // FIXME: take geometry-corner-radius into account.
            let elem = SolidColorRenderElement::from_buffer(
                &self.block_out_buffer,
                location,
                alpha,
                Kind::Unspecified,
            );
            push(elem.into());
        } else {
            // Layer surfaces don't have extra geometry like windows.
            let buf_pos = location;

            push_elements_from_surface_tree(
                ctx.renderer,
                surface,
                buf_pos.to_physical_precise_round(scale),
                scale,
                alpha,
                Kind::ScanoutCandidate,
                &mut |elem| push(elem.into()),
            );
        }

        let location = location.to_physical_precise_round(scale).to_logical(scale);
        self.shadow
            .render(ctx.renderer, location, &mut |elem| push(elem.into()));

        let geometry = Rectangle::new(location, self.block_out_buffer.size());
        let surface_off = Point::new(0., 0.); // No geometry on layer surfaces.
        let surface_anim_scale = Scale::from(1.);
        let radius = self.rules.geometry_corner_radius.unwrap_or_default();
        background_effect::render_for_tile(
            ctx.as_gles(),
            ns,
            geometry,
            self.scale,
            false,
            surface,
            surface_off,
            surface_anim_scale,
            self.rules
                .background_effect
                .glass_config(self.blur_config, niri_config::Blur::large),
            radius,
            self.rules.background_effect,
            should_block_out,
            1.,
            xray_pos,
            &mut |elem| push(elem.into()),
        );
    }

    pub fn render_popups<R: NiriRenderer>(
        &self,
        mut ctx: RenderCtx<R>,
        ns: Option<usize>,
        location: Point<f64, Logical>,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(LayerSurfaceRenderElement<R>),
    ) {
        if ctx.target.should_block_out(self.rules.block_out_from) {
            return;
        }
        // Porcelain
        if self.is_password_in_picture(ctx.target) {
            return;
        }

        let scale = Scale::from(self.scale);

        let bob_offset = self.bob_offset();
        let location = location + bob_offset;
        let xray_pos = xray_pos.offset(bob_offset);

        // Porcelain: popups fade and grow in, and fade out after they close.
        let mut motion = self.popup_motion.borrow_mut();
        let surface = self.surface.wl_surface();
        for (popup, offset) in PopupManager::popups_for_surface(surface) {
            // Without a picture yet, there's nothing to draw.
            let Some(shown) = motion.shown.get_mut(popup.wl_surface()) else {
                continue;
            };
            shown.offset = offset;
            shown.xray_pos = xray_pos;

            let Some(anim) = &shown.open else {
                self.push_popup(ctx.r(), ns, &popup, location, offset, xray_pos, push);
                continue;
            };

            // Drawn offscreen, then faded, and grown from the corner it hangs from or slid in.
            let mut gles = ctx.as_gles();
            let mut elements = Vec::new();
            {
                let _offscreen = PassGuard::offscreen();
                self.push_popup(
                    gles.r(),
                    ns,
                    &popup,
                    Point::default(),
                    offset,
                    xray_pos,
                    &mut |elem| elements.push(elem),
                );
            }
            match shown.buffer.render(gles.renderer, scale, &elements) {
                Ok((elem, _, _)) => {
                    let style = self.popup_style();
                    let from = style.from_scale;
                    let progress = anim.value();
                    let alpha = anim.clamped_value().clamp(0., 1.) as f32;
                    let origin = Self::popup_origin(&popup, offset);
                    let origin = origin.to_physical_precise_round(scale);
                    let zoom = (from + (1. - from) * progress).max(0.);
                    let slide = Point::from((style.slide * (1. - progress), 0.));
                    let shift = (location + slide).to_physical_precise_round(scale);
                    let elem =
                        RescaleRenderElement::from_element(elem.with_alpha(alpha), origin, zoom);
                    let elem = RelocateRenderElement::from_element(elem, shift, Relocate::Relative);
                    push(LayerSurfaceRenderElement::Animated(elem));

                    // The glass blurs what is really behind it all the way.
                    let _pass = PassGuard::only_glass();
                    self.push_popup_glass(
                        gles.r(),
                        ns,
                        &popup,
                        Point::default(),
                        offset,
                        alpha,
                        xray_pos,
                        &mut |elem| push(animate_glass(elem, origin, zoom, shift).into()),
                    );
                }
                Err(err) => {
                    warn!("error rendering an opening popup: {err:?}");
                    self.push_popup(ctx.r(), ns, &popup, location, offset, xray_pos, push);
                }
            }
        }

        // Closed popups fade out.
        for closing in &motion.closing {
            let alpha = 1. - closing.anim.clamped_value().clamp(0., 1.) as f32;
            let elem = RescaleRenderElement::from_element(
                closing.elem.clone().with_alpha(alpha),
                Point::default(),
                1.,
            );
            let elem = RelocateRenderElement::from_element(
                elem,
                location.to_physical_precise_round(scale),
                Relocate::Relative,
            );
            push(LayerSurfaceRenderElement::Animated(elem));
            if let Some(glass) = &closing.glass {
                glass.render(ctx.as_gles(), location, alpha, &mut |elem| {
                    push(elem.into())
                });
            }
        }
    }
}

impl Drop for MappedLayer {
    fn drop(&mut self) {
        remove_pre_commit_hook(self.surface.wl_surface(), &self.pre_commit_hook);
    }
}
