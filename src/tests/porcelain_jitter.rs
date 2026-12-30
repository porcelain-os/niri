//! Porcelain: maximizing, unmaximizing and minimizing move windows smoothly, frame by frame.
//!
//! The scene is the real desktop: a top bar and a dock that reserve their space, Porcelain's
//! animation settings, and apps that take from one to many frames to redraw at a new size.

use std::fmt::Write as _;
use std::time::Duration;

use client::{ClientId, LayerConfigureProps, LayerMargin};
use niri_config::Config;
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::gles::GlesTexture;
use smithay::backend::renderer::{Bind as _, Color32F, ExportMem as _, Offscreen as _};
use smithay::desktop::Window;
use smithay::output::Scale as OutputScale;
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;
use smithay::utils::{Buffer, Logical, Point, Rectangle, Size, Transform};
use wayland_client::protocol::wl_surface::WlSurface;

use super::porcelain_reach::add_layer;
use super::*;
use crate::render_helpers::{RenderCtx, RenderTarget};
use crate::utils::ResizeEdge;

const FRAME: Duration = Duration::from_nanos(16_666_667);
const BAR: i32 = 30;
const DOCK: i32 = 60;

pub(super) struct Scene {
    pub f: Fixture,
    shell: ClientId,
    dock: WlSurface,
    pub apps: Vec<App>,
    time: Duration,
}

pub(super) struct App {
    pub id: ClientId,
    pub surface: WlSurface,
    pub window: Window,
    /// The last configure it answered.
    acked: u32,
    /// Frames it takes to redraw.
    pub lag: usize,
    /// What it fills its window with (blue, green, red, alpha), if anything.
    color: Option<[u8; 4]>,
    /// The redraw in progress: frames left, and the configure it is for.
    drawing: Option<(usize, u32, (i32, i32))>,
}

/// Sets the animation clock to `time` and freezes it there (like the upstream animation tests:
/// the niri loop would otherwise mix in real time).
fn set_time(niri: &mut crate::niri::Niri, time: Duration) {
    let now = niri.clock.now();
    niri.clock.set_unadjusted(now);
    let _ = niri.clock.now();
    niri.clock.set_unadjusted(Duration::ZERO);
    niri.clock.set_rate(1.0);
    let _ = niri.clock.now();
    niri.clock.set_unadjusted(time);
    let _ = niri.clock.now();
    niri.clock.set_rate(0.0);
}

impl Scene {
    pub fn new() -> Self {
        let config =
            Config::parse_mem(include_str!("../../porcelain/theme/niri/porcelain.kdl")).unwrap();
        let mut f = Fixture::with_porcelain_config(config);
        set_time(f.niri(), Duration::from_secs(10));
        // A renderer, so commits take the snapshots that resize animations start from.
        f.niri_state().backend.headless().add_renderer().unwrap();
        f.add_output(1, (1920, 1080));

        let shell = f.add_client();
        add_layer(
            &mut f,
            shell,
            LayerConfigureProps {
                anchor: Some(Anchor::Left | Anchor::Right | Anchor::Top),
                size: Some((0, BAR as u32)),
                exclusive_zone: Some(BAR),
                ..Default::default()
            },
        );
        let dock = add_layer(
            &mut f,
            shell,
            LayerConfigureProps {
                anchor: Some(Anchor::Bottom),
                size: Some((400, DOCK as u32)),
                margin: Some(LayerMargin {
                    bottom: 12,
                    ..Default::default()
                }),
                exclusive_zone: Some(DOCK),
                ..Default::default()
            },
        );

        Self {
            f,
            shell,
            dock,
            apps: Vec::new(),
            time: Duration::from_secs(10),
        }
    }

    /// Opens an app with a Porcelain title bar that picks `w` × `h`.
    pub fn open(&mut self, w: u16, h: u16) -> Window {
        let id = self.f.add_client();
        self.open_window(id, None, w, h)
    }

    /// Opens a dialog of an app's window.
    pub fn open_dialog(&mut self, id: ClientId, parent: &WlSurface, w: u16, h: u16) -> Window {
        self.open_window(id, Some(parent), w, h)
    }

    fn open_window(&mut self, id: ClientId, parent: Option<&WlSurface>, w: u16, h: u16) -> Window {
        let f = &mut self.f;
        let parent = parent.map(|parent| f.client(id).window(parent).xdg_toplevel.clone());
        let window = f.client(id).create_window();
        let surface = window.surface.clone();
        if let Some(parent) = parent {
            window.set_parent(Some(&parent));
        }
        f.client(id)
            .state
            .request_decoration(&surface, Mode::ServerSide);
        f.client(id).window(&surface).commit();
        f.roundtrip(id);

        let window = f.client(id).window(&surface);
        window.attach_new_buffer();
        window.set_size(w, h);
        window.ack_last_and_commit();
        let serial = window.configures_received.last().unwrap().0;
        f.double_roundtrip(id);
        f.niri_complete_animations();

        let known: Vec<_> = self.apps.iter().map(|app| app.window.clone()).collect();
        let mapped = f
            .niri()
            .layout
            .windows()
            .map(|(_, m)| m.window.clone())
            .find(|w| !known.contains(w))
            .unwrap();
        self.apps.push(App {
            id,
            surface,
            window: mapped.clone(),
            acked: serial,
            lag: 0,
            color: None,
            drawing: None,
        });
        mapped
    }

    /// The dock goes away and gives up its space, as when porcelain-shell starts again, or comes
    /// back.
    fn dock_reserves(&mut self, reserve: bool) {
        let f = &mut self.f;
        let layer = f.client(self.shell).layer(&self.dock);
        layer.set_configure_props(LayerConfigureProps {
            exclusive_zone: Some(if reserve { DOCK } else { 0 }),
            ..Default::default()
        });
        layer.commit();
        f.double_roundtrip(self.shell);
    }

    pub fn app(&mut self, window: &Window) -> &mut App {
        self.apps
            .iter_mut()
            .find(|app| app.window == *window)
            .unwrap()
    }

    /// Every app works on its latest configure, and once it has redrawn, commits it: at the size
    /// asked for, or its own if 0 × 0.
    pub fn apps_answer(&mut self) {
        for app in &mut self.apps {
            let client = self.f.client(app.id);
            let picture = app.color.map(|color| client.picture_buffer(1, 1, &color));
            let window = client.window(&app.surface);
            let last = window.configures_received.last().cloned();
            let (serial, configure) = last.unwrap();
            if app.drawing.is_none() && serial != app.acked {
                app.drawing = Some((app.lag, serial, configure.size));
            }
            let Some((left, serial, (w, h))) = app.drawing else {
                continue;
            };
            if left > 0 {
                app.drawing = Some((left - 1, serial, (w, h)));
                continue;
            }
            app.drawing = None;
            app.acked = serial;
            if w > 0 && h > 0 {
                window.set_size(w as u16, h as u16);
            }
            match &picture {
                Some(picture) => window.surface.attach(Some(picture), 0, 0),
                None => window.attach_new_buffer(),
            }
            window.xdg_surface.ack_configure(serial);
            window.commit();
        }
        let ids: Vec<_> = self.apps.iter().map(|app| app.id).collect();
        for id in ids {
            self.f.double_roundtrip(id);
        }
    }

    /// Advances one frame: time, animations, then the apps answer any configure.
    pub fn frame(&mut self) {
        self.time += FRAME;
        let niri = self.f.niri();
        set_time(niri, self.time);
        niri.advance_animations();
        self.apps_answer();
    }

    /// The screen as it is drawn now: red, green, blue, alpha, row by row.
    fn pixels(&mut self) -> Vec<u8> {
        let output = self.f.niri_output(1);
        let state = self.f.niri_state();
        state.niri.update_render_elements(Some(&output));
        let niri = &state.niri;
        state
            .backend
            .headless()
            .with_primary_renderer(|renderer| {
                let ctx = RenderCtx {
                    renderer,
                    target: RenderTarget::Output,
                    xray: None,
                };
                let elements = niri.render_to_vec(ctx, &output, false);
                let size = Size::<i32, Buffer>::from((1920, 1080));
                let mut texture: GlesTexture =
                    renderer.create_buffer(Fourcc::Abgr8888, size).unwrap();
                let mut target = renderer.bind(&mut texture).unwrap();
                OutputDamageTracker::new((1920, 1080), 1., Transform::Normal)
                    .render_output(renderer, &mut target, 0, &elements, Color32F::BLACK)
                    .unwrap();
                let mapping = renderer
                    .copy_framebuffer(&target, Rectangle::from_size(size), Fourcc::Abgr8888)
                    .unwrap();
                renderer.map_texture(&mapping).unwrap().to_vec()
            })
            .unwrap()
    }

    /// Where `window` is drawn now, animations included (its title bar's top left corner and its
    /// drawn size).
    fn drawn(&mut self, window: &Window) -> Option<Rectangle<f64, Logical>> {
        let ws = self.f.niri().layout.active_workspace().unwrap();
        ws.tiles_with_render_positions()
            .find(|(tile, _, _)| tile.window().window == *window)
            .map(|(tile, pos, _)| Rectangle::new(pos, tile.animated_tile_size()))
    }
}

/// The frames of one movement, for one window.
#[derive(Default)]
struct Track {
    frames: Vec<Option<Rectangle<f64, Logical>>>,
}

impl Track {
    fn table(&self, name: &str) -> String {
        let mut out = format!("{name}: frame  x  y  w  h\n");
        for (i, r) in self.frames.iter().enumerate() {
            match r {
                Some(r) => writeln!(
                    out,
                    "  {i:2}  {:8.2} {:8.2} {:8.2} {:8.2}",
                    r.loc.x, r.loc.y, r.size.w, r.size.h
                )
                .unwrap(),
                None => writeln!(out, "  {i:2}  (not on the workspace)").unwrap(),
            }
        }
        out
    }

    /// Frames where an edge turns back (moves one way, then the other), speeds up again after it
    /// started slowing down, or jumps by more than `max_step` in one frame. A smooth glide has none
    /// of these: it starts fast and only slows down.
    fn jitter(&self, max_step: f64) -> Vec<String> {
        let mut problems = Vec::new();
        let edges = |r: &Rectangle<f64, Logical>| {
            [
                ("left", r.loc.x),
                ("top", r.loc.y),
                ("right", r.loc.x + r.size.w),
                ("bottom", r.loc.y + r.size.h),
            ]
        };
        let frames: Vec<_> = self.frames.iter().flatten().collect();
        for e in 0..4 {
            let mut last_dir = 0.;
            let mut last_step = f64::INFINITY;
            for i in 1..frames.len() {
                let (name, prev) = edges(frames[i - 1])[e];
                let (_, cur) = edges(frames[i])[e];
                let step = cur - prev;
                if step.abs() > max_step {
                    problems.push(format!("frame {i}: {name} edge jumps {step:+.1} px"));
                }
                if step.abs() > 0.5 {
                    let dir = step.signum();
                    if last_dir != 0. && dir != last_dir {
                        problems.push(format!("frame {i}: {name} edge turns back ({step:+.1} px)"));
                    }
                    last_dir = dir;

                    // Positions are rounded to whole pixels.
                    if step.abs() > last_step + 2. {
                        problems.push(format!(
                            "frame {i}: {name} edge speeds up again ({last_step:.1} to {:.1} px)",
                            step.abs()
                        ));
                    }
                    last_step = step.abs();
                }
            }
        }
        problems
    }
}

/// Runs `frames` frames and records `a` and `b`.
fn run(scene: &mut Scene, a: &Window, b: &Window, frames: usize) -> (Track, Track) {
    let mut ta = Track::default();
    let mut tb = Track::default();
    ta.frames.push(scene.drawn(a));
    tb.frames.push(scene.drawn(b));
    for _ in 0..frames {
        scene.frame();
        ta.frames.push(scene.drawn(a));
        tb.frames.push(scene.drawn(b));
    }
    (ta, tb)
}

fn report(what: &str, a: &Track, b: &Track) -> (String, Vec<String>) {
    let mut out = format!("== {what}\n");
    out += &a.table("A (the window)");
    out += &b.table("B (another floating window)");
    let mut problems: Vec<_> = a
        .jitter(400.)
        .into_iter()
        .map(|p| format!("A {p}"))
        .collect();
    problems.extend(b.jitter(0.5).into_iter().map(|p| format!("B {p}")));
    for p in &problems {
        writeln!(out, "  !! {p}").unwrap();
    }
    (out, problems)
}

pub(super) fn scene_with_two_windows() -> (Scene, Window, Window) {
    let mut scene = Scene::new();
    let a = scene.open(800, 600);
    let b = scene.open(400, 300);
    // B sits to the side, A in the middle.
    scene.f.niri().layout.activate_window(&a);
    scene.f.niri_complete_animations();
    // The apps catch up with the focus change before anything is measured.
    scene.apps_answer();
    scene.apps_answer();
    scene.f.niri_complete_animations();
    (scene, a, b)
}

/// How many frames the app takes to redraw. At 60 Hz, 8 frames are 133 ms and 20 are 333 ms: a
/// heavy app on a slow laptop.
const SPEEDS: [usize; 5] = [0, 2, 3, 8, 20];

/// Where a maximized window is: between the top bar and the dock, 2 px from both and from the
/// sides.
fn filled() -> Rectangle<f64, Logical> {
    let bottom = 1080 - 12 - DOCK;
    Rectangle::new((2, BAR + 2).into(), (1920 - 4, bottom - BAR - 4).into()).to_f64()
}

/// Runs every movement and returns the frame tables and any jitter found.
fn measure_all() -> (String, Vec<String>) {
    let mut log = String::new();
    let mut problems = Vec::new();
    let mut add = |what: &str, a: &Track, b: &Track| {
        let (out, found) = report(what, a, b);
        log += &out;
        problems.extend(found.into_iter().map(|p| format!("{what}: {p}")));
    };

    for app in SPEEDS {
        let how = format!("the app takes {app} frames");
        let (mut scene, a, b) = scene_with_two_windows();
        scene.app(&a).lag = app;
        scene.f.niri().layout.toggle_maximized(&a);
        let (ta, tb) = run(&mut scene, &a, &b, 50);
        add(&format!("maximize, {how}"), &ta, &tb);
        scene.f.niri().layout.toggle_maximized(&a);
        let (ta, tb) = run(&mut scene, &a, &b, 50);
        add(&format!("unmaximize, {how}"), &ta, &tb);

        scene.f.niri().layout.toggle_maximized(&a);
        run(&mut scene, &a, &b, 50);
        scene.f.niri().layout.minimize_window(&a);
        let (ta, tb) = run(&mut scene, &a, &b, 50);
        add(&format!("minimize a maximized window, {how}"), &ta, &tb);
    }

    let (mut scene, a, b) = scene_with_two_windows();
    scene.f.niri().layout.minimize_window(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24);
    add("minimize", &ta, &tb);
    scene.f.niri().layout.activate_window(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24);
    add("restore from minimized", &ta, &tb);

    // The other window is already maximized.
    let (mut scene, a, b) = scene_with_two_windows();
    scene.f.niri().layout.toggle_maximized(&b);
    run(&mut scene, &a, &b, 50);
    scene.f.niri().layout.activate_window(&a);
    run(&mut scene, &a, &b, 24);
    scene.f.niri().layout.toggle_maximized(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24);
    add("maximize over a maximized window", &ta, &tb);
    scene.f.niri().layout.toggle_maximized(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24);
    add("unmaximize over a maximized window", &ta, &tb);

    (log, problems)
}

#[test]
fn maximize_unmaximize_and_minimize_move_smoothly() {
    let (log, problems) = measure_all();
    assert!(problems.is_empty(), "{}\n{log}", problems.join("\n"));
}

/// The app is asked for its new size once: one redraw, one glide.
#[test]
fn maximizing_asks_the_app_for_one_size() {
    let (mut scene, a, b) = scene_with_two_windows();
    let App { id, surface, .. } = scene.app(&a);
    let (id, surface) = (*id, surface.clone());
    let sizes = |scene: &mut Scene| {
        let window = scene.f.client(id).window(&surface);
        let mut sizes: Vec<_> = window
            .configures_received
            .iter()
            .map(|(_, c)| c.size)
            .collect();
        sizes.dedup();
        sizes
    };
    let before = sizes(&mut scene).len();
    scene.f.niri().layout.toggle_maximized(&a);
    run(&mut scene, &a, &b, 30);
    assert_eq!(sizes(&mut scene)[before..], [(1916, 974 - 36)]);
}

/// The top bar and the dock stay in view, with the same gap on all sides, in whole pixels of the
/// screen.
#[test]
fn a_maximized_window_leaves_a_thin_gap() {
    for (scale, gap) in [(1., 2.), (1.25, 2.), (1.5, 3.), (2., 4.)] {
        let (mut scene, a, b) = scene_with_two_windows();
        let output = scene.f.niri_output(1);
        output.change_current_state(None, None, Some(OutputScale::Fractional(scale)), None);
        scene.f.niri().output_resized(&output);
        scene.f.double_roundtrip(scene.shell);
        run(&mut scene, &a, &b, 30);
        scene.f.niri().layout.toggle_maximized(&a);
        run(&mut scene, &a, &b, 30);

        let r = scene.drawn(&a).unwrap();
        let end = r.loc + r.size;
        let (w, h) = (1920., 1080.);
        let dock = ((h / scale - f64::from(12 + DOCK)) * scale).round();
        let gaps = [
            r.loc.x * scale,
            r.loc.y * scale - (f64::from(BAR) * scale).round(),
            w - end.x * scale,
            dock - end.y * scale,
        ];
        // The left and the top are exact. The window's size is in whole logical pixels, so the
        // other two can be off by less than one of those.
        assert_eq!(
            [gaps[0].round(), gaps[1].round()],
            [gap; 2],
            "{scale}: {gaps:?}"
        );
        assert!(
            gaps.iter()
                .all(|g| *g > 0. && (g - gap).abs() <= scale / 2. + 0.01),
            "{scale}: {gaps:?}"
        );
    }
}

/// When the dock goes away or comes back, a maximized window glides into its new place.
#[test]
fn a_maximized_window_follows_the_dock() {
    let (mut scene, a, b) = scene_with_two_windows();
    scene.f.niri().layout.toggle_maximized(&a);
    run(&mut scene, &a, &b, 30);
    assert_eq!(scene.drawn(&a).unwrap(), filled());

    for (reserve, more) in [(false, f64::from(DOCK)), (true, 0.)] {
        scene.dock_reserves(reserve);
        let (ta, tb) = run(&mut scene, &a, &b, 40);
        let (log, problems) = report("the dock's space changes", &ta, &tb);
        assert!(problems.is_empty(), "{log}");
        let r = scene.drawn(&a).unwrap();
        assert_eq!(r.loc, filled().loc);
        assert!((r.size.h - filled().size.h - more).abs() <= 12., "{r:?}");
    }
    assert_eq!(scene.drawn(&a).unwrap(), filled());
}

/// Changing one's mind in the middle: the window turns around, without going anywhere else.
#[test]
fn unmaximizing_in_the_middle_turns_around() {
    for lag in [0, 3, 8] {
        let (mut scene, a, b) = scene_with_two_windows();
        let small = scene.drawn(&a).unwrap();
        scene.app(&a).lag = lag;
        scene.f.niri().layout.toggle_maximized(&a);
        run(&mut scene, &a, &b, lag + 5);
        let middle = scene.drawn(&a).unwrap();
        assert!(small.size.w < middle.size.w && middle.size.w < filled().size.w);

        scene.f.niri().layout.toggle_maximized(&a);
        let (t, _) = run(&mut scene, &a, &b, 60);
        for r in t.frames.iter().flatten() {
            assert!(
                r.contains_rect(small) && filled().contains_rect(*r),
                "lag {lag}: {r:?}\n{}",
                t.table("A")
            );
        }
        assert_eq!(scene.drawn(&a).unwrap(), small);
    }
}

/// The color at a point of the screen.
fn rgb_at(pixels: &[u8], x: i32, y: i32) -> [u8; 3] {
    let i = ((y * 1920 + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

/// The part of a window that a maximize uncovers (and an unmaximize takes away) is there from the
/// first frame, as solid as the rest: it doesn't start empty and fade in.
#[test]
fn the_window_is_solid_up_to_its_moving_edges() {
    // Opaque, and see-through like the Terminal.
    for color in [[0, 64, 128, 255], [140; 4]] {
        let (mut scene, a, b) = scene_with_two_windows();
        scene.f.niri().layout.minimize_window(&b);
        // The app draws its color from the next time it redraws.
        scene.app(&a).color = Some(color);
        for _ in 0..2 {
            scene.f.niri().layout.toggle_maximized(&a);
            run(&mut scene, &a, &b, 30);
        }

        let r = scene.drawn(&a).unwrap().to_i32_round::<i32>();
        let expected = rgb_at(&scene.pixels(), r.loc.x + r.size.w / 2, r.loc.y + 300);
        assert_ne!(expected, [0; 3]);

        for what in ["maximize", "unmaximize"] {
            scene.f.niri().layout.toggle_maximized(&a);
            for frame in 0..20 {
                let r = scene.drawn(&a).unwrap().to_i32_round::<i32>();
                let end = r.loc + r.size;
                let pixels = scene.pixels();
                // Beside the right edge, above the bottom edge, and in the middle.
                let (cx, cy) = (r.loc.x + r.size.w / 2, r.loc.y + r.size.h / 2);
                for (x, y) in [(end.x - 4, cy), (cx, end.y - 4), (cx, cy)] {
                    let rgb = rgb_at(&pixels, x, y);
                    assert!(
                        rgb.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 3),
                        "{what}, frame {frame}, at {x}, {y} in {r:?}: {rgb:?} not {expected:?}"
                    );
                }
                scene.frame();
            }
            run(&mut scene, &a, &b, 10);
        }
    }
}

/// With Reduce motion a slow app's window doesn't jump to the corner at its old size first.
#[test]
fn reduce_motion_maximizes_in_one_step() {
    let (mut scene, a, b) = scene_with_two_windows();
    let niri = scene.f.niri();
    niri.config.borrow_mut().porcelain.reduce_motion = true;
    niri.layout.update_config(&niri.config.borrow());
    let small = scene.drawn(&a).unwrap();
    scene.app(&a).lag = 8;
    scene.f.niri().layout.toggle_maximized(&a);
    let (t, _) = run(&mut scene, &a, &b, 30);
    for r in t.frames.iter().flatten() {
        assert!(*r == small || *r == filled(), "{r:?}\n{}", t.table("A"));
    }
    assert_eq!(scene.drawn(&a).unwrap(), filled());
}

/// Dragging an edge: it follows the pointer as fast as the app redraws, and the opposite edges
/// don't move, also when the pointer goes behind the top bar.
#[test]
fn dragging_an_edge_moves_only_that_edge() {
    for lag in [0, 3, 8] {
        for (edge, step) in [
            (ResizeEdge::RIGHT, (12., 0.)),
            (ResizeEdge::LEFT, (-12., 0.)),
            (ResizeEdge::TOP, (0., -12.)),
            (ResizeEdge::TOP, (0., 40.)),
            (ResizeEdge::BOTTOM, (0., 12.)),
            (ResizeEdge::TOP_LEFT, (-12., -12.)),
        ] {
            let (mut scene, a, _) = scene_with_two_windows();
            let start = scene.drawn(&a).unwrap();
            scene.app(&a).lag = lag;
            let layout = &mut scene.f.niri().layout;
            assert!(layout.interactive_resize_begin(a.clone(), edge));
            let mut t = Track::default();
            for i in 1..=50 {
                if i <= 30 {
                    let i = f64::from(i);
                    let delta = Point::from((step.0 * i, step.1 * i));
                    let layout = &mut scene.f.niri().layout;
                    layout.interactive_resize_update(&a, delta);
                } else if i == 31 {
                    scene.f.niri().layout.interactive_resize_end(&a);
                }
                scene.frame();
                t.frames.push(scene.drawn(&a));
            }

            let what = format!("lag {lag}, {edge:?} by {step:?}\n{}", t.table("A"));
            let start_end = start.loc + start.size;
            for r in t.frames.iter().flatten() {
                let end = r.loc + r.size;
                assert!(r.loc.y >= f64::from(BAR), "{what}");
                assert!(
                    edge.contains(ResizeEdge::LEFT) || r.loc.x == start.loc.x,
                    "{what}"
                );
                assert!(
                    edge.contains(ResizeEdge::TOP) || r.loc.y == start.loc.y,
                    "{what}"
                );
                assert!(
                    edge.contains(ResizeEdge::RIGHT) || end.x == start_end.x,
                    "{what}"
                );
                assert!(
                    edge.contains(ResizeEdge::BOTTOM) || end.y == start_end.y,
                    "{what}"
                );
            }
        }
    }
}

/// Prints the frame-by-frame numbers: `cargo test porcelain_jitter -- --nocapture --ignored`.
#[test]
#[ignore]
fn print_maximize_and_minimize_frames() {
    println!("{}", measure_all().0);
}
