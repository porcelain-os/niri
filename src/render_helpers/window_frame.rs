//! Porcelain: a window's soft shadow and the light along its edge, so that one window stands out
//! from the next, whatever is behind them.

use std::collections::HashMap;
use std::rc::Rc;

use niri_config::porcelain::theme::{self, glass, window};
use niri_config::CornerRadius;
use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement, UnderlyingStorage};
use smithay::backend::renderer::gles::{GlesError, GlesFrame, GlesRenderer, Uniform};
use smithay::backend::renderer::utils::{CommitCounter, DamageSet, OpaqueRegions};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer, Logical, Physical, Point, Rectangle, Scale, Size, Transform};

use super::shader_element::ShaderRenderElement;
use super::shaders::ProgramType;
use crate::backend::tty::{TtyFrame, TtyRenderer, TtyRendererError};
use crate::render_helpers::renderer::AsGlesFrame as _;
use crate::utils::round_logical_in_physical_max1;

/// How far outside the window something is drawn, in whole pixels of the display.
///
/// With half a pixel left over, as at a scale of 1.25, the frame would be rounded to either side of
/// the window's own edge as it moves, and the edge light would flicker.
fn margin(scale: f64) -> f64 {
    ((window::SHADOW_REACH + window::SHADOW_DROP) * scale).ceil() / scale
}

/// Whole pixels, so that the edge light is a crisp line.
fn edge_width(scale: f64) -> f64 {
    round_logical_in_physical_max1(scale, glass::EDGE_WIDTH)
}

/// A window in front, whose glass shows no shadow of what is behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    pub area: Rectangle<f64, Logical>,
    pub radius: CornerRadius,
    /// How much of the shadow it takes away, 0 to 1: less while it opens.
    pub amount: f32,
}

impl Cover {
    /// Its shape in rows of whole pixels, within `size` pixels for an area as large as `whole`.
    fn rows(
        &self,
        whole: Size<f64, Logical>,
        size: Size<i32, Physical>,
    ) -> Vec<Rectangle<i32, Physical>> {
        let zoom = f64::from(size.w) / whole.w;
        let pixel = |x: f64| (x * zoom).round() as i32;
        let area = Rectangle::from_extremities(
            (pixel(self.area.loc.x), pixel(self.area.loc.y)),
            (
                pixel(self.area.loc.x + self.area.size.w),
                pixel(self.area.loc.y + self.area.size.h),
            ),
        );
        // How far a round corner is from the window's side, `row` rows from its top or bottom.
        let inset = |radius: f32, row: i32| {
            let radius = f64::from(radius) * zoom;
            let up = radius - f64::from(row) - 0.5;
            let across = f64::max(0., radius * radius - up * up).sqrt();
            if up > 0. {
                (radius - across).round() as i32
            } else {
                0
            }
        };
        let r = self.radius;
        let largest = f32::max(
            f32::max(r.top_left, r.top_right),
            f32::max(r.bottom_left, r.bottom_right),
        );
        let corner = i32::min((f64::from(largest) * zoom).ceil() as i32, area.size.h / 2);

        let mut rows: Vec<Rectangle<i32, Physical>> = Vec::new();
        let mut row = |y: i32, height: i32, left: i32, right: i32| {
            let loc = area.loc + Point::from((left, y));
            let size = Size::from((area.size.w - left - right, height));
            if size.w <= 0 || size.h <= 0 {
                return;
            }
            // Rows that are alike make one.
            match rows.last_mut() {
                Some(last)
                    if last.loc.x == loc.x
                        && last.size.w == size.w
                        && last.loc.y + last.size.h == loc.y =>
                {
                    last.size.h += size.h;
                }
                _ => rows.push(Rectangle::new(loc, size)),
            }
        };
        for y in 0..corner {
            row(y, 1, inset(r.top_left, y), inset(r.top_right, y));
        }
        row(corner, area.size.h - 2 * corner, 0, 0);
        for y in (0..corner).rev() {
            let (left, right) = (inset(r.bottom_left, y), inset(r.bottom_right, y));
            row(area.size.h - 1 - y, 1, left, right);
        }
        rows
    }
}

/// The shadow and edge light of one window.
#[derive(Debug)]
pub struct WindowFrame {
    shader: ShaderRenderElement,
    params: Option<Params>,
    /// Relative to the window.
    covers: Rc<[Cover]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Params {
    size: Size<f64, Logical>,
    radius: CornerRadius,
    scale: f64,
    dark_mode: bool,
    shadow: f64,
    alpha: f32,
}

#[derive(Debug, Clone)]
pub struct WindowFrameRenderElement {
    shader: ShaderRenderElement,
    /// The window's middle, where nothing is drawn, as fractions of the whole area.
    hollow: [Rectangle<f64, Buffer>; 2],
    /// Relative to the whole area, which is this large.
    covers: Vec<Cover>,
    size: Size<f64, Logical>,
}

impl WindowFrame {
    pub fn new() -> Self {
        Self {
            shader: ShaderRenderElement::empty(ProgramType::WindowFrame, Kind::Unspecified),
            params: None,
            covers: Rc::new([]),
        }
    }

    /// The windows in front of this one, relative to it. The shadow only changes where one of them
    /// moved, opened or went away, and all of that is drawn again anyway.
    pub fn set_covers(&mut self, covers: Vec<Cover>) {
        if *self.covers != *covers {
            self.covers = covers.into();
        }
    }

    /// The window's corners.
    pub fn radius(&self) -> CornerRadius {
        self.params
            .map_or_else(Default::default, |params| params.radius)
    }

    /// `shadow` is how strong the shadow is, 0 to 1.
    pub fn update(
        &mut self,
        size: Size<f64, Logical>,
        radius: CornerRadius,
        scale: f64,
        dark_mode: bool,
        shadow: f64,
        alpha: f32,
    ) {
        // The window ends on a whole pixel, too.
        let size = size.to_physical_precise_round(scale).to_logical(scale);
        let params = Params {
            size,
            radius: radius.fit_to(size.w as f32, size.h as f32),
            scale,
            dark_mode,
            shadow,
            alpha,
        };
        if self.params == Some(params) {
            return;
        }
        self.params = Some(params);

        let colors = if dark_mode {
            &theme::DARK
        } else {
            &theme::LIGHT
        };
        let angle = (glass::EDGE_ANGLE as f64).to_radians();
        let direction = [angle.sin() as f32, -angle.cos() as f32];
        let margin = margin(scale);
        let area = size + Size::from((margin, margin)).upscale(2.);
        self.shader.update(
            area,
            None,
            scale as f32,
            alpha,
            Rc::new([
                Uniform::new("window_loc", [margin as f32; 2]),
                Uniform::new("window_size", [size.w as f32, size.h as f32]),
                Uniform::new("corner_radius", <[f32; 4]>::from(params.radius)),
                Uniform::new(
                    "shadow_color",
                    colors.window_shadow.fade(shadow as f32).premultiplied(),
                ),
                Uniform::new(
                    "shadow_shape",
                    [window::SHADOW_REACH as f32, window::SHADOW_DROP as f32],
                ),
                Uniform::new(
                    "edge_strength",
                    [colors.edge_start.a, colors.edge_middle.a, colors.edge_end.a],
                ),
                Uniform::new("edge_width", edge_width(scale) as f32),
                Uniform::new("edge_direction", direction),
                Uniform::new("edge_middle", glass::EDGE_MIDDLE as f32),
            ]),
            HashMap::new(),
        );
    }

    pub fn update_shaders(&mut self) {
        self.shader.damage_all();
    }

    /// The element for a window at `location`.
    pub fn render(&self, location: Point<f64, Logical>) -> Option<WindowFrameRenderElement> {
        let params = self.params.filter(|params| params.alpha > 0.)?;

        let r = params.radius;
        let radius = f64::from(f32::max(
            f32::max(r.top_left, r.top_right),
            f32::max(r.bottom_left, r.bottom_right),
        ));
        // A pixel more than the edge light, for its soft side.
        let edge = edge_width(params.scale) + 1. / params.scale;
        let margin = margin(params.scale);
        let area = params.size + Size::from((margin, margin)).upscale(2.);
        let hollow = [(edge, radius), (radius, edge)].map(|(x, y)| {
            let (w, h) = (params.size.w - x * 2., params.size.h - y * 2.);
            Rectangle::new(
                Point::from(((margin + x) / area.w, (margin + y) / area.h)),
                Size::from((f64::max(0., w / area.w), f64::max(0., h / area.h))),
            )
        });

        let location = location - Point::from((margin, margin));
        Some(WindowFrameRenderElement {
            shader: self.shader.clone().with_location(location),
            hollow,
            covers: self
                .covers
                .iter()
                .map(|cover| {
                    let mut cover = *cover;
                    cover.area.loc += Point::from((margin, margin));
                    cover
                })
                .collect(),
            size: area,
        })
    }
}

impl Default for WindowFrame {
    fn default() -> Self {
        Self::new()
    }
}

impl Element for WindowFrameRenderElement {
    fn id(&self) -> &Id {
        self.shader.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.shader.current_commit()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.shader.geometry(scale)
    }

    fn transform(&self) -> Transform {
        self.shader.transform()
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        self.shader.src()
    }

    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        self.shader.damage_since(scale, commit)
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        self.shader.opaque_regions(scale)
    }

    fn alpha(&self) -> f32 {
        self.shader.alpha()
    }

    fn kind(&self) -> Kind {
        self.shader.kind()
    }
}

impl RenderElement<GlesRenderer> for WindowFrameRenderElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        // Leave out the window's middle: it is most of the area, and there is nothing to draw.
        let scale_x = f64::from(dst.size.w) / src.size.w;
        let scale_y = f64::from(dst.size.h) / src.size.h;
        let hollow = self.hollow.map(|rect| {
            let x = |x: f64| (x - src.loc.x) * scale_x;
            let y = |y: f64| (y - src.loc.y) * scale_y;
            let start = (x(rect.loc.x).ceil() as i32, y(rect.loc.y).ceil() as i32);
            let end = (
                x(rect.loc.x + rect.size.w).floor() as i32,
                y(rect.loc.y + rect.size.h).floor() as i32,
            );
            let size = (i32::max(0, end.0 - start.0), i32::max(0, end.1 - start.1));
            Rectangle::new(start.into(), size.into())
        });
        let mut damage = Rectangle::subtract_rects_many(damage.iter().copied(), hollow);

        // Only part of it shows through the glass of a window that is still opening.
        for cover in &self.covers {
            let rows = cover.rows(self.size, dst.size);
            if cover.amount < 1. {
                let behind: Vec<_> = damage
                    .iter()
                    .flat_map(|rect| rows.iter().filter_map(|row| rect.intersection(*row)))
                    .collect();
                if !behind.is_empty() {
                    let alpha = self.shader.alpha() * (1. - cover.amount);
                    let shader = self.shader.clone().with_alpha(alpha);
                    RenderElement::<GlesRenderer>::draw(
                        &shader,
                        frame,
                        src,
                        dst,
                        &behind,
                        &[],
                        cache,
                    )?;
                }
            }
            damage = Rectangle::subtract_rects_many(damage, rows);
        }
        if damage.is_empty() {
            return Ok(());
        }

        RenderElement::<GlesRenderer>::draw(
            &self.shader,
            frame,
            src,
            dst,
            &damage,
            opaque_regions,
            cache,
        )
    }

    fn underlying_storage(&self, renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        self.shader.underlying_storage(renderer)
    }
}

impl<'render> RenderElement<TtyRenderer<'render>> for WindowFrameRenderElement {
    fn draw(
        &self,
        frame: &mut TtyFrame<'_, '_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), TtyRendererError<'render>> {
        let frame = frame.as_gles_frame();
        RenderElement::<GlesRenderer>::draw(self, frame, src, dst, damage, opaque_regions, cache)?;
        Ok(())
    }

    fn underlying_storage(
        &self,
        renderer: &mut TtyRenderer<'render>,
    ) -> Option<UnderlyingStorage<'_>> {
        self.shader.underlying_storage(renderer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cover_has_the_shape_of_its_window() {
        let cover = Cover {
            area: Rectangle::new(Point::from((10., 20.)), Size::from((100., 60.))),
            radius: CornerRadius::from(16.),
            amount: 1.,
        };
        let rows = cover.rows(Size::from((200., 200.)), Size::from((250, 250)));
        // Together they are as large as the round shape, and none lies over another.
        let all: i32 = rows.iter().map(|row| row.size.w * row.size.h).sum();
        let round = 125. * 75. - (4. - std::f64::consts::PI) * 20. * 20.;
        assert!((f64::from(all) - round).abs() < 20., "{all} of {round}");
        for (i, row) in rows.iter().enumerate() {
            assert!(rows[..i].iter().all(|other| !other.overlaps(*row)));
        }
        assert!(rows.len() < 30, "{}", rows.len());
        let first = rows[0];
        assert!(first.loc.y == 25 && first.loc.x > 20 && first.size.w < 115);
    }
}
