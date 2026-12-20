//! Porcelain: title bars drawn by the compositor.
//!
//! Only windows that use server-side decorations get one (Qt, Electron, Xwayland apps through
//! xwayland-satellite). Apps that draw their own title bar, like GTK and libadwaita apps, keep
//! theirs, so a window never shows two bars.
//!
//! Look, from the Porcelain design deck ("Window Style", "Glass Material", "Color Palette"):
//! glass background, centered title in Red Hat Display, Feather's minus, square and x icons with
//! a thin 1px stroke on the right, the window's corner radius on top, no shadow and no outline.
//!
//! Everything here is rendered once into textures and reused; a texture is redrawn only when
//! the title, scale, colors or available width change.

use std::cell::RefCell;
use std::cmp::min;

use anyhow::ensure;
use niri_config::{Color, CornerRadius, GradientInterpolation};
use pangocairo::cairo::{self, ImageSurface, LineCap, LineJoin};
use pangocairo::pango::{EllipsizeMode, FontDescription};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::utils::{Logical, Point, Rectangle, Size, Transform};

use crate::animation::{Animation, Clock};
use crate::niri_render_elements;
use crate::render_helpers::background_effect::{
    BackgroundEffect, BackgroundEffectElement, RenderParams,
};
use crate::render_helpers::border::BorderRenderElement;
use crate::render_helpers::primary_gpu_texture::PrimaryGpuTextureRenderElement;
use crate::render_helpers::renderer::NiriRenderer;
use crate::render_helpers::solid_color::{SolidColorBuffer, SolidColorRenderElement};
use crate::render_helpers::texture::{TextureBuffer, TextureRenderElement};
use crate::render_helpers::xray::XrayPos;
use crate::render_helpers::RenderCtx;
use crate::utils::{round_logical_in_physical, to_physical_precise_round};

/// Height of the title bar in logical pixels.
pub const HEIGHT: f64 = 36.;

/// Title font: Red Hat Display, the interface font from the deck.
///
/// Sizes and spacing below are measured from the deck's Prototype Desktop mockup, scaled so its
/// title bar is [`HEIGHT`] tall.
const FONT: &str = "Red Hat Display 15px";

/// Size of the texture each window control icon is drawn into, in logical pixels.
const ICON_SIZE: f64 = 28.;

/// Size of each control's Feather shape (between stroke centers), in logical pixels.
///
/// Feather's minus, square and x have different sizes on its 24-unit grid (14, 18 and 12 units),
/// which made the square look much bigger than the x. The mockup draws all three the same size,
/// so each one is scaled to this size; with the stroke they all look 11 pixels.
const ICON_GLYPH: f64 = 10.;

/// Stroke width of the Feather icons in logical pixels: thin, per the deck.
const ICON_STROKE: f64 = 1.;

// Spacing: the controls sit in a 6 px frame. Each one has a 24 px square clickable area,
// centered in the 36 px bar, so 6 px from the bar's top and bottom; the close area is 6 px from
// the right edge too, and the areas are 4 px apart.

/// How far the hover glow spreads around an icon's strokes (its blur radius).
const GLOW_RADIUS: f64 = 6.;

/// Width of the clickable area of each window control: 24 px and the gap to the next one.
const BUTTON_WIDTH: f64 = 28.;

/// Space between the rightmost clickable area and the window edge (the 6 px frame, minus half
/// the 4 px gap that each clickable area includes).
const RIGHT_PADDING: f64 = 4.;

/// Minimum space between the title and the controls.
const TITLE_GAP: f64 = 12.;

/// How long the hover glow takes to fade in and out.
const HOVER_FADE_IN_MS: u32 = 150;
const HOVER_FADE_OUT_MS: u32 = 220;
/// The title crossfades between its focused and unfocused colors.
const FOCUS_FADE_MS: u32 = 150;

/// The deck's "calm glide" curve, for every title bar fade.
const GLIDE: niri_config::animations::Curve =
    niri_config::animations::Curve::CubicBezier(0.22, 1., 0.36, 1.);

/// Window controls, left to right.
pub const BUTTONS: [TitleBarButton; 3] = [
    TitleBarButton::Minimize,
    TitleBarButton::Maximize,
    TitleBarButton::Close,
];

/// A window control on the right side of the title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleBarButton {
    /// Feather "minus".
    Minimize,
    /// Feather "square".
    Maximize,
    /// Feather "x".
    Close,
}

/// Hover and press state of a window's controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ControlsState {
    /// The control under the pointer.
    pub hovered: Option<TitleBarButton>,
    /// The control held down. It looks pressed only while the pointer is still over it.
    pub pressed: Option<TitleBarButton>,
}

impl ControlsState {
    /// The control to highlight, and whether it looks pressed.
    fn highlighted(self) -> Option<(TitleBarButton, bool)> {
        let hovered = self.hovered?;
        Some((hovered, self.pressed == Some(hovered)))
    }
}

/// What a point on the title bar does when clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleBarHit {
    /// Drag to move, double-click to maximize.
    Drag,
    /// A window control.
    Button(TitleBarButton),
}

/// Colors from the deck's Color Palette and Glass Material slides.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Palette {
    /// Title and icons on the focused window.
    text: Color,
    /// Title and icons on unfocused windows.
    secondary_text: Color,
    /// White tint over the blur.
    glass_tint: Color,
    /// Solid color with Reduce transparency.
    solid: Color,
    /// Soft glow around a hovered icon (the mode's accent color).
    glow: Color,
}

/// How strong the hover glow is (the user's choice: 35% of the first version).
const GLOW_STRENGTH: f32 = 0.35;

const LIGHT: Palette = Palette {
    // #223149
    text: Color::new_unpremul(34. / 255., 49. / 255., 73. / 255., 1.),
    // #516078
    secondary_text: Color::new_unpremul(81. / 255., 96. / 255., 120. / 255., 1.),
    // White 55%
    glass_tint: Color::new_unpremul(1., 1., 1., 0.55),
    // #F7F9FC
    solid: Color::new_unpremul(247. / 255., 249. / 255., 252. / 255., 1.),
    // Hover (the user's choice): a soft glow around the icon's strokes, in the accent color.
    glow: Color::new_unpremul(53. / 255., 87. / 255., 127. / 255., 0.6 * GLOW_STRENGTH),
};

const DARK: Palette = Palette {
    // #FFFFFF
    text: Color::new_unpremul(1., 1., 1., 1.),
    // White 85%
    secondary_text: Color::new_unpremul(1., 1., 1., 0.85),
    // White 8%
    glass_tint: Color::new_unpremul(1., 1., 1., 0.08),
    // #2E2F34
    solid: Color::new_unpremul(46. / 255., 47. / 255., 52. / 255., 1.),
    // Hover: a soft white glow (the dark accent is white 90%).
    glow: Color::new_unpremul(1., 1., 1., 0.9 * GLOW_STRENGTH),
};

fn palette(config: niri_config::Porcelain) -> &'static Palette {
    if config.dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

/// Returns what a point within the title bar hits.
///
/// `pos` is relative to the top left corner of the bar, which is `width` wide.
pub fn hit(width: f64, pos: Point<f64, Logical>) -> Option<TitleBarHit> {
    if pos.x < 0. || width <= pos.x || pos.y < 0. || HEIGHT <= pos.y {
        return None;
    }

    for (idx, button) in BUTTONS.iter().enumerate() {
        if button_rect(width, idx).contains(pos) {
            return Some(TitleBarHit::Button(*button));
        }
    }

    Some(TitleBarHit::Drag)
}

/// Clickable area of the button at `idx` in [`BUTTONS`], relative to the bar.
fn button_rect(width: f64, idx: usize) -> Rectangle<f64, Logical> {
    let from_right = (BUTTONS.len() - idx) as f64;
    let x = width - RIGHT_PADDING - from_right * BUTTON_WIDTH;
    Rectangle::new(Point::from((x, 0.)), Size::from((BUTTON_WIDTH, HEIGHT)))
}

/// Width the centered title may use without running into the controls.
fn max_title_width(width: f64) -> f64 {
    let controls = RIGHT_PADDING + BUTTONS.len() as f64 * BUTTON_WIDTH + TITLE_GAP;
    f64::max(0., width - controls * 2.)
}

niri_render_elements! {
    TitleBarRenderElement => {
        Texture = PrimaryGpuTextureRenderElement,
        Tint = BorderRenderElement,
        SolidColor = SolidColorRenderElement,
        BackgroundEffect = BackgroundEffectElement,
    }
}

/// The title bar of one window.
#[derive(Debug)]
pub struct TitleBar {
    /// Glass tint, or the solid color with Reduce transparency.
    background: BorderRenderElement,
    /// Fallback background when the rounded-corner shader is missing.
    background_fallback: SolidColorBuffer,
    /// Blur behind the bar.
    blur: BackgroundEffect,
    /// The control whose glow is showing (fading in, shown, or fading out).
    hover_button: Option<TitleBarButton>,
    /// Whether that control looks pressed.
    hover_pressed: bool,
    /// Strength of the glow: 0 or 1, or an animation between them.
    hover_alpha: HoverAlpha,
    clock: Clock,
    animations_off: bool,
    title: RefCell<TitleTexture>,
    /// The title in the unfocused color, for the focus crossfade.
    title_inactive: RefCell<TitleTexture>,
    /// How focused the title looks, 0 to 1 (fading when focus changes).
    active_alpha: HoverAlpha,
    /// Whether focus has been set once (the first doesn't fade).
    focus_known: bool,
    /// Icons at rest, in the secondary text color.
    icons: RefCell<IconTextures>,
    /// Icons while hovered, in the text color, and their glows.
    icons_hover: RefCell<IconTextures>,
    config: niri_config::Porcelain,
    width: f64,
    is_active: bool,
}

/// Strength of the hover glow.
#[derive(Debug)]
enum HoverAlpha {
    Static(f64),
    Animating(Animation),
}

impl HoverAlpha {
    fn value(&self) -> f64 {
        match self {
            HoverAlpha::Static(value) => *value,
            HoverAlpha::Animating(anim) => anim.clamped_value().clamp(0., 1.),
        }
    }

    fn target(&self) -> f64 {
        match self {
            HoverAlpha::Static(value) => *value,
            HoverAlpha::Animating(anim) => anim.to(),
        }
    }
}

impl TitleBar {
    pub fn new(clock: Clock) -> Self {
        Self {
            background: BorderRenderElement::empty(),
            background_fallback: SolidColorBuffer::new((0., 0.), [0., 0., 0., 0.]),
            blur: BackgroundEffect::new(),
            hover_button: None,
            hover_pressed: false,
            hover_alpha: HoverAlpha::Static(0.),
            clock,
            animations_off: false,
            title: RefCell::new(TitleTexture::default()),
            title_inactive: RefCell::new(TitleTexture::default()),
            active_alpha: HoverAlpha::Static(0.),
            focus_known: false,
            icons: RefCell::new(IconTextures::default()),
            icons_hover: RefCell::new(IconTextures::default()),
            config: niri_config::Porcelain::default(),
            width: 0.,
            is_active: false,
        }
    }

    pub fn update_config(
        &mut self,
        config: niri_config::Porcelain,
        blur_config: niri_config::Blur,
        animations_off: bool,
    ) {
        self.config = config;
        self.blur.update_config(blur_config);
        self.animations_off = animations_off;
    }

    /// Ends finished fades.
    pub fn advance_animations(&mut self) {
        for alpha in [&mut self.hover_alpha, &mut self.active_alpha] {
            if let HoverAlpha::Animating(anim) = alpha {
                if anim.is_done() {
                    *alpha = HoverAlpha::Static(anim.to());
                }
            }
        }
        if self.hover_alpha.value() == 0. && self.hover_alpha.target() == 0. {
            self.hover_button = None;
        }
    }

    pub fn are_animations_ongoing(&self) -> bool {
        matches!(self.hover_alpha, HoverAlpha::Animating(_))
            || matches!(self.active_alpha, HoverAlpha::Animating(_))
    }

    /// A fade of `from` to `target` over `duration_ms`, on the glide curve.
    fn fade(&self, from: f64, target: f64, duration_ms: u32) -> HoverAlpha {
        let config = niri_config::Animation {
            off: self.animations_off,
            kind: niri_config::animations::Kind::Easing(niri_config::animations::EasingParams {
                duration_ms,
                curve: GLIDE,
            }),
        };
        HoverAlpha::Animating(Animation::new(self.clock.clone(), from, target, 0., config))
    }

    /// Fades the glow to `target` (0 or 1), from wherever it is now.
    fn fade_hover(&mut self, target: f64) {
        if self.hover_alpha.target() == target {
            return;
        }
        let duration_ms = if target > 0. {
            HOVER_FADE_IN_MS
        } else {
            HOVER_FADE_OUT_MS
        };
        self.hover_alpha = self.fade(self.hover_alpha.value(), target, duration_ms);
    }

    /// Updates the background for the bar's current size, focus, corner radius and controls.
    pub fn update_render_elements(
        &mut self,
        width: f64,
        is_active: bool,
        radius: CornerRadius,
        scale: f64,
        controls: ControlsState,
    ) {
        self.width = width;
        self.is_active = is_active;

        // Focus: the title crossfades between its focused and unfocused colors.
        let active = if is_active { 1. } else { 0. };
        if !self.focus_known {
            self.focus_known = true;
            self.active_alpha = HoverAlpha::Static(active);
        } else if self.active_alpha.target() != active {
            self.active_alpha = self.fade(self.active_alpha.value(), active, FOCUS_FADE_MS);
        }

        // Hover: the glow fades in on the hovered control and out when the pointer leaves the
        // controls. Moving between controls moves the glow straight away.
        match controls.highlighted() {
            Some((button, pressed)) => {
                self.hover_button = Some(button);
                self.hover_pressed = pressed;
                self.fade_hover(1.);
            }
            None => {
                self.hover_pressed = false;
                self.fade_hover(0.);
            }
        }

        let size = Size::from((width, HEIGHT));
        let radius = radius.fit_to(size.w as f32, size.h as f32);

        let palette = palette(self.config);
        let color = if self.config.reduce_transparency {
            palette.solid
        } else {
            palette.glass_tint
        };

        self.background.update(
            size,
            Rectangle::from_size(size),
            GradientInterpolation::default(),
            color,
            color,
            0.,
            Rectangle::from_size(size),
            0.,
            radius,
            scale as f32,
            1.,
        );
        self.background_fallback
            .update(size, color.to_array_premul());

        // Glass is blur with the deck's saturation and noise, which come from the `blur {}`
        // config section. Reduce transparency turns the blur off.
        let effect = niri_config::BackgroundEffect {
            blur: Some(!self.config.reduce_transparency),
            xray: Some(false),
            noise: None,
            saturation: None,
        };
        self.blur.update_render_elements(radius, effect, false);
    }

    /// Renders the bar with its top left corner at `location`.
    ///
    /// `title` is `None` when there is no title or it must stay hidden (blocked-out windows).
    pub fn render<R: NiriRenderer>(
        &self,
        mut ctx: RenderCtx<R>,
        location: Point<f64, Logical>,
        title: Option<&str>,
        scale: f64,
        xray_pos: XrayPos,
        push: &mut dyn FnMut(TitleBarRenderElement),
    ) {
        let palette = palette(self.config);

        let has_shader = BorderRenderElement::has_shader(ctx.renderer);
        let renderer = ctx.as_gles().renderer;

        // Window controls. At rest they are quiet, in the secondary text color; the hovered one
        // turns to the text color and glows softly. Held, the glow dims.
        let hover_alpha = if self.hover_button.is_some() {
            self.hover_alpha.value()
        } else {
            0.
        };
        let mut icons = self.icons.borrow_mut();
        let mut icons_hover = self.icons_hover.borrow_mut();
        let rest = icons
            .get(renderer, scale, palette.secondary_text, None)
            .cloned();
        let hover = (hover_alpha > 0.)
            .then(|| icons_hover.get(renderer, scale, palette.text, Some(palette.glow)))
            .flatten()
            .cloned();
        for (idx, button) in BUTTONS.iter().enumerate() {
            let rect = button_rect(self.width, idx);
            let center = rect.loc + rect.size.to_point().downscale(2.);
            let at = |size: Size<f64, Logical>| {
                round_point(location + center - size.to_point().downscale(2.), scale)
            };

            let hovered = self.hover_button == Some(*button) && hover_alpha > 0.;
            let alpha = if hovered { hover_alpha as f32 } else { 0. };

            if let (Some(hover), true) = (&hover, hovered) {
                let texture = &hover.icons[idx];
                push_texture(texture.clone(), at(texture.logical_size()), alpha, push);
            }
            if let Some(rest) = &rest {
                if alpha < 1. {
                    let texture = &rest.icons[idx];
                    push_texture(
                        texture.clone(),
                        at(texture.logical_size()),
                        1. - alpha,
                        push,
                    );
                }
            }
            if let (Some(hover), true) = (&hover, hovered) {
                if let Some(glow) = &hover.glows {
                    let strength = if self.hover_pressed { 0.5 } else { 1. };
                    let texture = &glow[idx];
                    let alpha = alpha * strength;
                    push_texture(texture.clone(), at(texture.logical_size()), alpha, push);
                }
            }
        }
        drop(icons);
        drop(icons_hover);

        // Centered title.
        if let Some(title) = title {
            // Focused over unfocused: the focused color fades in on top.
            let max_width = max_title_width(self.width);
            let active = self.active_alpha.value() as f32;
            let mut layers = Vec::new();
            if active > 0. {
                layers.push((&self.title, palette.text, active));
            }
            if active < 1. {
                layers.push((&self.title_inactive, palette.secondary_text, 1.));
            }
            for (cache, color, alpha) in layers {
                let mut cache = cache.borrow_mut();
                if let Some(texture) = cache.get(renderer, title, scale, color, max_width) {
                    let size = texture.logical_size();
                    let loc = (Size::from((self.width, HEIGHT)).to_point() - size.to_point())
                        .downscale(2.);
                    let loc = round_point(location + loc, scale);
                    push_texture(texture, loc, alpha, push);
                }
            }
        }

        // Background: tint (or solid color) over the blur.
        if has_shader {
            let elem = self.background.clone().with_location(location);
            push(TitleBarRenderElement::Tint(elem));
        } else {
            let elem = SolidColorRenderElement::from_buffer(
                &self.background_fallback,
                location,
                1.,
                Kind::Unspecified,
            );
            push(TitleBarRenderElement::SolidColor(elem));
        }

        if !self.config.reduce_transparency {
            let geometry = Rectangle::new(location, Size::from((self.width, HEIGHT)));
            let params = RenderParams {
                geometry,
                subregion: None,
                clip: Some((geometry, CornerRadius::default())),
                scale,
            };
            self.blur
                .render(ctx.as_gles(), None, params, xray_pos, &mut |elem| {
                    push(TitleBarRenderElement::BackgroundEffect(elem))
                });
        }
    }
}

fn round_point(point: Point<f64, Logical>, scale: f64) -> Point<f64, Logical> {
    Point::from((
        round_logical_in_physical(scale, point.x),
        round_logical_in_physical(scale, point.y),
    ))
}

fn push_texture(
    texture: TextureBuffer<GlesTexture>,
    location: Point<f64, Logical>,
    alpha: f32,
    push: &mut dyn FnMut(TitleBarRenderElement),
) {
    let elem = TextureRenderElement::from_texture_buffer(
        texture,
        location,
        alpha,
        None,
        None,
        Kind::Unspecified,
    );
    push(TitleBarRenderElement::Texture(
        PrimaryGpuTextureRenderElement(elem),
    ));
}

/// Cached title texture.
#[derive(Debug, Default)]
struct TitleTexture {
    title: String,
    scale: f64,
    color: Color,
    /// Width the title was ellipsized to, if it didn't fit.
    ellipsized_to: Option<f64>,
    /// Natural width of the full title.
    natural_width: f64,
    texture: Option<Option<TextureBuffer<GlesTexture>>>,
}

impl TitleTexture {
    fn get(
        &mut self,
        renderer: &mut GlesRenderer,
        title: &str,
        scale: f64,
        color: Color,
        max_width: f64,
    ) -> Option<TextureBuffer<GlesTexture>> {
        if self.title != title || self.scale != scale || self.color != color {
            self.texture = None;
            self.ellipsized_to = None;
            self.title = title.to_owned();
            self.scale = scale;
            self.color = color;
        }

        // Re-render only when the fit changes: a long title is ellipsized to the space it has,
        // a short one is rendered once at its natural width.
        if self.texture.is_some() {
            let fits = self.natural_width <= max_width;
            let stale = match self.ellipsized_to {
                None => !fits,
                Some(width) => fits || width != max_width,
            };
            if stale {
                self.texture = None;
            }
        }

        if self.texture.is_none() {
            let rendered = render_title(renderer, title, scale, color, max_width)
                .map_err(|err| debug!("error rendering the title bar title: {err:?}"))
                .ok();
            match rendered {
                Some((texture, natural_width, ellipsized)) => {
                    self.natural_width = natural_width;
                    self.ellipsized_to = ellipsized.then_some(max_width);
                    self.texture = Some(Some(texture));
                }
                None => self.texture = Some(None),
            }
        }

        self.texture.clone().flatten()
    }
}

/// Renders the title, ellipsized to `max_width` if it is wider.
///
/// Returns the texture, the natural (unellipsized) logical width and whether it was ellipsized.
fn render_title(
    renderer: &mut GlesRenderer,
    title: &str,
    scale: f64,
    color: Color,
    max_width: f64,
) -> anyhow::Result<(TextureBuffer<GlesTexture>, f64, bool)> {
    let _span = tracy_client::span!("title_bar::render_title");

    let (surface, natural_width, ellipsized) = draw_title(title, scale, color, max_width)?;
    let texture = upload(renderer, surface, scale)?;
    Ok((texture, natural_width, ellipsized))
}

/// Draws the title, ellipsized to `max_width` if it is wider.
///
/// Returns the image, the natural (unellipsized) logical width and whether it was ellipsized.
fn draw_title(
    title: &str,
    scale: f64,
    color: Color,
    max_width: f64,
) -> anyhow::Result<(ImageSurface, f64, bool)> {
    ensure!(!title.is_empty());
    ensure!(max_width > 0.);

    let mut font = FontDescription::from_string(FONT);
    font.set_absolute_size(to_physical_precise_round(scale, font.size()));

    let surface = ImageSurface::create(cairo::Format::ARgb32, 0, 0)?;
    let cr = cairo::Context::new(&surface)?;
    let layout = pangocairo::functions::create_layout(&cr);
    layout.context().set_round_glyph_positions(false);
    layout.set_single_paragraph_mode(true);
    layout.set_font_description(Some(&font));
    layout.set_text(title);

    let (natural_width, _) = layout.pixel_size();
    let natural_width_logical = f64::from(natural_width) / scale;

    let max_width_px: i32 = to_physical_precise_round(scale, max_width);
    let ellipsized = natural_width > max_width_px;
    if ellipsized {
        layout.set_width(max_width_px * pangocairo::pango::SCALE);
        layout.set_ellipsize(EllipsizeMode::End);
    }

    let (width, height) = layout.pixel_size();
    ensure!(width > 0 && height > 0);

    // Guard against overly long window titles.
    let width = min(width, 16383);
    let height = min(height, 16383);

    let surface = ImageSurface::create(cairo::Format::ARgb32, width, height)?;
    let cr = cairo::Context::new(&surface)?;
    let [r, g, b, a] = color.to_array_unpremul();
    cr.set_source_rgba(r.into(), g.into(), b.into(), a.into());
    pangocairo::functions::show_layout(&cr, &layout);

    drop(cr);
    Ok((surface, natural_width_logical, ellipsized))
}

/// Window control icons, in [`BUTTONS`] order, and their glows if they have one.
#[derive(Debug, Clone)]
struct Icons {
    icons: [TextureBuffer<GlesTexture>; 3],
    glows: Option<[TextureBuffer<GlesTexture>; 3]>,
}

/// Cached window control icons.
#[derive(Debug, Default)]
struct IconTextures {
    scale: f64,
    color: Color,
    glow: Option<Color>,
    textures: Option<Option<Icons>>,
}

impl IconTextures {
    fn get(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        color: Color,
        glow: Option<Color>,
    ) -> Option<&Icons> {
        if self.scale != scale || self.color != color || self.glow != glow {
            self.textures = None;
            self.scale = scale;
            self.color = color;
            self.glow = glow;
        }

        self.textures
            .get_or_insert_with(|| {
                let mut render = |surface: anyhow::Result<ImageSurface>| {
                    surface
                        .and_then(|surface| upload(renderer, surface, scale))
                        .map_err(|err| debug!("error rendering a title bar icon: {err:?}"))
                        .ok()
                };
                let icons = [
                    render(draw_icon(BUTTONS[0], scale, color))?,
                    render(draw_icon(BUTTONS[1], scale, color))?,
                    render(draw_icon(BUTTONS[2], scale, color))?,
                ];
                let glows = match glow {
                    Some(glow) => Some([
                        render(draw_glow(BUTTONS[0], scale, glow))?,
                        render(draw_glow(BUTTONS[1], scale, glow))?,
                        render(draw_glow(BUTTONS[2], scale, glow))?,
                    ]),
                    None => None,
                };
                Some(Icons { icons, glows })
            })
            .as_ref()
    }
}

/// Draws a soft glow around an icon, into an image like [`draw_icon`]'s: the icon's strokes,
/// a little wider, blurred.
fn draw_glow(button: TitleBarButton, scale: f64, color: Color) -> anyhow::Result<ImageSurface> {
    let size: i32 = to_physical_precise_round(scale, ICON_SIZE);
    ensure!(size > 0);

    let mut surface = ImageSurface::create(cairo::Format::ARgb32, size, size)?;
    {
        let cr = cairo::Context::new(&surface)?;
        let (grid_scale, stroke) = icon_transform(&cr, button, scale, size);
        draw_feather_icon(&cr, button);
        cr.set_line_cap(LineCap::Round);
        cr.set_line_join(LineJoin::Round);
        cr.set_line_width((stroke + 2. * scale) / grid_scale);
        let [r, g, b, a] = color.to_array_unpremul();
        cr.set_source_rgba(r.into(), g.into(), b.into(), a.into());
        cr.stroke()?;
    }

    let radius = (GLOW_RADIUS * scale).round().max(1.) as usize;
    blur(&mut surface, radius)?;
    Ok(surface)
}

/// Blurs an image in place, close to a Gaussian blur of `radius` (three box blurs).
fn blur(surface: &mut ImageSurface, radius: usize) -> anyhow::Result<()> {
    surface.flush();
    let width = surface.width() as usize;
    let height = surface.height() as usize;
    let stride = surface.stride() as usize;
    let mut data = surface.data()?;

    // Box widths for three passes approximating a Gaussian with sigma = radius / 2.
    let box_radius = (radius / 2).max(1);
    let mut line = Vec::new();
    for _ in 0..3 {
        for y in 0..height {
            line.clear();
            line.extend((0..width).map(|x| y * stride + x * 4));
            box_blur_line(&mut data, &line, box_radius);
        }
        for x in 0..width {
            line.clear();
            line.extend((0..height).map(|y| y * stride + x * 4));
            box_blur_line(&mut data, &line, box_radius);
        }
    }
    Ok(())
}

/// Box-blurs the pixels at `offsets` (one row or column), every channel; outside is clear.
fn box_blur_line(data: &mut [u8], offsets: &[usize], radius: usize) {
    let len = offsets.len();
    let window = (2 * radius + 1) as u32;
    let mut source = vec![[0u8; 4]; len];
    for (pixel, &offset) in source.iter_mut().zip(offsets) {
        pixel.copy_from_slice(&data[offset..offset + 4]);
    }

    let mut sum = [0u32; 4];
    for pixel in source.iter().take(radius.min(len)) {
        for c in 0..4 {
            sum[c] += u32::from(pixel[c]);
        }
    }
    for (i, &offset) in offsets.iter().enumerate() {
        if i + radius < len {
            for c in 0..4 {
                sum[c] += u32::from(source[i + radius][c]);
            }
        }
        if i > radius {
            for c in 0..4 {
                sum[c] -= u32::from(source[i - radius - 1][c]);
            }
        }
        for c in 0..4 {
            data[offset + c] = ((sum[c] + window / 2) / window) as u8;
        }
    }
}

/// Physical stroke width and shape size of the icons at `scale`, snapped for crisp lines.
fn icon_metrics(scale: f64) -> (f64, f64) {
    let stroke = (ICON_STROKE * scale).round().max(1.);
    // An even size, so the shape's edges land on the same kind of pixel position as its center.
    let glyph = 2. * (ICON_GLYPH * scale / 2.).round();
    (stroke, glyph)
}

/// Scales and centers the 24-unit Feather grid so the icon's shape is `ICON_GLYPH` wide.
///
/// Thin lines blur when they straddle two pixels, so the center is snapped: to a pixel center
/// for an odd stroke width, to a pixel edge for an even one. Then the minus, the square's sides
/// and the stroke all cover whole pixels.
///
/// Returns the grid scale and the physical stroke width.
fn icon_transform(
    cr: &cairo::Context,
    button: TitleBarButton,
    scale: f64,
    size: i32,
) -> (f64, f64) {
    let (stroke, glyph) = icon_metrics(scale);
    let grid_scale = glyph / feather_extent(button);
    let mut center = (f64::from(size) / 2.).floor();
    if stroke % 2. == 1. {
        center += 0.5;
    }
    cr.translate(center, center);
    cr.scale(grid_scale, grid_scale);
    cr.translate(-12., -12.);
    (grid_scale, stroke)
}

/// Size of a Feather icon's shape on its 24-unit grid, between stroke centers.
fn feather_extent(button: TitleBarButton) -> f64 {
    match button {
        TitleBarButton::Minimize => 14.,
        TitleBarButton::Maximize => 18.,
        TitleBarButton::Close => 12.,
    }
}

/// Draws a Feather icon (feathericons.com, MIT license) from its 24 × 24 SVG paths.
///
/// Every icon is centered on (12, 12).
fn draw_feather_icon(cr: &cairo::Context, button: TitleBarButton) {
    match button {
        // <line x1="5" y1="12" x2="19" y2="12"/>
        TitleBarButton::Minimize => {
            cr.move_to(5., 12.);
            cr.line_to(19., 12.);
        }
        // <rect x="3" y="3" width="18" height="18" rx="2" ry="2"/>
        TitleBarButton::Maximize => {
            let (x, y, w, h, r) = (3., 3., 18., 18., 2.);
            let pi = std::f64::consts::PI;
            cr.new_sub_path();
            cr.arc(x + w - r, y + r, r, -pi / 2., 0.);
            cr.arc(x + w - r, y + h - r, r, 0., pi / 2.);
            cr.arc(x + r, y + h - r, r, pi / 2., pi);
            cr.arc(x + r, y + r, r, pi, 3. * pi / 2.);
            cr.close_path();
        }
        // <line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>
        TitleBarButton::Close => {
            cr.move_to(18., 6.);
            cr.line_to(6., 18.);
            cr.move_to(6., 6.);
            cr.line_to(18., 18.);
        }
    }
}

/// Draws a window control icon into an image `ICON_SIZE` logical pixels wide.
fn draw_icon(button: TitleBarButton, scale: f64, color: Color) -> anyhow::Result<ImageSurface> {
    let size: i32 = to_physical_precise_round(scale, ICON_SIZE);
    ensure!(size > 0);

    let surface = ImageSurface::create(cairo::Format::ARgb32, size, size)?;
    let cr = cairo::Context::new(&surface)?;

    let (grid_scale, stroke) = icon_transform(&cr, button, scale, size);
    draw_feather_icon(&cr, button);

    // Keep the stroke at ICON_STROKE logical pixels (snapped) whatever the scaling.
    cr.set_line_width(stroke / grid_scale);
    cr.set_line_cap(LineCap::Round);
    cr.set_line_join(LineJoin::Round);
    let [r, g, b, a] = color.to_array_unpremul();
    cr.set_source_rgba(r.into(), g.into(), b.into(), a.into());
    cr.stroke()?;

    drop(cr);
    Ok(surface)
}

/// Uploads a cairo image as a texture.
fn upload(
    renderer: &mut GlesRenderer,
    surface: ImageSurface,
    scale: f64,
) -> anyhow::Result<TextureBuffer<GlesTexture>> {
    let size = (surface.width(), surface.height());
    let data = surface.take_data()?;
    let texture = TextureBuffer::from_memory(
        renderer,
        &data,
        Fourcc::Argb8888,
        size,
        false,
        scale,
        Transform::Normal,
        Vec::new(),
    )?;
    Ok(texture)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f64 = 800.;

    fn hit_at(x: f64, y: f64) -> Option<TitleBarHit> {
        hit(WIDTH, Point::from((x, y)))
    }

    #[test]
    fn controls_sit_on_the_right_in_order() {
        // 24 px areas in a 6 px frame, 4 px apart: the close icon's center is 18 from the edge,
        // like its center is 18 from the bar's top.
        let close = WIDTH - 18.;
        let maximize = close - 28.;
        let minimize = maximize - 28.;

        let button = |b| Some(TitleBarHit::Button(b));
        assert_eq!(hit_at(close, 18.), button(TitleBarButton::Close));
        assert_eq!(hit_at(maximize, 18.), button(TitleBarButton::Maximize));
        assert_eq!(hit_at(minimize, 18.), button(TitleBarButton::Minimize));
    }

    #[test]
    fn rest_of_the_bar_drags() {
        assert_eq!(hit_at(0., 0.), Some(TitleBarHit::Drag));
        assert_eq!(hit_at(WIDTH / 2., 18.), Some(TitleBarHit::Drag));
        // The padding right of the close button drags too.
        assert_eq!(hit_at(WIDTH - 2., 18.), Some(TitleBarHit::Drag));
    }

    #[test]
    fn outside_the_bar_is_no_hit() {
        assert_eq!(hit_at(-1., 10.), None);
        assert_eq!(hit_at(WIDTH, 10.), None);
        assert_eq!(hit_at(10., HEIGHT), None);
        assert_eq!(hit_at(10., -1.), None);
    }

    #[test]
    fn title_never_runs_into_the_controls() {
        // 4 + 3 × 28 + 12 = 100 on each side, since the title stays centered.
        assert_eq!(max_title_width(800.), 800. - 200.);
        assert_eq!(max_title_width(200.), 0.);
    }

    /// Bounding box (x, y, width, height) of an image's visible pixels.
    fn ink(surface: &mut ImageSurface) -> (i32, i32, i32, i32) {
        let (w, h, stride) = (surface.width(), surface.height(), surface.stride());
        let data = surface.data().unwrap();
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1, -1);
        for y in 0..h {
            for x in 0..w {
                // ARGB32 is native-endian; alpha is the high byte.
                let px = &data[(y * stride + x * 4) as usize..][..4];
                let alpha = u32::from_ne_bytes(px.try_into().unwrap()) >> 24;
                if alpha > 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        (x0, y0, x1 - x0 + 1, y1 - y0 + 1)
    }

    #[test]
    fn controls_look_the_same_size() {
        // As in the deck's mockup: minus, square and x are equally wide, and centered.
        for scale in [1., 1.5, 2.] {
            let color = LIGHT.text;
            let mut widths = vec![];
            for button in BUTTONS {
                let mut surface = draw_icon(button, scale, color).unwrap();
                let size = surface.width();
                let (x, y, w, h) = ink(&mut surface);
                // Centered in the texture (within a pixel).
                assert!((2 * x + w - size).abs() <= 1, "{button:?} at {scale}");
                assert!((2 * y + h - size).abs() <= 1, "{button:?} at {scale}");
                widths.push(w);
            }

            // The shape plus the stroke: 11 px at scale 1.
            let (stroke, glyph) = icon_metrics(scale);
            let expected = (glyph + stroke) as i32;
            for w in widths {
                assert!((w - expected).abs() <= 1, "width {w}, expected {expected}");
            }
        }
    }

    #[test]
    fn controls_highlight_while_hovered_and_press_while_held() {
        let hovered = ControlsState {
            hovered: Some(TitleBarButton::Close),
            pressed: None,
        };
        assert_eq!(hovered.highlighted(), Some((TitleBarButton::Close, false)));

        let held = ControlsState {
            hovered: Some(TitleBarButton::Close),
            pressed: Some(TitleBarButton::Close),
        };
        assert_eq!(held.highlighted(), Some((TitleBarButton::Close, true)));

        // Held, but the pointer slid onto another control: that one is only hovered.
        let slid = ControlsState {
            hovered: Some(TitleBarButton::Maximize),
            pressed: Some(TitleBarButton::Close),
        };
        assert_eq!(slid.highlighted(), Some((TitleBarButton::Maximize, false)));

        // Held, but the pointer left the controls: nothing is highlighted.
        let left = ControlsState {
            hovered: None,
            pressed: Some(TitleBarButton::Close),
        };
        assert_eq!(left.highlighted(), None);
    }

    /// Writes the title and icons, drawn by the code above, to raw ARGB files for a visual check.
    ///
    /// Run with `PORCELAIN_PREVIEW_DIR=dir cargo test -- --ignored preview`.
    #[test]
    #[ignore]
    fn preview() {
        let dir = std::env::var("PORCELAIN_PREVIEW_DIR").unwrap();
        let save = |name: &str, mut surface: ImageSurface| {
            let (w, h, stride) = (surface.width(), surface.height(), surface.stride());
            let data = surface.data().unwrap().to_vec();
            let header = format!("{w} {h} {stride}\n");
            let mut bytes = header.into_bytes();
            bytes.extend(data);
            std::fs::write(format!("{dir}/{name}.argb"), bytes).unwrap();
        };
        for scale in [1., 2.] {
            for (palette, mode) in [(&LIGHT, "light"), (&DARK, "dark")] {
                let (title, _, _) = draw_title("Documents", scale, palette.text, 600.).unwrap();
                save(&format!("title-{mode}-{scale}"), title);
                for button in BUTTONS {
                    let icon = draw_icon(button, scale, palette.text).unwrap();
                    save(&format!("icon-{button:?}-{mode}-{scale}"), icon);
                    let icon = draw_icon(button, scale, palette.secondary_text).unwrap();
                    save(&format!("rest-{button:?}-{mode}-{scale}"), icon);
                    let glow = draw_glow(button, scale, palette.glow).unwrap();
                    save(&format!("glow-{button:?}-{mode}-{scale}"), glow);
                }
            }
        }
    }
}
