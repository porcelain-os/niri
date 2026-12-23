//! Porcelain: maximizing, unmaximizing and minimizing move windows smoothly, frame by frame.
//!
//! The scene is the real desktop: a top bar and a dock that reserve their space and give it up
//! while a window is maximized (as porcelain-shell does, a couple of frames after niri reports the
//! maximized window), Porcelain's animation settings, and apps that answer every configure within
//! a frame.

use std::fmt::Write as _;
use std::time::Duration;

use client::{ClientId, LayerConfigureProps, LayerMargin};
use niri_config::Config;
use smithay::desktop::Window;
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;
use smithay::utils::{Logical, Rectangle};
use wayland_client::protocol::wl_surface::WlSurface;

use super::porcelain_reach::add_layer;
use super::*;

const FRAME: Duration = Duration::from_nanos(16_666_667);
const BAR: i32 = 30;
const DOCK: i32 = 60;

struct Scene {
    f: Fixture,
    shell: ClientId,
    bar: WlSurface,
    dock: WlSurface,
    apps: Vec<(ClientId, WlSurface, Window, u32)>,
    time: Duration,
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
    fn new() -> Self {
        let config =
            Config::parse_mem(include_str!("../../porcelain/theme/niri/porcelain.kdl")).unwrap();
        let mut f = Fixture::with_porcelain_config(config);
        set_time(f.niri(), Duration::from_secs(10));
        // A renderer, so commits take the snapshots that resize animations start from.
        f.niri_state().backend.headless().add_renderer().unwrap();
        f.add_output(1, (1920, 1080));

        let shell = f.add_client();
        let bar = add_layer(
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
            bar,
            dock,
            apps: Vec::new(),
            time: Duration::from_secs(10),
        }
    }

    /// Opens an app with a Porcelain title bar that picks `w` × `h`.
    fn open(&mut self, w: u16, h: u16) -> Window {
        let f = &mut self.f;
        let id = f.add_client();
        let window = f.client(id).create_window();
        let surface = window.surface.clone();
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

        let known: Vec<_> = self.apps.iter().map(|(_, _, w, _)| w.clone()).collect();
        let mapped = f
            .niri()
            .layout
            .windows()
            .map(|(_, m)| m.window.clone())
            .find(|w| !known.contains(w))
            .unwrap();
        self.apps.push((id, surface, mapped.clone(), serial));
        mapped
    }

    /// What porcelain-shell does when a maximized window appears or goes: the bar and the dock
    /// give up (or take back) their reserved space.
    fn shell_reserves(&mut self, reserve: bool) {
        let f = &mut self.f;
        for (surface, zone) in [(&self.bar, BAR), (&self.dock, DOCK)] {
            let layer = f.client(self.shell).layer(surface);
            layer.set_configure_props(LayerConfigureProps {
                exclusive_zone: Some(if reserve { zone } else { 0 }),
                ..Default::default()
            });
            layer.commit();
        }
        f.double_roundtrip(self.shell);
    }

    /// Every app answers its latest configure: at the size asked for, or its own if 0 × 0.
    fn apps_answer(&mut self) {
        for (id, surface, _, acked) in &mut self.apps {
            let window = self.f.client(*id).window(surface);
            let Some((serial, configure)) = window.configures_received.last().cloned() else {
                continue;
            };
            if serial == *acked {
                continue;
            }
            *acked = serial;
            let (w, h) = configure.size;
            if w > 0 && h > 0 {
                window.set_size(w as u16, h as u16);
            }
            window.attach_new_buffer();
            window.ack_last_and_commit();
        }
        let ids: Vec<_> = self.apps.iter().map(|(id, ..)| *id).collect();
        for id in ids {
            self.f.double_roundtrip(id);
        }
    }

    /// Advances one frame: time, animations, then the apps answer any configure.
    fn frame(&mut self) {
        self.time += FRAME;
        let niri = self.f.niri();
        set_time(niri, self.time);
        niri.advance_animations();
        self.apps_answer();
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

    /// Frames where an edge turns back (moves one way, then the other) or jumps by more than
    /// `max_step` in one frame. A smooth movement has neither.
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
                }
            }
        }
        problems
    }
}

/// Runs `frames` frames, the shell reacting `shell_lag` frames in (if at all), and records `a` and
/// `b`.
fn run(
    scene: &mut Scene,
    a: &Window,
    b: &Window,
    frames: usize,
    shell: Option<(usize, bool)>,
) -> (Track, Track) {
    let mut ta = Track::default();
    let mut tb = Track::default();
    ta.frames.push(scene.drawn(a));
    tb.frames.push(scene.drawn(b));
    for i in 1..=frames {
        if let Some((lag, reserve)) = shell {
            if i == lag {
                scene.shell_reserves(reserve);
            }
        }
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

fn scene_with_two_windows() -> (Scene, Window, Window) {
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

/// Runs every movement and returns the frame tables and any jitter found.
fn measure_all() -> (String, Vec<String>) {
    let mut log = String::new();
    let mut problems = Vec::new();
    let mut add = |what: &str, a: &Track, b: &Track| {
        let (out, found) = report(what, a, b);
        log += &out;
        problems.extend(found.into_iter().map(|p| format!("{what}: {p}")));
    };

    let (mut scene, a, b) = scene_with_two_windows();
    scene.f.niri().layout.toggle_maximized(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24, Some((2, false)));
    add(
        "maximize, the shell gives up its space 2 frames in",
        &ta,
        &tb,
    );
    scene.f.niri().layout.toggle_maximized(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24, Some((2, true)));
    add(
        "unmaximize, the shell takes its space back 2 frames in",
        &ta,
        &tb,
    );

    let (mut scene, a, b) = scene_with_two_windows();
    scene.f.niri().layout.toggle_maximized(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24, None);
    add("maximize, no shell reaction", &ta, &tb);
    scene.f.niri().layout.toggle_maximized(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24, None);
    add("unmaximize, no shell reaction", &ta, &tb);

    let (mut scene, a, b) = scene_with_two_windows();
    scene.f.niri().layout.minimize_window(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24, None);
    add("minimize", &ta, &tb);
    scene.f.niri().layout.activate_window(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24, None);
    add("restore from minimized", &ta, &tb);

    let (mut scene, a, b) = scene_with_two_windows();
    scene.f.niri().layout.toggle_maximized(&a);
    run(&mut scene, &a, &b, 24, Some((2, false)));
    scene.f.niri().layout.minimize_window(&a);
    let (ta, tb) = run(&mut scene, &a, &b, 24, Some((2, true)));
    add(
        "minimize a maximized window, the shell takes its space back",
        &ta,
        &tb,
    );

    (log, problems)
}

#[test]
fn maximize_unmaximize_and_minimize_move_smoothly() {
    let (log, problems) = measure_all();
    assert!(problems.is_empty(), "{}\n{log}", problems.join("\n"));
}

/// Prints the frame-by-frame numbers: `cargo test porcelain_jitter -- --nocapture --ignored`.
#[test]
#[ignore]
fn print_maximize_and_minimize_frames() {
    println!("{}", measure_all().0);
}
