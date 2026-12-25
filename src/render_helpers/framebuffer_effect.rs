use std::cell::RefCell;

use glam::{Mat3, Vec2};
use niri_config::CornerRadius;
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::{Element, Id, RenderElement};
use smithay::backend::renderer::gles::{
    ffi, GlesError, GlesFrame, GlesRenderer, GlesTexture, Uniform,
};
use smithay::backend::renderer::utils::{CommitCounter, OpaqueRegions};
use smithay::backend::renderer::{Frame as _, FrameContext, Offscreen, Texture as _};
use smithay::gpu_span_location;
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer, Logical, Physical, Point, Rectangle, Scale, Size, Transform};

use crate::backend::tty::{TtyFrame, TtyRenderer, TtyRendererError};
use crate::render_helpers::background_effect::RenderParams;
use crate::render_helpers::blur::BlurOptions;
use crate::render_helpers::glass;
use crate::render_helpers::renderer::AsGlesFrame as _;
use crate::render_helpers::shaders::{mat3_uniform, Shaders};
use crate::utils::region::TransformedRegion;

#[derive(Debug)]
pub struct FramebufferEffect {
    id: Id,
    commit: CommitCounter,
}

#[derive(Debug)]
pub struct FramebufferEffectElement {
    id: Id,
    commit: CommitCounter,
    /// What is blurred. Porcelain: more than what is `visible`, so that the blur knows what is
    /// just outside, too.
    geometry: Rectangle<f64, Logical>,
    /// Porcelain: the part of `geometry` that is drawn.
    visible: Rectangle<f64, Logical>,
    clip_geo: Rectangle<f64, Logical>,
    corner_radius: CornerRadius,
    subregion: Option<TransformedRegion>,
    scale: f32,
    blur_options: Option<BlurOptions>,
    noise: f32,
    saturation: f32,
    /// Porcelain: how the glass keeps text readable (see postprocess.frag).
    hold: [f32; 3],
    alpha: f32,
}

#[derive(Debug, Default)]
struct Inner {
    framebuffer: Option<GlesTexture>,
    intermediate: Option<GlesTexture>,
}

impl FramebufferEffect {
    pub fn new() -> Self {
        Self {
            id: Id::new(),
            commit: CommitCounter::default(),
        }
    }

    pub fn damage(&mut self) {
        self.commit.increment();
    }

    pub fn render(
        &self,
        ns: Option<usize>,
        params: RenderParams,
        blur_options: Option<BlurOptions>,
        noise: f32,
        saturation: f32,
        hold: [f32; 3],
    ) -> FramebufferEffectElement {
        let (clip_geo, corner_radius) = params
            .clip
            .unwrap_or((params.geometry, CornerRadius::default()));

        let visible = params.geometry;
        // Whole pixels, or the glass would be rounded away from the window's edge as it moves.
        let margin = blur_options.map_or(0., glass::margin);
        let margin = (margin * params.scale).ceil() / params.scale;
        let geometry = Rectangle::new(
            visible.loc - Point::from((margin, margin)),
            visible.size + Size::from((margin, margin)).upscale(2.),
        );

        let mut id = self.id.clone();
        if let Some(ns) = ns {
            id = id.namespaced(ns);
        }

        FramebufferEffectElement {
            id,
            commit: self.commit,
            geometry,
            visible,
            clip_geo,
            corner_radius,
            subregion: params.subregion,
            scale: params.scale as f32,
            blur_options,
            noise,
            saturation,
            hold,
            alpha: params.alpha,
        }
    }
}

impl FramebufferEffectElement {
    fn compute_uniforms(
        &self,
        crop: Rectangle<f64, Logical>,
        transform: Transform,
        clip_geo: Rectangle<f64, Logical>,
        corner_radius: CornerRadius,
    ) -> [Uniform<'static>; 8] {
        let offset = crop.loc - (clip_geo.loc - self.geometry.loc);
        let offset = Vec2::new(offset.x as f32, offset.y as f32);
        let crop_size = Vec2::new(crop.size.w as f32, crop.size.h as f32);
        let clip_size = Vec2::new(clip_geo.size.w as f32, clip_geo.size.h as f32);

        // Our v_coords are [0, 1] inside crop. We want them to be [0, 1] inside clip_geo.
        let input_to_clip_geo =
            Mat3::from_scale(crop_size / clip_size) * Mat3::from_translation(offset / crop_size);

        // Revert the effect of the texture transform.
        let transform_mat = Mat3::from_translation(Vec2::new(0.5, 0.5))
            * Mat3::from_cols_array(transform.matrix().as_ref())
            * Mat3::from_translation(Vec2::new(-0.5, -0.5));
        let input_to_clip_geo = input_to_clip_geo * transform_mat;

        let clip_geo_size = (clip_geo.size.w as f32, clip_geo.size.h as f32);

        [
            Uniform::new("niri_scale", self.scale),
            Uniform::new("geo_size", clip_geo_size),
            Uniform::new("corner_radius", <[f32; 4]>::from(corner_radius)),
            mat3_uniform("input_to_geo", input_to_clip_geo),
            Uniform::new("noise", self.noise),
            // Porcelain: blurred glass got its color boost while it was blurred.
            Uniform::new(
                "saturation",
                if self.blur_options.is_some() {
                    1.
                } else {
                    self.saturation
                },
            ),
            Uniform::new("bg_color", [0f32, 0., 0., 0.]),
            Uniform::new("hold", self.hold),
        ]
    }
}

impl Element for FramebufferEffectElement {
    fn id(&self) -> &Id {
        &self.id
    }

    fn current_commit(&self) -> CommitCounter {
        glass::commit(&self.id, self.commit)
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        // We don't use src for drawing but we can use it to figure out how we were cropped.
        let size = self.geometry.size.to_buffer(1., Transform::Normal);
        Rectangle::from_size(size)
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geometry.to_physical_precise_round(scale)
    }

    fn alpha(&self) -> f32 {
        self.alpha
    }

    // Porcelain: glass that is still right is drawn from its own picture, and hides everything
    // behind it. See glass.rs.
    fn is_framebuffer_effect(&self) -> bool {
        glass::is_live(&self.id)
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        if glass::is_planning() {
            let mut rect = self.visible;
            rect.loc -= self.geometry.loc;
            return std::iter::once(rect.to_physical_precise_round(scale)).collect();
        }

        if !glass::is_up_to_date(&self.id) || self.alpha < 1. || self.subregion.is_some() {
            return OpaqueRegions::default();
        }

        // Everything but the squares at the rounded corners.
        let clip = self.clip_geo;
        let r = self.corner_radius;
        let r = f64::from(f32::max(
            f32::max(r.top_left, r.top_right),
            f32::max(r.bottom_left, r.bottom_right),
        ));
        let r = r.min(clip.size.w / 2.).min(clip.size.h / 2.);
        let strip = |x: f64, y: f64| {
            let mut rect = clip;
            rect.loc += Point::from((x, y));
            rect.size -= Size::from((x, y)).upscale(2.);
            let mut rect = rect.intersection(self.visible)?;
            rect.loc -= self.geometry.loc;
            // Rounded inwards. A strip thinner than a pixel, like in a pill, leaves nothing.
            let rect = rect.to_physical(scale);
            let from: Point<i32, Physical> = rect.loc.to_i32_ceil();
            let to: Point<i32, Physical> = (rect.loc + rect.size).to_i32_floor();
            (from.x < to.x && from.y < to.y).then(|| Rectangle::from_extremities(from, to))
        };
        let tall = strip(r, 0.);
        let wide = strip(0., r);
        let sides = wide.into_iter().flat_map(|wide| wide.subtract_rects(tall));
        tall.into_iter().chain(sides).collect()
    }
}

impl RenderElement<GlesRenderer> for FramebufferEffectElement {
    fn capture_framebuffer(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), GlesError> {
        let _span = tracy_client::span!("FramebufferEffectElement::capture_framebuffer");
        let location = gpu_span_location!("FramebufferEffectElement::capture_framebuffer");
        frame.with_gpu_span(location, |frame| {
            let output_rect = Rectangle::from_size(frame.output_size());
            let transform = frame.transformation();

            // We want clamp-to-edge behavior for out-of-bounds pixels. However, glBlitFramebuffer
            // seems to skip out-of-bounds pixels, even though my reading of the docs suggests
            // otherwise (we use GL_LINEAR filter). So, clamp dst to the framebuffer bounds
            // ourselves.
            let clamped_dst = match dst.intersection(output_rect) {
                Some(clamped) => clamped,
                None => return Ok(()),
            };
            let clamp_scale = clamped_dst.size.to_f64() / dst.size.to_f64();

            let dst = transform.transform_rect_in(clamped_dst, &output_rect.size);

            // Compute size from our geometry and scale.
            //
            // The "correct" size is always dst.size since that's the pixel region we're actually
            // blitting. However, using dst.size causes two undesirable things when zooming out for
            // the overview:
            // 1. dst.size shrinks every frame, causing a texture realloaction for every fb effect
            //    element every frame.
            // 2. The underlying blur visually expands. This is technically correct, since the
            //    underlying contents shrink, but it's not what you visually expect: you expect the
            //    blur to also shrink as the windows zoom out, to give the zooming out effect.
            //
            // Using size computed from geometry and scale solves both of those problems (even
            // though there's a bit of a cost in that zoomed-out elements still blur the entire
            // unzoomed texture size, and even though the blur ends up slightly wrong as there's two
            // layers of texture resampling, up and back down).
            //
            // Here we use src.size rather than geometry directly because src takes into account
            // cropping.
            let size = src
                .size
                .to_logical(1., Transform::Normal)
                .upscale(clamp_scale)
                .to_physical_precise_round(self.scale);
            let size = transform.transform_size(size);

            let size = size.to_logical(1).to_buffer(1, Transform::Normal);

            // Porcelain: blurred glass has a faster way of its own.
            if let Some(options) = self.blur_options {
                return glass::blur_behind(
                    frame,
                    &self.id,
                    cache,
                    clamped_dst,
                    size,
                    options,
                    self.saturation,
                );
            }

            let mut guard = frame.renderer();

            let inner = cache.get_or_insert::<RefCell<Inner>, _>(RefCell::default);
            let mut inner = inner.borrow_mut();
            let inner = &mut *inner;

            inner.intermediate = None;

            // Recreate framebuffer if needed.
            if inner
                .framebuffer
                .as_ref()
                .is_some_and(|fb| fb.size() != size)
            {
                inner.framebuffer = None;
            }
            let framebuffer = if let Some(fb) = &inner.framebuffer {
                fb
            } else {
                trace!("creating framebuffer texture sized {} × {}", size.w, size.h);
                let renderer = guard.as_mut();
                let texture = renderer.create_buffer(Fourcc::Abgr8888, size)?;
                inner.framebuffer.insert(texture)
            };

            // We can't use renderer.with_context() as that will reset the GlesFrame binding that we
            // want to blit from.
            drop(guard);

            // Blit the framebuffer contents.
            frame.with_context(|gl| unsafe {
                while gl.GetError() != ffi::NO_ERROR {}

                let mut current_fbo = 0i32;
                gl.GetIntegerv(ffi::DRAW_FRAMEBUFFER_BINDING, &mut current_fbo as *mut _);

                // BlitFramebuffer is affected by the scissor test, we don't want that.
                gl.Disable(ffi::SCISSOR_TEST);

                let mut fbo = 0;
                gl.GenFramebuffers(1, &mut fbo as *mut _);
                gl.BindFramebuffer(ffi::DRAW_FRAMEBUFFER, fbo);

                gl.FramebufferTexture2D(
                    ffi::DRAW_FRAMEBUFFER,
                    ffi::COLOR_ATTACHMENT0,
                    ffi::TEXTURE_2D,
                    framebuffer.tex_id(),
                    0,
                );

                gl.BlitFramebuffer(
                    dst.loc.x,
                    dst.loc.y,
                    dst.loc.x + dst.size.w,
                    dst.loc.y + dst.size.h,
                    0,
                    0,
                    size.w,
                    size.h,
                    ffi::COLOR_BUFFER_BIT,
                    ffi::LINEAR,
                );

                // Restore state set by GlesFrame that we just modified.
                gl.BindFramebuffer(ffi::DRAW_FRAMEBUFFER, current_fbo as u32);
                gl.Enable(ffi::SCISSOR_TEST);

                gl.DeleteFramebuffers(1, &mut fbo as *mut _);

                if gl.GetError() != ffi::NO_ERROR {
                    Err(GlesError::BlitError)
                } else {
                    Ok(())
                }
            })??;

            inner.intermediate = Some(framebuffer.clone());
            Ok(())
        })
    }

    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        // Porcelain: blurred glass has its picture elsewhere.
        let texture = if self.blur_options.is_some() {
            glass::blurred(&self.id, cache)
        } else {
            cache
                .and_then(|cache| cache.get::<RefCell<Inner>>())
                .and_then(|inner| inner.borrow().intermediate.clone())
        };
        let Some(texture) = &texture else {
            return Ok(());
        };

        // Clamp the same way as in capture_framebuffer().
        let output_rect = Rectangle::from_size(frame.output_size());
        let clamped_dst = match dst.intersection(output_rect) {
            Some(clamped) => clamped,
            None => return Ok(()),
        };
        let clamp_offset = clamped_dst.loc - dst.loc;

        // Adjust src proportionally to the dst clamping.
        let src_loc = src.loc.to_logical(1., Transform::Normal, &src.size);
        let dst_to_src = src.size / dst.size.to_f64();
        let crop = Rectangle::new(
            src_loc + clamp_offset.to_f64().upscale(dst_to_src).to_logical(1.),
            clamped_dst.size.to_f64().upscale(dst_to_src).to_logical(1.),
        );

        // Convert to subregion coordinates.
        let mut subregion_crop = src.to_logical(1., Transform::Normal, &src.size);
        subregion_crop.loc += self.geometry.loc;

        // Porcelain: draw only the visible part of what was blurred.
        let visible = {
            let mut rect = self.visible;
            rect.loc -= subregion_crop.loc;
            let rect = rect.to_physical_precise_round(dst.size.to_f64() / subregion_crop.size);
            let damage = damage.iter().filter_map(|d| d.intersection(rect));
            damage.collect::<Vec<_>>()
        };
        let damage = &visible[..];

        // Porcelain: if the surface's region is made of rounded rects, draw each of them with
        // smooth corners. Otherwise, draw everything at once.
        let whole = (self.subregion.clone(), self.clip_geo, self.corner_radius);
        let parts = match &self.subregion {
            Some(subregion) => match &subregion.shapes {
                Some(shapes) => shapes
                    .iter()
                    .map(|shape| {
                        let (region, rect, radius) = subregion.only(*shape);
                        (Some(region), rect, CornerRadius::from(radius as f32))
                    })
                    .collect(),
                None => vec![whole],
            },
            None => vec![whole],
        };

        for (subregion, clip_geo, corner_radius) in parts {
            // Filter damage by subregion.
            let mut filtered = Vec::with_capacity(damage.len());
            if let Some(subregion) = &subregion {
                subregion.filter_damage(subregion_crop, dst, damage, &mut filtered);
            } else {
                filtered.extend(damage.iter());
            };

            // Adjust for clamped dst.
            if clamped_dst != dst {
                let r = Rectangle::new(clamp_offset, clamped_dst.size);
                filtered.retain_mut(|d| {
                    if let Some(mut crop) = d.intersection(r) {
                        crop.loc -= clamp_offset;
                        *d = crop;
                        true
                    } else {
                        false
                    }
                });
            }

            if filtered.is_empty() {
                continue;
            }

            let program = Shaders::get_from_frame(frame).postprocess_and_clip.clone();
            let uniforms = program.is_some().then(|| {
                self.compute_uniforms(crop, frame.transformation(), clip_geo, corner_radius)
            });
            let uniforms = uniforms.as_ref().map_or(&[][..], |x| &x[..]);

            frame.render_texture_from_to(
                texture,
                Rectangle::from_size(texture.size().to_f64()),
                clamped_dst,
                &filtered,
                &[],
                // The intermediate texture has the same transform as the frame.
                frame.transformation().invert(),
                self.alpha,
                program.as_ref(),
                uniforms,
            )?;
        }

        Ok(())
    }
}

impl<'render> RenderElement<TtyRenderer<'render>> for FramebufferEffectElement {
    fn capture_framebuffer(
        &self,
        frame: &mut TtyFrame<'_, '_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), TtyRendererError<'render>> {
        let gles_frame = frame.as_gles_frame();
        RenderElement::<GlesRenderer>::capture_framebuffer(&self, gles_frame, src, dst, cache)?;
        Ok(())
    }

    fn draw(
        &self,
        frame: &mut TtyFrame<'_, '_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), TtyRendererError<'render>> {
        let gles_frame = frame.as_gles_frame();
        RenderElement::<GlesRenderer>::draw(
            &self,
            gles_frame,
            src,
            dst,
            damage,
            opaque_regions,
            cache,
        )?;
        Ok(())
    }
}
