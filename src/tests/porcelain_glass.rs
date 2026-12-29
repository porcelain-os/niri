//! Porcelain: glass (real blur of what is behind a window).
//!
//! Draws real windows with a software renderer and checks the four things that make the glass good:
//! stacked windows keep calm colors, text stays readable, many windows cost no more than a few, and
//! a window looks the same before, while and after it is animated.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use niri_config::porcelain::theme;
use niri_config::Config;
use niri_ipc::PositionChange;
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::{Element, RenderElementPresentationState};
use smithay::backend::renderer::gles::GlesTexture;
use smithay::backend::renderer::{Bind as _, Color32F, ExportMem as _, Offscreen as _};
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;
use smithay::utils::{Buffer, Point, Rectangle, Scale, Size, Transform};
use wayland_client::protocol::wl_surface::WlSurface;

use super::client::{ClientId, LayerConfigureProps};
use super::*;
use crate::render_helpers::glass::tests::BLURRED;
use crate::render_helpers::glass::Panes;
use crate::render_helpers::{RenderCtx, RenderTarget};

pub const W: i32 = 1920;
pub const H: i32 = 1080;

/// What a frame took to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Work {
    /// How many panes of glass were blurred.
    pub blurs: usize,
    /// How many pixels were blurred.
    pub pixels: usize,
    /// How many pixels everything that isn't covered has, one over the other.
    pub drawn: usize,
    /// Whether some glass is left for the next frame.
    pub waiting: bool,
}

pub struct Scene {
    pub f: Fixture,
    pub id: ClientId,
    texture: GlesTexture,
    tracker: OutputDamageTracker,
    panes: Rc<RefCell<Panes>>,
    dark: bool,
    scale: f64,
    /// How many frames ago the texture was last drawn to, plus one; 0 if never.
    age: usize,
    /// How many things in front of the wallpaper their apps believe to be hidden.
    pub hidden: usize,
}

/// A picture of one color per pixel (red, green, blue).
pub fn picture(w: i32, h: i32, color: impl Fn(i32, i32) -> [u8; 3]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = color(x, y);
            pixels.extend_from_slice(&[b, g, r, 255]);
        }
    }
    pixels
}

/// What glass draws itself: its tint, premultiplied.
fn tint(theme::Color { r, g, b, a }: theme::Color, w: i32, h: i32) -> Vec<u8> {
    [b * a, g * a, r * a, a]
        .map(|c| (c * 255.).round() as u8)
        .repeat((w * h) as usize)
}

/// A soft, colorful wallpaper.
fn wallpaper(dark: bool) -> Vec<u8> {
    let (from, to) = if dark {
        ([16, 24, 60], [90, 40, 80])
    } else {
        ([250, 225, 235], [190, 215, 250])
    };
    picture(W, H, |x, y| {
        let t = f64::from(x + y) / f64::from(W + H);
        std::array::from_fn(|i| (f64::from(from[i]) * (1. - t) + f64::from(to[i]) * t) as u8)
    })
}

impl Scene {
    pub fn new(dark: bool, wallpaper: &[u8], extra_config: &str) -> Self {
        let mut config = Config::parse_mem(&format!(
            r#"
            blur {{ passes 3; offset 3; noise 0.02; saturation {saturation}; }}
            window-rule {{
                geometry-corner-radius {radius}
                clip-to-geometry true
                background-effect {{ blur true; xray false; }}
            }}
            {extra_config}
            "#,
            saturation = theme::glass::SATURATION,
            radius = theme::radius::WINDOW,
        ))
        .unwrap();
        config.layout.floating_by_default = true;
        config.porcelain.dark_mode = dark;
        let mut f = Fixture::with_porcelain_config(config);
        f.niri_state().backend.headless().add_renderer().unwrap();
        f.add_output(1, (W as u16, H as u16));
        let id = f.add_client();

        let buffer = f.client(id).picture_buffer(W, H, wallpaper);
        let layer = f
            .client(id)
            .create_layer(None, Layer::Background, "wallpaper");
        let surface = layer.surface.clone();
        layer.set_configure_props(LayerConfigureProps {
            anchor: Some(Anchor::Left | Anchor::Right | Anchor::Top | Anchor::Bottom),
            size: Some((0, 0)),
            exclusive_zone: Some(-1),
            ..Default::default()
        });
        layer.commit();
        f.roundtrip(id);
        let layer = f.client(id).layer(&surface);
        layer.surface.attach(Some(&buffer), 0, 0);
        layer.set_size(W as u16, H as u16);
        layer.ack_last_and_commit();
        f.double_roundtrip(id);

        let renderer = f.niri_state().backend.headless();
        let texture = renderer
            .with_primary_renderer(|r| {
                r.create_buffer(Fourcc::Abgr8888, Size::<i32, Buffer>::from((W, H)))
                    .unwrap()
            })
            .unwrap();
        let tracker = OutputDamageTracker::new((W, H), 1., Transform::Normal);
        Self {
            f,
            id,
            texture,
            tracker,
            panes: Default::default(),
            dark,
            scale: 1.,
            age: 1,
            hidden: 0,
        }
    }

    /// Opens a Terminal-like window: the tint over the blur, and a title bar.
    pub fn open(&mut self) -> WlSurface {
        let id = self.id;
        let window = self.f.client(id).create_window();
        let surface = window.surface.clone();
        window.set_title("Terminal");
        self.f
            .client(id)
            .state
            .request_decoration(&surface, Mode::ServerSide);
        self.f.client(id).window(&surface).commit();
        self.f.roundtrip(id);

        let pixels = tint(palette(self.dark).window_tint, 660, 404);
        let buffer = self.f.client(id).picture_buffer(660, 404, &pixels);
        let window = self.f.client(id).window(&surface);
        window.surface.attach(Some(&buffer), 0, 0);
        window.set_size(660, 404);
        window.ack_last_and_commit();
        window.recent_configures().for_each(drop);
        self.f.double_roundtrip(id);
        surface
    }

    /// Opens the top bar, `h` high.
    pub fn open_bar(&mut self, h: i32) {
        let id = self.id;
        let pixels = tint(palette(self.dark).glass_tint, W, h);
        let buffer = self.f.client(id).picture_buffer(W, h, &pixels);
        let layer = self
            .f
            .client(id)
            .create_layer(None, Layer::Top, "porcelain-bar");
        let surface = layer.surface.clone();
        layer.set_configure_props(LayerConfigureProps {
            anchor: Some(Anchor::Left | Anchor::Right | Anchor::Top),
            size: Some((0, h as u32)),
            ..Default::default()
        });
        layer.commit();
        self.f.roundtrip(id);
        let layer = self.f.client(id).layer(&surface);
        layer.surface.attach(Some(&buffer), 0, 0);
        layer.set_size(W as u16, h as u16);
        layer.ack_last_and_commit();
        self.f.double_roundtrip(id);
    }

    /// Redraws a window at the size it was last asked to have, like its app would.
    pub fn answer(&mut self, surface: &WlSurface) {
        let id = self.id;
        loop {
            self.f.double_roundtrip(id);
            let window = self.f.client(id).window(surface);
            let (w, h) = match window.recent_configures().last().map(|c| c.size) {
                None => return,
                Some((0, 0)) => (660, 404),
                Some(size) => size,
            };
            let pixels = tint(palette(self.dark).window_tint, w, h);
            let buffer = self.f.client(id).picture_buffer(w, h, &pixels);
            let window = self.f.client(id).window(surface);
            window.surface.attach(Some(&buffer), 0, 0);
            window.set_size(w as u16, h as u16);
            window.ack_last_and_commit();
        }
    }

    pub fn settle(&mut self) {
        self.f.niri_complete_animations();
        self.f.double_roundtrip(self.id);
        self.f.niri_complete_animations();
    }

    /// Moves the focused window.
    pub fn place(&mut self, x: f64, y: f64) {
        self.f.niri().layout.move_floating_window(
            None,
            PositionChange::SetFixed(x),
            PositionChange::SetFixed(y),
            false,
        );
    }

    /// Makes everything this many times bigger, like on a high-resolution display.
    pub fn set_scale(&mut self, scale: f64) {
        let output = self.f.niri_output(1);
        let scale = smithay::output::Scale::Fractional(scale);
        output.change_current_state(None, None, Some(scale), None);
        self.f.niri().output_resized(&output);
        self.scale = output.current_scale().fractional_scale();
        self.tracker = OutputDamageTracker::new((W, H), self.scale, Transform::Normal);
        self.f.double_roundtrip(self.id);
    }

    /// Drags the focused window by its title bar; `each` is called after every step.
    pub fn drag(&mut self, by: (f64, f64), steps: u32, mut each: impl FnMut(&mut Self)) {
        let output = self.f.niri_output(1);
        let layout = &mut self.f.niri().layout;
        let workspace = layout.active_workspace().unwrap();
        let window = workspace.active_window().unwrap().window.clone();
        let (_, pos, _) = workspace.tiles_with_render_positions().next().unwrap();
        let start = pos + Point::from((200., 18.));
        assert!(layout.interactive_move_begin(window.clone(), &output, start));
        let by = Point::from(by);
        for step in 1..=steps {
            let pos = start + by.upscale(f64::from(step));
            let layout = &mut self.f.niri().layout;
            layout.interactive_move_update(&window, by, output.clone(), pos);
            each(self);
        }
        self.f.niri().layout.interactive_move_end(&window);
    }

    /// Stops the clock; returns the time.
    pub fn stop_clock(&mut self) -> Duration {
        let niri = self.f.niri();
        niri.clock.set_rate(0.);
        niri.clock.now()
    }

    /// Moves the stopped clock to `ms` after `start`.
    pub fn at(&mut self, start: Duration, ms: u64) {
        let clock = &mut self.f.niri().clock;
        let step = start + Duration::from_millis(ms) - clock.now();
        let real = clock.now_unadjusted();
        clock.set_rate(1.);
        clock.set_unadjusted(real + step);
        let _ = clock.now();
        clock.set_rate(0.);
    }

    /// Draws a frame, only what changed since the last one, like on a real screen.
    pub fn frame(&mut self) -> Work {
        BLURRED.set((0, 0));
        let output = self.f.niri_output(1);
        let state = self.f.niri_state();
        state.niri.advance_animations();
        state.niri.update_render_elements(Some(&output));
        let niri = &state.niri;
        let tracker = &mut self.tracker;
        let texture = &mut self.texture;
        let panes = &self.panes;
        let scale = Scale::from(self.scale);
        let age = self.age;
        let mut waiting = false;
        let drawn = state
            .backend
            .headless()
            .with_primary_renderer(|renderer| {
                let ctx = RenderCtx {
                    renderer,
                    target: RenderTarget::Output,
                    xray: None,
                };
                let elements = niri.render_to_vec(ctx, &output, false);
                let mut target = renderer.bind(texture).unwrap();
                let frame = Panes::begin(panes, renderer, &elements, (W, H).into(), scale);
                let mut res = tracker
                    .render_output(renderer, &mut target, age, &elements, Color32F::BLACK)
                    .unwrap();
                let drawn = res
                    .states
                    .states
                    .values()
                    .filter(|state| {
                        !matches!(
                            state.presentation_state,
                            RenderElementPresentationState::Skipped
                        )
                    })
                    .map(|state| state.visible_area)
                    .sum();
                waiting = frame.is_waiting();
                frame.reveal(&mut res.states);
                // The wallpaper is solid; nothing behind it can be seen.
                let screen = Rectangle::from_size((W, H).into());
                let geometry = |elem: &_| Element::geometry(elem, scale);
                let last = elements.iter().position(|elem| geometry(elem) == screen);
                self.hidden = elements[..=last.unwrap()]
                    .iter()
                    .filter(|elem| !res.states.element_was_presented(elem.id().clone()))
                    .count();
                drawn
            })
            .unwrap();
        let (blurs, pixels) = BLURRED.get();
        Work {
            blurs,
            pixels,
            drawn,
            waiting,
        }
    }

    /// Forgets everything drawn so far.
    pub fn start_over(&mut self) {
        self.tracker = OutputDamageTracker::new((W, H), self.scale, Transform::Normal);
        self.panes = Default::default();
    }

    /// The screen as red, green, blue, alpha.
    pub fn pixels(&mut self) -> Vec<u8> {
        let texture = &mut self.texture;
        self.f
            .niri_state()
            .backend
            .headless()
            .with_primary_renderer(|renderer| {
                let target = renderer.bind(texture).unwrap();
                let rect = Rectangle::from_size(Size::<i32, Buffer>::from((W, H)));
                let mapping = renderer
                    .copy_framebuffer(&target, rect, Fourcc::Abgr8888)
                    .unwrap();
                renderer.map_texture(&mapping).unwrap().to_vec()
            })
            .unwrap()
    }
}

/// The pixels of an area: x, y, width, height.
fn area(pixels: &[u8], (x, y, w, h): (i32, i32, i32, i32)) -> impl Iterator<Item = [u8; 3]> + '_ {
    (y..y + h).flat_map(move |y| {
        (x..x + w).map(move |x| {
            let i = ((y * W + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2]]
        })
    })
}

fn palette(dark: bool) -> &'static theme::Palette {
    if dark {
        &theme::DARK
    } else {
        &theme::LIGHT
    }
}

/// How far apart a color's strongest and weakest channels are.
fn colorfulness(color: [u8; 3]) -> i32 {
    i32::from(color.into_iter().max().unwrap()) - i32::from(color.into_iter().min().unwrap())
}

/// WCAG contrast of `text` (which may be see-through) on `background`.
fn contrast(text: theme::Color, background: [u8; 3]) -> f64 {
    let background = background.map(|c| f64::from(c) / 255.);
    let a = f64::from(text.a);
    let over = |t: f32, b: f64| f64::from(t) * a + b * (1. - a);
    let text = [
        over(text.r, background[0]),
        over(text.g, background[1]),
        over(text.b, background[2]),
    ];
    let luminance = |color: [f64; 3]| {
        let [r, g, b] = color.map(|c| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(text), luminance(background));
    (f64::max(a, b) + 0.05) / (f64::min(a, b) + 0.05)
}

/// Within a window placed at 600, 300: its title bar and body, away from the title and controls.
const TITLE_BAR: (i32, i32, i32, i32) = (620, 304, 150, 20);
const BODY: (i32, i32, i32, i32) = (620, 350, 600, 340);

#[test]
fn egl_glass_stacked_windows_keep_calm_colors() {
    for dark in [true, false] {
        let mut s = Scene::new(dark, &wallpaper(dark), "");
        let mut one = 0;
        for n in 1..=8 {
            s.open();
            s.settle();
            s.place(600., 300.);
            s.settle();
            s.frame();
            let most = area(&s.pixels(), BODY).map(colorfulness).max().unwrap();
            if n == 1 {
                one = most;
                assert!(most > 10, "the wallpaper should shine through: {most}");
            }
            // Noise may add a little.
            assert!(
                most <= one + 6,
                "{n} windows are more colorful than one (dark: {dark}): {most}, {one}"
            );
        }
    }
}

/// Backgrounds that are the hardest to read over.
const PAGES: [(&str, fn(i32, i32) -> [u8; 3]); 9] = [
    ("white", |_, _| [255, 255, 255]),
    ("black", |_, _| [0, 0, 0]),
    ("blue", |_, _| [0, 0, 255]),
    ("red", |_, _| [255, 0, 0]),
    ("green", |_, _| [0, 255, 0]),
    ("yellow", |_, _| [255, 255, 0]),
    ("cyan", |_, _| [0, 255, 255]),
    ("magenta", |_, _| [255, 0, 255]),
    ("a page of big text", |x, y| {
        let ink = (x / 40 + y / 60) % 2 == 0;
        if ink {
            [20, 20, 20]
        } else {
            [255, 255, 255]
        }
    }),
];

/// The lowest contrast of `text` anywhere in an area.
fn worst_contrast(pixels: &[u8], rect: (i32, i32, i32, i32), text: theme::Color) -> f64 {
    // The average of a few pixels: noise isn't what one reads against.
    let colors: Vec<_> = area(pixels, rect).collect();
    let mean = |some: &[[u8; 3]], i: usize| {
        (some.iter().map(|c| usize::from(c[i])).sum::<usize>() / some.len()) as u8
    };
    colors
        .chunks(10)
        .map(|some| contrast(text, [mean(some, 0), mean(some, 1), mean(some, 2)]))
        .fold(f64::MAX, f64::min)
}

#[test]
fn egl_glass_text_is_readable_over_anything() {
    for dark in [true, false] {
        let palette = palette(dark);
        for (name, page) in PAGES {
            let mut s = Scene::new(dark, &picture(W, H, page), "");
            s.open();
            s.settle();
            s.place(600., 300.);
            s.settle();
            s.frame();
            let pixels = s.pixels();
            for (part, rect) in [("title bar", TITLE_BAR), ("body", BODY)] {
                for (kind, text) in [
                    ("text", palette.text),
                    ("secondary text", palette.secondary_text),
                ] {
                    let worst = worst_contrast(&pixels, rect, text);
                    assert!(
                        worst >= 4.5,
                        "{kind} on the {part} over {name} (dark: {dark}): {worst:.2}"
                    );
                }
            }
        }
    }
}

#[test]
fn egl_glass_text_is_readable_on_the_top_bar() {
    for dark in [true, false] {
        for (name, page) in PAGES {
            let rule = r#"
                layer-rule {
                    match namespace="^porcelain-bar$"
                    background-effect { blur true; xray false; }
                }
            "#;
            let mut s = Scene::new(dark, &picture(W, H, page), rule);
            s.open_bar(200);
            s.settle();
            s.frame();
            let pixels = s.pixels();
            for (kind, text) in [
                ("text", palette(dark).text),
                ("secondary text", palette(dark).bar_secondary_text),
            ] {
                let worst = worst_contrast(&pixels, (20, 20, W - 40, 160), text);
                assert!(
                    worst >= 4.5,
                    "{kind} over {name} (dark: {dark}): {worst:.2}"
                );
            }
        }
    }
}

#[test]
fn egl_glass_many_windows_cost_no_more_than_a_few() {
    let mut drags = Vec::new();
    for below in [10, 90] {
        let mut s = Scene::new(true, &wallpaper(true), "");
        for i in 0..below {
            s.open();
            s.settle();
            let (x, y) = ((i * 137) % 1200, 40 + (i * 89) % 560);
            s.place(f64::from(x), f64::from(y));
        }
        s.open();
        s.settle();
        s.place(300., 200.);
        s.settle();
        s.frame();

        // Nothing changes, nothing is blurred.
        let rest = s.frame();
        assert_eq!((rest.blurs, rest.waiting), (0, false));

        // Picking it up takes it out of the stack; that settles in the first frames.
        s.drag((14., 8.), 20, |s| {
            let work = s.frame();
            drags.push(work);
        });
        let steady = &drags[drags.len() - 12..];
        // Only the window being dragged is blurred.
        let calm = steady.iter().all(|w| (w.blurs, w.waiting) == (1, false));
        assert!(calm, "over {below}: {steady:?}");
    }
    let most = |drags: &[Work]| drags.iter().map(|work| work.drawn).max().unwrap();
    let (few, many) = (most(&drags[8..20]), most(&drags[28..]));
    println!("pixels drawn while dragging over 10 and 90 windows: {few} and {many}");
    // What is under other glass isn't even drawn.
    assert!(many <= few + few / 2, "{few}, {many}");
}

#[test]
fn egl_glass_blurs_at_most_a_screenful_per_frame() {
    let mut s = Scene::new(true, &wallpaper(true), "");
    let back = s.open();
    s.settle();
    s.place(500., 300.);
    for i in 0..30 {
        s.open();
        s.settle();
        s.place(500. + f64::from(i % 6) * 30., 300. + f64::from(i % 5) * 26.);
    }
    s.settle();
    s.frame();
    assert_eq!(s.frame().blurs, 0);

    // Something is playing at the very back.
    let id = s.id;
    let max = usize::try_from(W * H + 740 * 520).unwrap();
    let show = |s: &mut Scene, level: u32| {
        let window = s.f.client(id).window(&back);
        let c = u32::MAX / 10 * level;
        let buffer = window
            .spbm
            .create_u32_rgba_buffer(c, c, c, u32::MAX, &window.qh, ());
        window.surface.attach(Some(&buffer), 0, 0);
        window.surface.damage_buffer(0, 0, 1, 1);
        window.commit();
        s.f.double_roundtrip(id);
    };
    for level in 0..10 {
        show(&mut s, level);
        let work = s.frame();
        assert!(work.pixels <= max && work.waiting, "{work:?}");
    }

    // Then it stops: soon everything is right, and then nothing is drawn any more.
    let mut frames = 0;
    loop {
        let work = s.frame();
        assert!(work.pixels <= max, "{work:?}");
        frames += 1;
        if !work.waiting {
            break;
        }
        assert!(frames < 20, "still not done");
    }
    println!("caught up after {frames} frames");
    assert_eq!(s.frame().blurs, 0);

    // The same as drawing it all afresh.
    let now = s.pixels();
    s.start_over();
    s.frame();
    let fresh = s.pixels();
    let differ = now.iter().zip(&fresh).filter(|(a, b)| a.abs_diff(**b) > 2);
    assert_eq!(differ.count(), 0);
}

#[test]
fn egl_glass_changes_behind_show_through() {
    let mut s = Scene::new(true, &wallpaper(true), "");
    // From back to front: a window, one over it and one elsewhere.
    let back = s.open();
    s.settle();
    s.place(400., 300.);
    s.open();
    s.settle();
    s.place(460., 350.);
    s.open();
    s.settle();
    s.place(1250., 40.);
    s.settle();
    s.frame();
    assert_eq!(s.frame().blurs, 0);
    // What is behind glass is still seen, so its app has to keep drawing.
    assert_eq!(s.hidden, 0);
    let spot = (800, 500, 200, 100);
    let mean = |pixels: &[u8]| -> usize {
        area(pixels, spot).flatten().map(usize::from).sum::<usize>() / (200 * 100 * 3)
    };
    let before = mean(&s.pixels());

    // The one at the back turns black: only the one over it has to be blurred again.
    let id = s.id;
    let window = s.f.client(id).window(&back);
    let buffer = window
        .spbm
        .create_u32_rgba_buffer(0, 0, 0, u32::MAX, &window.qh, ());
    window.surface.attach(Some(&buffer), 0, 0);
    window.surface.damage_buffer(0, 0, 1, 1);
    window.commit();
    s.f.double_roundtrip(id);
    let work = s.frame();
    assert_eq!(work.blurs, 1, "{work:?}");
    let after = mean(&s.pixels());
    assert!(after + 20 < before, "{before} -> {after}");
}

#[test]
fn egl_glass_looks_the_same_while_a_window_opens_and_closes() {
    for dark in [true, false] {
        // Stripes behind it, so that it matters whether they are blurred.
        let stripes = picture(W, H, |x, _| {
            if x / 12 % 2 == 0 {
                [30, 60, 160]
            } else {
                [230, 200, 220]
            }
        });
        let animations = r#"
            animations {
                window-open {
                    duration-ms 220
                    curve "linear"
                }
                window-close {
                    duration-ms 160
                    curve "linear"
                }
            }
        "#;
        let mut s = Scene::new(dark, &stripes, animations);
        s.frame();
        let empty = s.pixels();

        let start = s.stop_clock();
        let window = s.open();
        let mut frames = Vec::new();
        for ms in (0..=400).step_by(10) {
            s.at(start, ms);
            s.frame();
            frames.push(s.pixels());
        }
        s.settle();
        s.frame();
        let open = s.pixels();

        let start = s.stop_clock();
        let id = s.id;
        let closing = s.f.client(id).window(&window);
        closing.attach_null();
        closing.commit();
        s.f.double_roundtrip(id);
        for ms in (0..=400).step_by(10) {
            s.at(start, ms);
            s.frame();
            frames.push(s.pixels());
        }
        s.settle();
        s.frame();
        let closed = s.pixels();

        let middle = (900, 520, 120, 60);
        let mut part_way = [0, 0];
        let half = frames.len() / 2;
        for (i, frame) in frames.iter().enumerate() {
            // A fade only ever shows something between the empty screen and the open window. Clear
            // glass, or a blur of something else, falls outside of that.
            for ((now, empty), open) in area(frame, middle)
                .zip(area(&empty, middle))
                .zip(area(&open, middle))
            {
                for c in 0..3 {
                    let (from, to) = (empty[c].min(open[c]), empty[c].max(open[c]));
                    assert!(
                        now[c].saturating_add(8) >= from && now[c] <= to.saturating_add(8),
                        "frame {i} (dark: {dark}): {now:?} isn't between {empty:?} and {open:?}"
                    );
                }
            }
            let differs = |other: &[u8]| {
                area(frame, middle)
                    .zip(area(other, middle))
                    .any(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 12))
            };
            part_way[i / half] += usize::from(differs(&empty) && differs(&open));
        }
        println!("frames part way through opening and closing: {part_way:?}");
        assert!(part_way.iter().all(|n| *n >= 5), "no fades: {part_way:?}");
        assert!(area(&closed, middle).eq(area(&empty, middle)));
    }
}

#[test]
fn egl_glass_is_solid_with_reduce_transparency() {
    for dark in [true, false] {
        let mut s = Scene::new(
            dark,
            &wallpaper(dark),
            "porcelain { reduce-transparency true; }",
        );
        s.open();
        let work = s.frame();
        assert_eq!(work.blurs, 0);
        s.settle();
        s.place(600., 300.);
        s.settle();
        assert_eq!(s.frame().blurs, 0);
        let pixels = s.pixels();
        // One color, title bar and window alike.
        let mut colors = area(&pixels, TITLE_BAR).chain(area(&pixels, BODY));
        let first = colors.next().unwrap();
        assert!(colors.all(|color| color == first));
    }
}

#[test]
fn egl_glass_shadow_and_edge_light_fit_the_window_at_any_scale() {
    for (dark, scale) in [(true, 1), (true, 2), (false, 1), (false, 2)] {
        let what = format!("dark: {dark}, scale: {scale}");
        let mut s = Scene::new(dark, &picture(W, H, |_, _| [128, 128, 128]), "");
        s.set_scale(f64::from(scale));
        s.open();
        s.settle();
        s.place(100., 60.);
        s.settle();
        s.frame();
        let pixels = s.pixels();
        // The window ends at 760; look to its right, half way down. The average, for the grain.
        let at = |x: f64| {
            let x = (x * f64::from(scale)) as i32;
            let column: Vec<_> = area(&pixels, (x, 200 * scale, 1, 80 * scale)).collect();
            column.iter().map(|c| f64::from(c[0])).sum::<f64>() / column.len() as f64
        };
        let (edge, inside) = (at(759.), at(740.));
        if dark {
            assert!(
                edge > inside + 4.,
                "{what}: no edge light: {edge}, {inside}"
            );
        } else {
            let same = (edge - inside).abs() < 1.5;
            assert!(same, "{what}: there is an outline: {edge}, {inside}");
        }
        let far = at(760. + theme::window::SHADOW_REACH + 1.);
        let (near, middle) = (at(762.), at(774.));
        assert!(
            near + 8. < middle && middle + 3. < far,
            "{what}: {near} {middle} {far}"
        );
        assert_eq!(far, 128., "{what}: the shadow reaches too far");
    }
}

#[test]
fn egl_glass_shows_no_shadow_of_what_is_behind_it() {
    let gray = picture(W, H, |_, _| [128, 128, 128]);
    for dark in [false, true] {
        // One window alone, then the same with another one half behind it.
        let alone = {
            let mut s = Scene::new(dark, &gray, "");
            s.open();
            s.settle();
            s.place(500., 300.);
            s.settle();
            s.frame();
            s.pixels()
        };
        let mut s = Scene::new(dark, &gray, "");
        s.open();
        s.settle();
        s.place(200., 150.);
        s.settle();
        s.open();
        s.settle();
        s.place(500., 300.);
        s.settle();
        s.frame();
        let check = |pixels: &[u8], what: &str| {
            // Well inside the front window, where the back window ends: its shadow begins at 860.
            let part = (890, 400, 200, 100);
            for (a, b) in area(&alone, part).zip(area(pixels, part)) {
                for i in 0..3 {
                    let off = i32::from(a[i]) - i32::from(b[i]);
                    assert!(off.abs() <= 3, "dark: {dark}, {what}: {a:?} {b:?}");
                }
            }
            // Beside both, the back window still has one.
            let mean = |rect| {
                let all: Vec<_> = area(pixels, rect).collect();
                all.iter().map(|c| f64::from(c[0])).sum::<f64>() / all.len() as f64
            };
            let under = mean((300, 595, 100, 2));
            assert!(under < 122., "dark: {dark}, {what}: no shadow: {under}");
        };
        check(&s.pixels(), "at rest");

        // Dragged there, only drawing what changes.
        s.place(600., 420.);
        s.settle();
        s.frame();
        s.drag((-10., -12.), 10, |s| {
            s.frame();
        });
        s.settle();
        s.frame();
        check(&s.pixels(), "after a drag");
        // Now the same, all drawn anew.
        let partly = s.pixels();
        s.start_over();
        s.frame();
        let anew = s.pixels();
        let off = |(a, b): (&u8, &u8)| i32::from(*a).abs_diff(i32::from(*b));
        assert!(partly.iter().zip(&anew).map(off).max() <= Some(4));
    }
}

#[test]
fn egl_glass_does_not_shimmer_while_a_window_moves() {
    for dark in [true, false] {
        // Something like lines of text.
        let text = picture(W, H, |x, y| {
            let ink = y % 20 < 11 && (x * 7 + (y / 20) * 13) % 11 < 4 && x % 61 > 7;
            if ink == dark {
                [235, 235, 235]
            } else {
                [20, 20, 20]
            }
        });
        let mut s = Scene::new(dark, &text, "");
        s.open();
        s.settle();
        // The averages of small squares that stay behind the window.
        let mut look = |x: f64| -> Vec<f64> {
            s.place(x, 200.);
            s.settle();
            s.frame();
            let pixels = s.pixels();
            let squares = (0..20).flat_map(|i| (0..12).map(move |j| (340 + i * 12, 280 + j * 12)));
            squares
                .map(|(x, y)| {
                    let sum: f64 = area(&pixels, (x, y, 12, 12)).map(|c| f64::from(c[1])).sum();
                    sum / 144.
                })
                .collect()
        };
        let still = look(300.);
        let worst = (1..=8)
            .flat_map(|step| {
                let moved = look(300. + f64::from(step));
                let still = &still;
                (0..moved.len()).map(move |i| (moved[i] - still[i]).abs())
            })
            .fold(0., f64::max);
        println!("the most a spot changes as the window moves (dark: {dark}): {worst:.2}");
        assert!(worst < 4., "dark: {dark}: {worst}");
    }
}

#[test]
fn egl_glass_edge_does_not_pulsate_while_a_window_moves() {
    // Lines like those of a page of text, and the same on their side.
    let lines = |at: i32| if at % 20 < 9 { [235; 3] } else { [20; 3] };
    let pages = [
        picture(W, H, |_, y| lines(y)),
        picture(W, H, |x, _| lines(x)),
    ];
    for (dark, scale) in [(true, 1.), (false, 1.), (true, 1.25), (false, 1.25)] {
        for (page, sideways) in pages.iter().zip([false, true]) {
            let mut s = Scene::new(dark, page, "");
            s.set_scale(scale);
            s.open();
            s.settle();
            // How bright it is at the very edge, just inside, further in and in the middle, at each
            // step.
            let mut seen: [Vec<f64>; 6] = Default::default();
            for step in 0..20 {
                let (x, y) = if sideways { (step, 0) } else { (0, step) };
                let (x, y) = (300 + x, 200 + y);
                s.place(f64::from(x) / scale, f64::from(y) / scale);
                s.settle();
                s.frame();
                let pixels = s.pixels();
                for (seen, depth) in seen.iter_mut().zip([0, 1, 4, 10, 100, 200]) {
                    let strip = if sideways {
                        (x + depth, y + 60, 1, 300)
                    } else {
                        (x + 40, y + depth, 300, 1)
                    };
                    let sum: f64 = area(&pixels, strip).map(|c| f64::from(c[1])).sum();
                    seen.push(sum / 300.);
                }
            }
            let changes = seen.map(|seen| {
                let least = seen.iter().copied().fold(f64::MAX, f64::min);
                seen.iter().copied().fold(0., f64::max) - least
            });
            // Clear glass lets a little of the lines through everywhere. The edge must not change
            // more than the middle.
            let (edge, middle) = changes.split_at(4);
            let most = |changes: &[f64]| changes.iter().copied().fold(0., f64::max);
            let (edge, middle) = (most(edge), most(middle));
            println!(
                "dark: {dark}, scale: {scale}, sideways: {sideways}: \
                 the edge changes by {edge:.1}, the middle by {middle:.1}"
            );
            assert!(
                edge < middle + 1.5 && middle < 6.,
                "the edge pulsates (dark: {dark}, scale: {scale}, sideways: {sideways}): \
                 it changes by {edge:.1}, the middle by {middle:.1}"
            );
        }
    }
}

#[test]
fn egl_glass_partial_redraws_look_like_full_ones() {
    for scale in [1., 1.25] {
        partial_redraws_look_like_full_ones(scale);
    }
}

fn partial_redraws_look_like_full_ones(scale: f64) {
    let mut s = Scene::new(true, &wallpaper(true), "");
    s.set_scale(scale);
    let new_texture = |s: &mut Scene| -> GlesTexture {
        let backend = s.f.niri_state().backend.headless();
        backend
            .with_primary_renderer(|r| {
                r.create_buffer(Fourcc::Abgr8888, Size::<i32, Buffer>::from((W, H)))
                    .unwrap()
            })
            .unwrap()
    };
    // A real screen takes turns between a few buffers.
    let mut others = std::collections::VecDeque::from([new_texture(&mut s), new_texture(&mut s)]);
    let mut windows = Vec::new();
    for i in 0..5 {
        windows.push(s.open());
        s.settle();
        s.place(300. + f64::from(i) * 73.5, 150. + f64::from(i) * 61.25);
    }
    s.settle();

    let mut seed = 7_u32;
    let mut random = move |below: u32| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) % below
    };
    let id = s.id;
    let mut drawn = 0;
    for step in 0..32 {
        match step % 4 {
            0 => {
                let window = &windows[random(5) as usize];
                let (x, y) = (random(640) as i32, random(380) as i32);
                window.damage_buffer(x, y, 9, 18);
                window.commit();
                s.f.double_roundtrip(id);
            }
            1 => {
                let (x, y) = (random(3000), random(3000));
                s.place(300. + f64::from(x) / 10., 100. + f64::from(y) / 10.);
            }
            2 => {
                // Some windows end up behind it, others are raised in front of it later.
                let layout = &mut s.f.niri().layout;
                let window = layout.focus().unwrap().window.clone();
                layout.toggle_maximized(&window);
                for surface in &windows {
                    s.answer(surface);
                }
            }
            _ => {
                let layout = &mut s.f.niri().layout;
                let nth = random(5) as usize;
                let window = layout.windows().nth(nth).unwrap().1.window.clone();
                layout.activate_window(&window);
            }
        }
        s.settle();
        loop {
            let next = others.pop_front().unwrap();
            others.push_back(std::mem::replace(&mut s.texture, next));
            s.age = if drawn < 3 { 0 } else { 3 };
            drawn += 1;
            if !s.frame().waiting {
                break;
            }
        }
        let now = s.pixels();

        // All of it afresh, elsewhere.
        let spare = new_texture(&mut s);
        let texture = std::mem::replace(&mut s.texture, spare);
        let tracker = OutputDamageTracker::new((W, H), scale, Transform::Normal);
        let tracker = std::mem::replace(&mut s.tracker, tracker);
        let panes = std::mem::take(&mut s.panes);
        s.age = 0;
        while s.frame().waiting {}
        let fresh = s.pixels();
        (s.texture, s.tracker, s.panes) = (texture, tracker, panes);

        let differ = now.iter().zip(&fresh).filter(|(a, b)| a.abs_diff(**b) > 3);
        assert_eq!(differ.count(), 0, "scale {scale}, step {step}");
    }
}

#[test]
fn egl_glass_stays_the_same_while_a_window_resizes() {
    let animations = r#"
        animations {
            window-resize {
                duration-ms 240
                curve "linear"
            }
        }
    "#;
    for dark in [true, false] {
        // One color all over, so the window should be, too.
        let mut s = Scene::new(dark, &picture(W, H, |_, _| [100, 100, 100]), animations);
        let window = s.open();
        s.settle();
        s.place(200., 200.);
        s.settle();
        s.frame();
        let mean = |pixels: &[u8], x: i32| -> f64 {
            let sum: f64 = area(pixels, (x, 300, 4, 200))
                .map(|c| f64::from(c[1]))
                .sum();
            sum / 800.
        };
        let still = mean(&s.pixels(), 500);

        for width in [900, 660] {
            let start = s.stop_clock();
            let change = niri_ipc::SizeChange::SetFixed(width);
            s.f.niri().layout.set_window_width(None, change);
            s.answer(&window);
            let mut widths = Vec::new();
            for ms in (0..=280).step_by(20) {
                s.at(start, ms);
                s.frame();
                let pixels = s.pixels();
                let workspace = s.f.niri().layout.active_workspace().unwrap();
                let (tile, pos, _) = workspace.tiles_with_render_positions().next().unwrap();
                let size = tile.animated_tile_size();
                widths.push(size.w as i32);
                // Everywhere but at the very edge, where the light is.
                let end = (pos.x + size.w) as i32 - 8;
                for x in (204..end - 4).step_by(4).chain([end - 4]) {
                    let now = mean(&pixels, x);
                    assert!(
                        (now - still).abs() < 3.,
                        "to {width}, {ms} ms (dark: {dark}): {now:.1} at {x} of {end}, not {still:.1}"
                    );
                }
            }
            let between = widths.iter().filter(|w| (670..890).contains(*w)).count();
            assert!(
                between >= 5,
                "no animation to {width} (dark: {dark}): {widths:?}"
            );
            s.settle();
        }
    }
}

/// The scales a display can have; between whole numbers, half pixels turn up everywhere.
const SCALES: [f64; 6] = [1., 1.1, 1.25, 1.5, 1.75, 2.];

/// Where the focused window is on the screen, in pixels: x, y, width, height.
fn window_area(s: &mut Scene) -> (i32, i32, i32, i32) {
    let scale = s.scale;
    let workspace = s.f.niri().layout.active_workspace().unwrap();
    let (tile, pos, _) = workspace.tiles_with_render_positions().next().unwrap();
    let size = tile.animated_tile_size();
    let px = |x: f64| (x * scale).round() as i32;
    (px(pos.x), px(pos.y), px(size.w), px(size.h))
}

#[test]
fn egl_glass_looks_the_same_wherever_a_window_is() {
    for (dark, scale) in SCALES.map(|s| (true, s)).into_iter().chain([(false, 1.25)]) {
        // The grain stays where it is on the screen, so leave it out.
        let no_grain = "window-rule {\n background-effect {\n noise 0.0\n }\n }";
        let mut s = Scene::new(dark, &picture(W, H, |_, _| [100; 3]), no_grain);
        s.set_scale(scale);
        s.open();
        s.settle();

        // Every pixel of the window and around it, at each step.
        let mut first: Option<Vec<[u8; 3]>> = None;
        let mut worst = (0, String::new());
        for step in 0..12 {
            let by = f64::from(step) * 0.8;
            s.place(45. + by, 45. + by);
            s.settle();
            s.frame();
            let (x, y, w, h) = window_area(&mut s);
            let around = (x - 40, y - 40, w + 80, h + 80);
            let now: Vec<_> = area(&s.pixels(), around).collect();
            let first = first.get_or_insert_with(|| now.clone());
            for (i, (a, b)) in first.iter().zip(&now).enumerate() {
                let change = (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap();
                if change > worst.0 {
                    let (x, y) = (i as i32 % (w + 80) - 40, i as i32 / (w + 80) - 40);
                    worst = (change, format!("{a:?} to {b:?} at {x}, {y} of {w}, {h}"));
                }
            }
        }
        let (change, what) = worst;
        assert!(change <= 3, "dark: {dark}, scale: {scale}: {what}");
    }
}

#[test]
fn egl_glass_edge_light_stays_on_the_edge_while_a_window_resizes() {
    let animations = r#"
        animations {
            window-resize {
                duration-ms 240
                curve "linear"
            }
        }
    "#;
    for scale in SCALES {
        let mut s = Scene::new(true, &picture(W, H, |_, _| [60; 3]), animations);
        s.set_scale(scale);
        let window = s.open();
        s.settle();
        s.place(60., 60.);
        s.settle();
        for width in [811, 660] {
            let start = s.stop_clock();
            let change = niri_ipc::SizeChange::SetFixed(width);
            s.f.niri().layout.set_window_width(None, change);
            s.answer(&window);
            let mut seen: [Vec<i32>; 6] = Default::default();
            for ms in (0..=280).step_by(12) {
                s.at(start, ms);
                s.frame();
                let (x, y, w, _) = window_area(&mut s);
                let pixels = s.pixels();
                let mean = |x: i32| {
                    let sum: i32 = area(&pixels, (x, y + 200, 1, 150))
                        .map(|c| i32::from(c[1]))
                        .sum();
                    sum / 150
                };
                // Just outside, at the edge and inside, on both sides.
                let columns = [x - 1, x, x + 6, x + w, x + w - 1, x + w - 7];
                for (seen, column) in seen.iter_mut().zip(columns) {
                    seen.push(mean(column));
                }
            }
            for (seen, place) in seen
                .iter()
                .zip(["outside", "edge", "inside"].iter().cycle())
            {
                let (least, most) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
                // The light shifts a little along the edge with the window's shape.
                assert!(
                    most - least <= 8,
                    "scale {scale}, to {width}, {place}: {seen:?}"
                );
            }
            assert!(
                seen[1].iter().all(|x| *x > 80) && seen[4].iter().all(|x| *x > 80),
                "scale {scale}: no edge light: {seen:?}"
            );
            s.settle();
        }
    }
}
