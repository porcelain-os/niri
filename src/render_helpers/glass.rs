//! Porcelain: glass that stays fast with many windows open.
//!
//! Blurring what is behind a window is the most expensive thing the desktop draws, so this keeps
//! each window's blurred background and works out, before a frame is drawn, which of them are
//! still right:
//!
//! - A pane of glass is blurred again only when something behind it changed.
//! - A pane that is still right hides everything behind it, like a solid window would: the blurred
//!   picture already holds it. So a frame costs about the same however many windows are stacked.
//! - Never more than about a screenful is blurred in one frame. If more has changed, for example
//!   behind thirty stacked windows, the rest keeps its picture and follows in the next frames. A
//!   blurred picture a few hundredths of a second old can't be told apart; a stutter can.
//! - A pane is blurred together with what is just outside of it. A blur that ends at the window's
//!   edge makes too much of whatever happens to be right there: over a page of text, the edge would
//!   light up and go dark again with every line it passes.
//! - What is under a pane that is already glass gets no more color boost. Boosting it again with
//!   every layer is what turned stacked windows neon.
//!
//! [`Panes`] remembers this for one output. [`Panes::begin`] goes over the elements about to be
//! drawn on it; while the returned [`Frame`] lives, the glass elements look up what it decided.
//! Without it (screenshots, screencasts) every pane is blurred as Smithay's damage tracking asks.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::{
    Element, Id, RenderElementPresentationState, RenderElementStates,
};
use smithay::backend::renderer::gles::{ffi, GlesError, GlesFrame, GlesRenderer, GlesTexture};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{
    ContextId, Frame as _, FrameContext as _, Offscreen as _, Renderer as _, Texture as _,
};
use smithay::utils::user_data::UserDataMap;
use smithay::utils::{Buffer, Physical, Rectangle, Scale, Size, Transform};

use super::blur::BlurOptions;
use super::shaders::Shaders;

type Rect = Rectangle<i32, Physical>;

/// More separate changes than this are treated as one that covers them all.
const MAX_RECTS: usize = 48;

/// The blurred background is this many times smaller than the window. It is so soft that the
/// difference can't be seen.
const SHRINK: i32 = 4;

/// One pane of glass on one output.
#[derive(Debug, Default)]
struct Pane {
    /// The blurred background.
    blurred: RefCell<Option<GlesTexture>>,
    /// Something behind it changed since it was blurred.
    stale: Cell<bool>,
    /// Whether it is blurred in this frame. Decided once per frame.
    live: Cell<bool>,
    /// For how many frames it has been stale.
    waiting: Cell<u32>,
    /// It waited, and now it's its turn.
    granted: Cell<bool>,
    /// Goes up whenever it is live, so that Smithay blurs it.
    commit: Cell<usize>,
    /// Where there is glass behind it already.
    glass_behind: RefCell<Vec<Rect>>,
}

/// Textures only needed while blurring, shared by all panes of one size.
#[derive(Debug)]
struct Scratch {
    /// What is behind the glass, at half the size.
    behind: GlesTexture,
    /// Ever smaller steps.
    steps: Vec<GlesTexture>,
    /// Whether it was used since the last frame.
    used: bool,
}

type ScratchPool = HashMap<(i32, i32), Scratch>;

/// An element as it was in the last frame.
#[derive(Debug)]
struct Seen {
    id: Id,
    commit: CommitCounter,
    geometry: Rect,
    src: Rectangle<f64, Buffer>,
    transform: Transform,
    alpha: f32,
    opaque: Vec<Rect>,
    /// The part of the geometry where something is drawn.
    visible: Rect,
}

/// What glass needs to remember between the frames of one output.
#[derive(Debug, Default)]
pub struct Panes {
    /// The renderer the textures belong to.
    context: Option<ContextId<GlesTexture>>,
    /// The last frame's elements, front to back.
    seen: Vec<Seen>,
    panes: HashMap<Id, Rc<Pane>>,
    scratch: ScratchPool,
}

#[derive(Default)]
struct Active {
    panes: HashMap<Id, Rc<Pane>>,
    scratch: ScratchPool,
}

thread_local! {
    /// The frame being drawn.
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
}

thread_local! {
    /// Whether [`Panes::begin`] is looking at the elements.
    static PLANNING: Cell<bool> = const { Cell::new(false) };
}

/// While true, glass elements say where they can be seen in their opaque regions: they cover more
/// than that, and an element has no other way to say it through whatever it is wrapped in.
pub fn is_planning() -> bool {
    PLANNING.get()
}

/// How far outside of the glass its blur looks, in logical pixels: about as far as it reaches.
pub fn margin(options: BlurOptions) -> f64 {
    let reach = f64::from(1 << options.passes.clamp(2, 8)) * options.offset * 1.6;
    // Whole pixels of the smaller pictures.
    (reach / 8.).ceil() * 8.
}

fn active_pane(id: &Id) -> Option<Rc<Pane>> {
    ACTIVE.with_borrow(|active| active.as_ref()?.panes.get(id).cloned())
}

/// Whether the glass `id` has to be blurred when it's next drawn.
pub fn is_live(id: &Id) -> bool {
    active_pane(id).is_none_or(|pane| pane.live.get())
}

/// Whether the glass `id` shows exactly what is behind it without being blurred again.
pub fn is_up_to_date(id: &Id) -> bool {
    active_pane(id).is_some_and(|pane| !pane.stale.get())
}

/// The commit counter of the glass `id`, given its own.
pub fn commit(id: &Id, own: CommitCounter) -> CommitCounter {
    active_pane(id).map_or(own, |pane| CommitCounter::from(pane.commit.get()))
}

/// Subtracts `others` from `rects`.
fn subtract(rects: &mut Vec<Rect>, others: &[Rect]) {
    if !rects.is_empty() && !others.is_empty() {
        let taken = std::mem::take(rects);
        *rects = Rectangle::subtract_rects_many_in_place(taken, others.iter().copied());
    }
}

/// Adds `rect` to `rects`, which may overlap.
fn add(rects: &mut Vec<Rect>, rect: Rect) {
    if rect.is_empty() || rects.iter().any(|r| r.contains_rect(rect)) {
        return;
    }
    rects.retain(|r| !rect.contains_rect(*r));
    rects.push(rect);
}

/// Finds each of `now`'s elements in `before`: its index there, and whether it kept its place in
/// the stack.
// Hashes of an Id never change.
#[allow(clippy::mutable_key_type)]
fn match_up(before: &[Seen], now: &[Seen]) -> Vec<Option<(usize, bool)>> {
    // Nearly always nothing was added, removed or raised.
    if before.len() == now.len() && before.iter().zip(now).all(|(a, b)| a.id == b.id) {
        return (0..now.len()).map(|i| Some((i, true))).collect();
    }

    let mut by_id: HashMap<&Id, Vec<usize>> = HashMap::with_capacity(before.len());
    for (i, seen) in before.iter().enumerate().rev() {
        by_id.entry(&seen.id).or_default().push(i);
    }
    let mut found: Vec<_> = now
        .iter()
        .map(|seen| {
            let i = by_id.get_mut(&seen.id)?.pop()?;
            Some((i, true))
        })
        .collect();

    // From the back, elements that kept their place are ever further to the front.
    let mut front = usize::MAX;
    for entry in found.iter_mut().rev().flatten() {
        if entry.0 < front {
            front = entry.0;
        } else {
            entry.1 = false;
        }
    }
    found
}

impl Panes {
    /// Decides which panes of glass among `elements` (front to back) have to be blurred.
    ///
    /// Call it right before drawing them on the output this belongs to, and keep the returned
    /// frame until they are drawn.
    #[allow(clippy::mutable_key_type)] // Hashes of an Id never change.
    pub fn begin<E: Element>(
        this: &Rc<RefCell<Self>>,
        renderer: &GlesRenderer,
        elements: &[E],
        size: Size<i32, Physical>,
        scale: Scale<f64>,
    ) -> Frame {
        let _span = tracy_client::span!("Panes::begin");

        let mut panes = this.borrow_mut();
        // Textures of another graphics card are of no use.
        let context = Some(renderer.context_id());
        if panes.context != context {
            *panes = Self {
                context,
                ..Default::default()
            };
        }
        let Panes {
            seen,
            panes: known,
            scratch,
            ..
        } = &mut *panes;

        PLANNING.set(true);
        let now: Vec<Seen> = elements
            .iter()
            .map(|elem| {
                let geometry = elem.geometry(scale);
                let is_glass = elem.is_framebuffer_effect();
                let regions = elem.opaque_regions(scale).into_iter();
                let mut opaque: Vec<Rect> = regions
                    .map(|mut rect| {
                        rect.loc += geometry.loc;
                        rect
                    })
                    .filter(|rect| !rect.is_empty())
                    .collect();
                let visible = if is_glass {
                    let visible = opaque.drain(..).reduce(|a, b| a.merge(b));
                    visible.unwrap_or_default()
                } else {
                    geometry
                };
                Seen {
                    id: elem.id().clone(),
                    commit: elem.current_commit(),
                    geometry,
                    src: elem.src(),
                    transform: elem.transform(),
                    alpha: elem.alpha(),
                    opaque,
                    visible,
                }
            })
            .collect();
        PLANNING.set(false);

        let found = match_up(seen, &now);
        // What was in the last frame and is gone or elsewhere in the stack, front to back.
        let mut stayed = vec![false; seen.len()];
        for (i, kept) in found.iter().flatten() {
            stayed[*i] = *kept;
        }
        let mut gone: Vec<usize> = (0..seen.len()).filter(|i| !stayed[*i]).collect();

        // Glass that can't be seen at all doesn't have to be blurred.
        let output = Rectangle::from_size(size);
        let mut hidden = vec![false; elements.len()];
        let mut solid: Vec<Rect> = Vec::new();
        for (i, elem) in elements.iter().enumerate() {
            if elem.is_framebuffer_effect() {
                let mut visible = Vec::from_iter(now[i].visible.intersection(output));
                subtract(&mut visible, &solid);
                hidden[i] = visible.is_empty();
            }
            solid.extend_from_slice(&now[i].opaque);
        }

        // How much can still be blurred in this frame. Whoever waited the longest goes first.
        let pixels = |rect: Rect| i64::from(rect.size.w) * i64::from(rect.size.h);
        let mut budget = pixels(output);
        let mut queue: Vec<_> = (0..elements.len())
            .rev()
            .filter(|i| !hidden[*i])
            .filter_map(|i| Some((known.get(&now[i].id)?, pixels(now[i].geometry))))
            .filter(|(pane, _)| pane.waiting.get() > 0)
            .collect();
        queue.sort_by_key(|(pane, _)| std::cmp::Reverse(pane.waiting.get()));
        for (pane, pixels) in queue {
            pane.granted.set(budget > 0);
            if budget > 0 {
                budget -= pixels;
            }
        }
        let mut waiting = false;

        // From back to front, what changed so far and where there is glass so far.
        let mut changed: Vec<Rect> = Vec::new();
        let mut glass: Vec<Rect> = Vec::new();
        let mut ids: HashSet<&Id> = HashSet::new();
        for (i, elem) in elements.iter().enumerate().rev() {
            let this = &now[i];
            let before = found[i].and_then(|(j, kept)| kept.then_some((j, &seen[j])));

            if let Some((j, _)) = before {
                while let Some(k) = gone.last().copied().filter(|k| *k > j) {
                    gone.pop();
                    add(&mut changed, seen[k].visible);
                }
            }

            let moved = before.is_none_or(|(_, before)| {
                before.geometry != this.geometry
                    || before.src != this.src
                    || before.transform != this.transform
            });
            let redrawn = before.is_none_or(|(_, before)| before.commit != this.commit);
            let faded = before.is_none_or(|(_, before)| before.alpha != this.alpha);

            if elem.is_framebuffer_effect() {
                let pane = known.entry(this.id.clone()).or_default();
                // The same glass drawn twice can't keep one picture for both.
                let twice = !ids.insert(&this.id);
                // Its picture is of another place, or there is none.
                let useless = twice || moved || redrawn || pane.blurred.borrow().is_none();
                if useless || changed.iter().any(|rect| rect.overlaps(this.geometry)) {
                    pane.stale.set(true);
                }

                let granted = pane.granted.take();
                let live = pane.stale.get() && !hidden[i] && (useless || granted || budget > 0);
                if live && !granted {
                    budget -= pixels(this.geometry);
                }
                if pane.stale.get() && !live && !hidden[i] {
                    waiting = true;
                    pane.waiting.set(pane.waiting.get() + 1);
                } else {
                    pane.waiting.set(0);
                }
                pane.live.set(live);
                if live {
                    pane.commit.set(pane.commit.get().wrapping_add(1));
                    let behind = glass.iter().filter_map(|r| r.intersection(this.geometry));
                    *pane.glass_behind.borrow_mut() = behind.collect();
                }
                if live || faded {
                    if let Some((_, before)) = before {
                        add(&mut changed, before.visible);
                    }
                    add(&mut changed, this.visible);
                }
                add(&mut glass, this.visible);
            } else {
                // What a solid surface covers can't be seen through the glass above it.
                subtract(&mut changed, &this.opaque);
                subtract(&mut glass, &this.opaque);

                if moved || faded {
                    if let Some((_, before)) = before {
                        add(&mut changed, before.geometry);
                    }
                    add(&mut changed, this.geometry);
                } else if redrawn {
                    let since = before.map(|(_, before)| before.commit);
                    for mut rect in elem.damage_since(scale, since) {
                        rect.loc += this.geometry.loc;
                        add(&mut changed, rect);
                    }
                }
            }

            if changed.len() > MAX_RECTS {
                let all = changed.drain(..).reduce(|a, b| a.merge(b));
                changed.extend(all);
            }
        }

        known.retain(|id, _| ids.contains(id));
        drop(ids);
        *seen = now;

        scratch.retain(|_, scratch| std::mem::take(&mut scratch.used));
        ACTIVE.set(Some(Active {
            panes: std::mem::take(known),
            scratch: std::mem::take(scratch),
        }));

        Frame {
            panes: Rc::clone(this),
            size,
            waiting,
        }
    }
}

/// Lives while a frame is drawn. See [`Panes::begin`].
#[must_use]
pub struct Frame {
    panes: Rc<RefCell<Panes>>,
    size: Size<i32, Physical>,
    waiting: bool,
}

impl Frame {
    /// Whether another frame is needed to blur what this one leaves out.
    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// Marks what can be seen through glass as visible.
    ///
    /// Glass that is still right hides what is behind it from the renderer, but the person sees
    /// it, blurred: an app there must keep drawing, so that a video behind glass keeps playing.
    pub fn reveal(&self, states: &mut RenderElementStates) {
        let hidden = |state: RenderElementPresentationState| {
            matches!(state, RenderElementPresentationState::Skipped)
        };
        if !states
            .states
            .values()
            .any(|state| hidden(state.presentation_state))
        {
            return;
        }

        let output = Rectangle::from_size(self.size);
        let mut opaque: Vec<Rect> = Vec::new();
        for seen in &self.panes.borrow().seen {
            if let Some(state) = states.states.get_mut(&seen.id) {
                if hidden(state.presentation_state) {
                    let mut visible = Vec::from_iter(seen.visible.intersection(output));
                    subtract(&mut visible, &opaque);
                    let area = visible.iter().map(|r| (r.size.w * r.size.h) as usize).sum();
                    if area > 0 {
                        state.visible_area = area;
                        state.presentation_state =
                            RenderElementPresentationState::Rendering { reason: None };
                    }
                }
            }
            opaque.extend_from_slice(&seen.opaque);
        }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        if let Some(active) = ACTIVE.take() {
            let mut panes = self.panes.borrow_mut();
            panes.panes = active.panes;
            panes.scratch = active.scratch;
        }
    }
}

/// Used for glass outside of a [`Frame`], in Smithay's per-element cache.
#[derive(Debug, Default)]
struct Loose {
    blurred: Option<GlesTexture>,
    scratch: Option<Scratch>,
}

/// The blurred background of the glass `id`.
pub fn blurred(id: &Id, cache: Option<&UserDataMap>) -> Option<GlesTexture> {
    if let Some(pane) = active_pane(id) {
        return pane.blurred.borrow().clone();
    }
    let loose = cache?.get::<RefCell<Loose>>()?;
    let texture = loose.borrow().blurred.clone();
    texture
}

/// Blurs what is drawn so far within `area` (in output coordinates, not reaching outside), for the
/// glass `id`.
///
/// `size` is how big that is unzoomed, in the framebuffer's orientation.
pub fn blur_behind(
    frame: &mut GlesFrame<'_, '_>,
    id: &Id,
    cache: &UserDataMap,
    area: Rect,
    size: Size<i32, Buffer>,
    options: BlurOptions,
    saturation: f32,
) -> Result<(), GlesError> {
    let Some(program) = Shaders::get_from_frame(frame).blur.clone() else {
        return Ok(());
    };

    let transform = frame.transformation();
    let output = frame.output_size();
    let to_buffer = |rect: Rect| transform.transform_rect_in(rect, &output);
    let from = to_buffer(area);

    let pane = active_pane(id);
    let loose = pane
        .is_none()
        .then(|| cache.get_or_insert::<RefCell<Loose>, _>(RefCell::default));

    // Take the textures that are still the right size.
    let key = (size.w, size.h);
    let mut blurred = match (&pane, loose) {
        (Some(pane), _) => pane.blurred.take(),
        (None, Some(loose)) => loose.borrow_mut().blurred.take(),
        (None, None) => None,
    };
    let mut scratch = match loose {
        Some(loose) => loose.borrow_mut().scratch.take(),
        None => {
            ACTIVE.with_borrow_mut(|active| active.as_mut().and_then(|a| a.scratch.remove(&key)))
        }
    };

    let shrunk =
        |by: i32| Size::<i32, Buffer>::from((i32::max(1, size.w / by), i32::max(1, size.h / by)));
    let steps = usize::from(options.passes.clamp(2, 8)) - 2;

    {
        let mut guard = frame.renderer();
        let renderer = guard.as_mut();
        blurred = blurred.filter(|t| t.size() == shrunk(SHRINK));
        scratch =
            scratch.filter(|s| s.behind.size() == shrunk(SHRINK / 2) && s.steps.len() == steps);

        if blurred.is_none() {
            blurred = Some(renderer.create_buffer(Fourcc::Abgr8888, shrunk(SHRINK))?);
        }
        if scratch.is_none() {
            let behind = renderer.create_buffer(Fourcc::Abgr8888, shrunk(SHRINK / 2))?;
            let steps = (1..=steps)
                .map(|i| renderer.create_buffer(Fourcc::Abgr8888, shrunk(SHRINK << i)))
                .collect::<Result<_, _>>()?;
            scratch = Some(Scratch {
                behind,
                steps,
                used: true,
            });
        }
    }
    let (Some(blurred), Some(mut scratch)) = (blurred, scratch) else {
        return Ok(());
    };
    scratch.used = true;

    // Copy at half the size. This has to happen with the frame's framebuffer still bound.
    let half = scratch.behind.size();
    let texture = scratch.behind.tex_id();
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
            texture,
            0,
        );
        gl.BlitFramebuffer(
            from.loc.x,
            from.loc.y,
            from.loc.x + from.size.w,
            from.loc.y + from.size.h,
            0,
            0,
            half.w,
            half.h,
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

    // Where there is glass already, in the blurred picture's pixels.
    let small = blurred.size();
    let calm: Vec<Rectangle<i32, Buffer>> = pane
        .iter()
        .flat_map(|pane| pane.glass_behind.borrow().clone())
        .filter_map(|rect| rect.intersection(area))
        .map(|rect| {
            let rect = to_buffer(rect);
            let x =
                |x: i32| f64::from(x - from.loc.x) * f64::from(small.w) / f64::from(from.size.w);
            let y =
                |y: i32| f64::from(y - from.loc.y) * f64::from(small.h) / f64::from(from.size.h);
            Rectangle::from_extremities(
                (x(rect.loc.x).round() as i32, y(rect.loc.y).round() as i32),
                (
                    x(rect.loc.x + rect.size.w).round() as i32,
                    y(rect.loc.y + rect.size.h).round() as i32,
                ),
            )
        })
        .collect();

    {
        let mut guard = frame.renderer();
        program.blur_glass(
            guard.as_mut(),
            &scratch.behind,
            std::iter::once(&blurred).chain(&scratch.steps),
            options.offset as f32,
            saturation,
            &calm,
        )?;
    }

    #[cfg(test)]
    tests::BLURRED.with(|c| {
        let (n, px) = c.get();
        c.set((n + 1, px + (from.size.w * from.size.h) as usize));
    });

    match (pane, loose) {
        (Some(pane), _) => {
            pane.blurred.replace(Some(blurred));
            pane.stale.set(false);
            ACTIVE.with_borrow_mut(|active| {
                if let Some(active) = active {
                    active.scratch.insert(key, scratch);
                }
            });
        }
        (None, Some(loose)) => {
            let mut loose = loose.borrow_mut();
            loose.blurred = Some(blurred);
            loose.scratch = Some(scratch);
        }
        (None, None) => (),
    }
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    thread_local! {
        /// (panes blurred, pixels behind them) since the last reset.
        pub static BLURRED: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    }

    fn seen(ids: &[&Id]) -> Vec<Seen> {
        ids.iter()
            .map(|id| Seen {
                id: (*id).clone(),
                commit: CommitCounter::default(),
                geometry: Rectangle::default(),
                src: Rectangle::default(),
                transform: Transform::Normal,
                alpha: 1.,
                opaque: Vec::new(),
                visible: Rectangle::default(),
            })
            .collect()
    }

    #[test]
    fn raising_a_window_moves_only_that_window() {
        let ids: Vec<Id> = (0..5).map(|_| Id::new()).collect();
        let [a, b, c, d, new] = &ids[..] else {
            unreachable!()
        };
        let before = seen(&[a, b, c, d]);

        let found = match_up(&before, &seen(&[a, b, c, d]));
        assert!(found.iter().all(|x| x.unwrap().1));

        // The one at the back comes to the front.
        let found = match_up(&before, &seen(&[d, a, b, c]));
        let kept: Vec<_> = found.iter().map(|x| x.unwrap()).collect();
        assert_eq!(kept, [(3, false), (0, true), (1, true), (2, true)]);

        // One closes, another opens.
        let found = match_up(&before, &seen(&[new, a, c, d]));
        assert_eq!(
            found,
            [None, Some((0, true)), Some((2, true)), Some((3, true))]
        );
    }
}
