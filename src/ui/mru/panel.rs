//! Porcelain: how the window switcher looks. Small pictures of all windows on one glass panel in
//! the middle of the screen; the chosen one lies on a lighter field. Above each picture stand its
//! app's tile and its title.

use std::fs;
use std::path::PathBuf;

use anyhow::{ensure, Context as _};
use niri_config::porcelain::theme::{self, app_tile, glass, radius, space, switcher};
use niri_config::porcelain::{color, Porcelain};
use niri_config::{BackgroundEffect as EffectConfig, Blur, GradientInterpolation};
use pango::EllipsizeMode;

use super::*;
use crate::render_helpers::background_effect::{BackgroundEffect, RenderParams};
use crate::render_helpers::window_frame::WindowFrame;
use crate::render_helpers::xray::XrayPos;
use crate::utils::round_logical_in_physical_max1;

/// The largest a window's picture can be.
const PICTURE_WIDTH: f64 = switcher::ITEM_WIDTH - 2. * switcher::ITEM_PADDING;
const PICTURE_HEIGHT: f64 = switcher::PICTURE_HEIGHT;

/// A window's field: tile and title above the picture.
const ITEM_WIDTH: f64 = switcher::ITEM_WIDTH;
const ITEM_HEIGHT: f64 = app_tile::SMALL_SIZE + PICTURE_HEIGHT + 3. * switcher::ITEM_PADDING;

fn item_size() -> Size<f64, Logical> {
    Size::from((ITEM_WIDTH, ITEM_HEIGHT))
}

/// Where the panel is, and each window in it.
#[derive(Debug, PartialEq)]
pub struct Places {
    pub panel: Rectangle<f64, Logical>,
    /// The number of the first window that fits, and the places from it on.
    pub first: usize,
    pub items: Vec<Rectangle<f64, Logical>>,
}

/// Places `count` windows in as few rows as fit on the screen. When there are too many, the rows
/// up to the chosen one's show.
pub fn arrange(count: usize, chosen: usize, screen: Size<f64, Logical>) -> Places {
    let gap = space::SMALL;
    let around = 2. * (space::HUGE + space::MEDIUM);
    let fit = |space: f64, item: f64| f64::max(1., (space - around + gap) / (item + gap)) as usize;

    let rows = count.div_ceil(fit(screen.w, ITEM_WIDTH));
    let columns = count.div_ceil(rows.max(1)).max(1);
    let shown = usize::min(rows, fit(screen.h, ITEM_HEIGHT));
    let first_row = (chosen / columns + 1).saturating_sub(shown);

    let length = |item: f64, n: usize| {
        n as f64 * item + n.saturating_sub(1) as f64 * gap + 2. * space::MEDIUM
    };
    let size = Size::from((length(ITEM_WIDTH, columns), length(ITEM_HEIGHT, shown)));
    let panel = Rectangle::new((screen - size).downscale(2.).to_point(), size);

    let first = first_row * columns;
    let items = (0..usize::min(count - first, shown * columns)).map(|i| {
        let (row, column) = (i / columns, i % columns);
        let offset = Point::from((
            space::MEDIUM + column as f64 * (ITEM_WIDTH + gap),
            space::MEDIUM + row as f64 * (ITEM_HEIGHT + gap),
        ));
        Rectangle::new(panel.loc + offset, item_size())
    });
    Places {
        panel,
        first,
        items: items.collect(),
    }
}

/// How large a window's picture is, and where in its field.
pub fn picture(window: Size<f64, Logical>, item: Point<f64, Logical>) -> Rectangle<f64, Logical> {
    let scale = f64::min(PICTURE_WIDTH / window.w, PICTURE_HEIGHT / window.h);
    let size = window.upscale(f64::min(scale, 1.));
    let top = 2. * switcher::ITEM_PADDING + app_tile::SMALL_SIZE;
    let place = Point::from((switcher::ITEM_PADDING, top));
    let centered = (Size::from((PICTURE_WIDTH, PICTURE_HEIGHT)) - size)
        .downscale(2.)
        .to_point();
    Rectangle::new(item + place + centered, size)
}

/// A field of one color with round corners.
pub fn fill(
    element: &mut BorderRenderElement,
    size: Size<f64, Logical>,
    fill: Color,
    radius: f64,
    scale: f64,
) {
    let area = Rectangle::from_size(size);
    let radius = CornerRadius::from(radius as f32).fit_to(size.w as f32, size.h as f32);
    element.update(
        size,
        area,
        GradientInterpolation::default(),
        fill,
        fill,
        0.,
        area,
        0.,
        radius,
        scale as f32,
        1.,
    );
}

/// The panel's glass.
#[derive(Debug)]
pub struct Panel {
    glass: BackgroundEffect,
    tint: BorderRenderElement,
    frame: WindowFrame,
    chosen: BorderRenderElement,
}

impl Panel {
    pub fn new() -> Self {
        Self {
            glass: BackgroundEffect::new(),
            tint: BorderRenderElement::empty(),
            frame: WindowFrame::new(),
            chosen: BorderRenderElement::empty(),
        }
    }

    pub fn update(&mut self, size: Size<f64, Logical>, scale: f64, look: Porcelain, blur: Blur) {
        let palette = palette(look);
        let corners = CornerRadius::from(radius::CARD as f32);
        self.glass.update_config(look.blur(blur));
        self.glass.update_render_elements(
            corners,
            EffectConfig {
                blur: Some(true),
                xray: Some(false),
                ..Default::default()
            },
            false,
        );
        let tint = if look.reduce_transparency {
            palette.solid
        } else {
            palette.glass_tint
        };
        fill(&mut self.tint, size, color(tint), radius::CARD, scale);
        self.frame
            .update(size, corners, scale, look.dark_mode, 1., 1.);
        let selection = color(palette.selection);
        fill(
            &mut self.chosen,
            item_size(),
            selection,
            switcher::ITEM_RADIUS,
            scale,
        );
    }

    pub fn chosen(&self, item: Point<f64, Logical>) -> BorderRenderElement {
        self.chosen.clone().with_location(item)
    }

    /// The panel itself, without what is blurred behind it.
    pub fn render<R: NiriRenderer>(
        &self,
        location: Point<f64, Logical>,
        push: &mut dyn FnMut(WindowMruUiRenderElement<R>),
    ) {
        push(self.tint.clone().with_location(location).into());
        if let Some(frame) = self.frame.render(location) {
            push(frame.into());
        }
    }

    /// What is blurred behind it.
    pub fn render_glass<R: NiriRenderer>(
        &self,
        mut ctx: RenderCtx<R>,
        geometry: Rectangle<f64, Logical>,
        scale: f64,
        alpha: f32,
        push: &mut dyn FnMut(WindowMruUiRenderElement<R>),
    ) {
        let params = RenderParams {
            geometry,
            subregion: None,
            clip: Some((geometry, CornerRadius::default())),
            scale,
            alpha,
        };
        let xray_pos = XrayPos::default().offset(geometry.loc);
        self.glass
            .render(ctx.as_gles(), None, params, xray_pos, &mut |elem| {
                push(elem.into())
            });
    }
}

pub fn palette(look: Porcelain) -> &'static theme::Palette {
    if look.dark_mode {
        &theme::DARK
    } else {
        &theme::LIGHT
    }
}

pub fn title_font() -> FontDescription {
    let mut font = FontDescription::new();
    font.set_family(theme::font::FAMILY);
    font.set_absolute_size(switcher::TITLE * f64::from(pango::SCALE));
    font
}

/// How wide a title can be, next to its app's tile.
pub const TITLE_WIDTH: f64 = PICTURE_WIDTH - app_tile::SMALL_SIZE - switcher::ITEM_PADDING;

/// Shortens a title that is too long for its place, with an ellipsis.
pub fn shorten(layout: &pango::Layout, scale: f64) {
    layout.set_width(to_physical_precise_round::<i32>(scale, TITLE_WIDTH) * pango::SCALE);
    layout.set_ellipsize(EllipsizeMode::End);
}

/// Where a title goes, and where its app's tile does.
pub fn title_place(item: Point<f64, Logical>, height: f64) -> Point<f64, Logical> {
    let left = 2. * switcher::ITEM_PADDING + app_tile::SMALL_SIZE;
    let top = switcher::ITEM_PADDING + (app_tile::SMALL_SIZE - height) / 2.;
    item + Point::from((left, top))
}

/// The tile that the shell drew for an app: a square of premultiplied pixels, one of them on each
/// side for the thin line around the tile.
fn tile_file(app_id: &str) -> Option<PathBuf> {
    // It is a file's name.
    if app_id.is_empty() || app_id.starts_with('.') || app_id.contains('/') {
        return None;
    }
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    let tiles = PathBuf::from(runtime).join("porcelain/tiles");
    Some(tiles.join(app_id))
}

pub fn load_tile(
    renderer: &mut GlesRenderer,
    app_id: &str,
    scale: f64,
) -> anyhow::Result<MruTexture> {
    const LARGEST: usize = 1024; // not a design value

    let path = tile_file(app_id).context("no such app")?;
    let data = fs::read(path)?;
    let side = (data.len() / 4).isqrt();
    ensure!(0 < side && side <= LARGEST && side * side * 4 == data.len());
    TextureBuffer::from_memory(
        renderer,
        &data,
        Fourcc::Argb8888,
        (side as i32, side as i32),
        false,
        scale,
        Transform::Normal,
        Vec::new(),
    )
    .map_err(Into::into)
}

pub fn tile_element(
    texture: MruTexture,
    item: Point<f64, Logical>,
) -> PrimaryGpuTextureRenderElement {
    let line = round_logical_in_physical_max1(texture.texture_scale().x, glass::EDGE_WIDTH);
    let place = switcher::ITEM_PADDING - line;
    let side = app_tile::SMALL_SIZE + 2. * line;
    PrimaryGpuTextureRenderElement(TextureRenderElement::from_texture_buffer(
        texture,
        item + Point::from((place, place)),
        1.,
        None,
        Some(Size::from((side, side))),
        Kind::Unspecified,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acer() -> Size<f64, Logical> {
        Size::from((1536., 864.))
    }

    #[test]
    fn everything_fits_on_the_screen() {
        for screen in [acer(), (1920., 1080.).into(), (800., 600.).into()] {
            for count in 1..60 {
                for chosen in [0, count / 2, count - 1] {
                    let places = arrange(count, chosen, screen);
                    let all = Rectangle::from_size(screen);
                    assert!(all.contains_rect(places.panel), "{count} {places:?}");
                    for item in &places.items {
                        assert!(places.panel.contains_rect(*item));
                    }
                    let shown = places.first..places.first + places.items.len();
                    assert!(shown.contains(&chosen), "{count} {chosen} {places:?}");
                }
            }
        }
    }

    #[test]
    fn rows_are_even() {
        let places = arrange(8, 0, acer());
        assert_eq!(places.items.len(), 8);
        assert_eq!(places.items[4].loc.x, places.items[0].loc.x);
        assert_eq!(arrange(3, 0, acer()).items[2].loc.y, places_y(3));
    }

    fn places_y(count: usize) -> f64 {
        arrange(count, 0, acer()).items[0].loc.y
    }

    #[test]
    fn pictures_keep_their_shape() {
        let item = Point::from((100., 200.));
        for (w, h) in [(1536., 864.), (300., 900.), (100., 50.)] {
            let place = picture(Size::from((w, h)), item);
            assert!((place.size.w / place.size.h - w / h).abs() < 1e-9);
            assert!(place.size.w <= PICTURE_WIDTH && place.size.h <= PICTURE_HEIGHT);
            assert!(Rectangle::new(item, item_size()).contains_rect(place));
        }
    }

    #[test]
    fn a_tile_is_only_ever_one_of_the_shells() {
        std::env::set_var("XDG_RUNTIME_DIR", "/run/user/1000");
        assert!(tile_file("org.porcelain.Files").is_some());
        for bad in ["", "..", "../../secret", "/etc/passwd", ".hidden"] {
            assert_eq!(tile_file(bad), None, "{bad}");
        }
    }
}
