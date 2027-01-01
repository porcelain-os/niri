//! Porcelain: `background-effect { glass "window" }`, the glass of windows behind a layer surface
//! or a popup, like the shell's key banners.

use smithay::reexports::wayland_protocols::xdg::shell::client::xdg_popup::{self, XdgPopup};
use smithay::reexports::wayland_protocols::xdg::shell::client::xdg_positioner::{
    self, XdgPositioner,
};
use smithay::reexports::wayland_protocols::xdg::shell::client::xdg_surface::{self, XdgSurface};
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::client::{LayerConfigureProps, LayerMargin};
use super::porcelain_glass::{picture, Scene, H, W};
use super::*;

/// The banner, on the screen, and the room around it that its shadow needs.
const X: i32 = 600;
const Y: i32 = 300;
const BANNER_H: i32 = 42;
const SHADOW: i32 = 30;

/// A popup of the test's client.
#[derive(Debug, Clone)]
pub struct Popup;

impl Dispatch<XdgPositioner, Popup> for client::State {
    fn event(
        _: &mut Self,
        _: &XdgPositioner,
        _: xdg_positioner::Event,
        _: &Popup,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        unreachable!()
    }
}

impl Dispatch<XdgPopup, Popup> for client::State {
    fn event(
        _: &mut Self,
        _: &XdgPopup,
        _: xdg_popup::Event,
        _: &Popup,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<XdgSurface, Popup> for client::State {
    fn event(
        _: &mut Self,
        xdg_surface: &XdgSurface,
        event: xdg_surface::Event,
        _: &Popup,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            xdg_surface.ack_configure(serial);
        }
    }
}

/// Broad stripes: what's behind the glass is easy to tell from the glass itself.
fn stripes() -> Vec<u8> {
    picture(W, H, |x, _| match x / 24 % 2 {
        0 => [30, 60, 160],
        _ => [250, 200, 90],
    })
}

fn scene(dark: bool, glass: &str) -> Scene {
    let rules = format!(
        r#"
        window-rule {{ geometry-corner-radius 99; }}
        layer-rule {{
            match namespace="^porcelain-banner$"
            popups {{
                geometry-corner-radius 99
                background-effect {{ blur true; {glass} }}
            }}
        }}
        layer-rule {{
            match namespace="^layer$"
            geometry-corner-radius 99
            background-effect {{ blur true; xray false; {glass} }}
        }}
        "#
    );
    Scene::new(dark, &stripes(), &rules)
}

/// A see-through layer surface at the banner's place.
fn open_layer(s: &mut Scene, namespace: &str, w: i32, h: i32) -> WlSurface {
    let id = s.id;
    let clear = vec![0; (w * h * 4) as usize];
    let buffer = s.f.client(id).picture_buffer(w, h, &clear);
    let layer = s.f.client(id).create_layer(None, Layer::Overlay, namespace);
    let surface = layer.surface.clone();
    layer.set_configure_props(LayerConfigureProps {
        anchor: Some(Anchor::Left | Anchor::Top),
        size: Some((w as u32, h as u32)),
        margin: Some(LayerMargin {
            top: Y,
            left: X,
            ..Default::default()
        }),
        exclusive_zone: Some(-1),
        ..Default::default()
    });
    layer.commit();
    s.f.roundtrip(id);
    let layer = s.f.client(id).layer(&surface);
    layer.surface.attach(Some(&buffer), 0, 0);
    layer.set_size(w as u16, h as u16);
    layer.ack_last_and_commit();
    s.f.double_roundtrip(id);
    surface
}

/// Opens a see-through banner, `w` wide, the way the shell does: a popup of an invisible layer
/// surface, with room for a shadow outside its window geometry.
fn open_banner(s: &mut Scene, w: i32) -> (XdgPopup, XdgSurface, WlSurface) {
    let banner = map_banner(s, w);
    // It begins to open with the first frame that has it.
    let start = s.stop_clock();
    s.frame();
    s.at(start, 1000);
    banner
}

fn map_banner(s: &mut Scene, w: i32) -> (XdgPopup, XdgSurface, WlSurface) {
    map_popup(s, "porcelain-banner", w, [0; 4])
}

/// A popup of an invisible layer surface, all in one color.
fn map_popup(
    s: &mut Scene,
    namespace: &str,
    w: i32,
    color: [u8; 4],
) -> (XdgPopup, XdgSurface, WlSurface) {
    let parent = open_layer(s, namespace, 1, 1);
    let id = s.id;
    let (full_w, full_h) = (w + 2 * SHADOW, BANNER_H + 2 * SHADOW);
    let picture = color.repeat((full_w * full_h) as usize);
    let client = s.f.client(id);
    let buffer = client.picture_buffer(full_w, full_h, &picture);
    let qh = client.qh.clone();
    let base = client.state.xdg_wm_base.clone().unwrap();
    let compositor = client.state.compositor.clone().unwrap();

    let positioner = base.create_positioner(&qh, Popup);
    positioner.set_size(w, BANNER_H);
    positioner.set_anchor_rect(0, 0, 1, 1);
    positioner.set_anchor(xdg_positioner::Anchor::TopLeft);
    positioner.set_gravity(xdg_positioner::Gravity::BottomRight);
    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = base.get_xdg_surface(&surface, &qh, Popup);
    let popup = xdg_surface.get_popup(None, &positioner, &qh, Popup);
    client.layer(&parent).layer_surface.get_popup(&popup);
    xdg_surface.set_window_geometry(SHADOW, SHADOW, w, BANNER_H);
    surface.commit();
    s.f.double_roundtrip(id);
    surface.attach(Some(&buffer), 0, 0);
    surface.commit();
    s.f.double_roundtrip(id);
    (popup, xdg_surface, surface)
}

/// The frame that begins to open a banner is still see-through. On a still screen, niri has to
/// ask for the next one by itself: the shell draws the banner only once.
#[test]
fn a_banner_opens_on_a_still_screen() {
    let mut s = scene(false, r#"glass "window";"#);
    s.settle();
    let animating = |s: &mut Scene| {
        let output = s.f.niri_output(1);
        s.f.niri().output_state[&output].unfinished_animations_remain
    };
    assert!(!animating(&mut s));

    let start = s.stop_clock();
    map_banner(&mut s, BANNER_W);
    assert!(animating(&mut s), "nothing draws the banner's next frame");

    s.at(start, 1000);
    s.f.niri().queue_redraw_all();
    s.f.double_roundtrip(s.id);
    assert!(!animating(&mut s), "nothing moves once it's open");
}

/// Draws the screen from scratch.
fn draw(s: &mut Scene) -> Vec<u8> {
    s.start_over();
    while s.frame().waiting {}
    s.pixels()
}

fn pixel(pixels: &[u8], x: i32, y: i32) -> [u8; 3] {
    let i = ((y * W + x) * 4) as usize;
    pixels[i..i + 3].try_into().unwrap()
}

fn apart(a: [u8; 3], b: [u8; 3]) -> u8 {
    std::iter::zip(a, b)
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .unwrap()
}

/// How far the banner's middle looks from the other picture's, at most.
fn middle_apart(a: &[u8], b: &[u8], w: i32) -> u8 {
    let middle = (X + 21..X + w - 21).flat_map(|x| (Y + 4..Y + BANNER_H - 4).map(move |y| (x, y)));
    middle
        .map(|(x, y)| apart(pixel(a, x, y), pixel(b, x, y)))
        .max()
        .unwrap()
}

/// A real window with nothing of its own, only glass, at the banner's place.
fn window_glass(dark: bool, w: i32) -> Vec<u8> {
    let mut s = scene(dark, "");
    let id = s.id;
    let clear = vec![0; (w * BANNER_H * 4) as usize];
    let buffer = s.f.client(id).picture_buffer(w, BANNER_H, &clear);
    let window = s.f.client(id).create_window();
    let surface = window.surface.clone();
    window.commit();
    s.f.roundtrip(id);
    let window = s.f.client(id).window(&surface);
    window.surface.attach(Some(&buffer), 0, 0);
    window.set_size(w as u16, BANNER_H as u16);
    window.ack_last_and_commit();
    s.f.double_roundtrip(id);
    s.place(f64::from(X), f64::from(Y));
    s.settle();
    draw(&mut s)
}

const BANNER_W: i32 = 220;

#[test]
fn egl_glass_of_a_banner_is_the_glass_of_windows() {
    for dark in [false, true] {
        let window = window_glass(dark, BANNER_W);

        let mut s = scene(dark, r#"glass "window";"#);
        open_banner(&mut s, BANNER_W);
        s.settle();
        let banner = draw(&mut s);
        let off = middle_apart(&window, &banner, BANNER_W);
        assert!(off <= 1, "banner, dark: {dark}, off by {off}");

        let mut s = scene(dark, r#"glass "window";"#);
        open_layer(&mut s, "layer", BANNER_W, BANNER_H);
        s.settle();
        let layer = draw(&mut s);
        let off = middle_apart(&window, &layer, BANNER_W);
        assert!(off <= 1, "layer, dark: {dark}, off by {off}");
    }

    // Without the word, a popup has the glass of menus, which is another one in light mode.
    let mut s = scene(false, "");
    open_banner(&mut s, BANNER_W);
    s.settle();
    let menu = draw(&mut s);
    let off = middle_apart(&window_glass(false, BANNER_W), &menu, BANNER_W);
    assert!(off > 5, "off by {off}");
}

/// The glass is a pill (or a circle) in the popup's window geometry, not in the room for the
/// shadow around it.
#[test]
fn egl_glass_of_a_banner_has_its_shape() {
    let wallpaper = stripes();
    for w in [BANNER_W, BANNER_H] {
        let mut s = scene(false, r#"glass "window";"#);
        open_banner(&mut s, w);
        s.settle();
        let pixels = draw(&mut s);

        let radius = f64::from(BANNER_H) / 2.;
        for y in Y - SHADOW..Y + BANNER_H + SHADOW {
            for x in X - SHADOW..X + w + SHADOW {
                // How far the pixel's middle is outside the pill's edge.
                let (px, py) = (f64::from(x - X) + 0.5, f64::from(y - Y) + 0.5);
                let nearest = px.clamp(radius, f64::from(w) - radius);
                let outside = (px - nearest).hypot(py - radius) - radius;

                let i = ((y * W + x) * 4) as usize;
                let behind = [wallpaper[i + 2], wallpaper[i + 1], wallpaper[i]];
                let changed = apart(pixel(&pixels, x, y), behind) > 3;
                // The compositor makes the glass up to a pixel bigger, so that no gap shows.
                if outside > 2. {
                    assert!(!changed, "glass at {}, {} of {w}", x - X, y - Y);
                } else if outside < -1. {
                    assert!(changed, "no glass at {}, {} of {w}", x - X, y - Y);
                }
            }
        }
    }
}

/// The parts of a pill that surely cover what is behind it are thinner than a pixel, or nothing.
#[test]
fn egl_glass_of_a_banner_at_any_scale() {
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        for w in [BANNER_H, 216, BANNER_W] {
            let mut s = scene(false, r#"glass "window";"#);
            s.set_scale(scale);
            open_banner(&mut s, w);
            s.settle();
            draw(&mut s);
            // What the glass covers counts once it's done.
            for _ in 0..3 {
                s.frame();
            }
            let pixels = s.pixels();
            let middle = |pos: i32, size: i32| (f64::from(pos + size / 2) * scale) as i32;
            let (x, y) = (middle(X, w), middle(Y, BANNER_H));
            let i = ((y * W + x) * 4) as usize;
            let wallpaper = stripes();
            let behind = [wallpaper[i + 2], wallpaper[i + 1], wallpaper[i]];
            assert!(
                apart(pixel(&pixels, x, y), behind) > 3,
                "{w} wide at {scale}"
            );
        }
    }
}

/// It's the same glass while the banner fades out.
#[test]
fn egl_glass_of_a_closing_banner_stays_the_same() {
    let mut s = scene(false, r#"glass "window";"#);
    let (popup, xdg_surface, surface) = open_banner(&mut s, BANNER_W);
    s.settle();
    let open = draw(&mut s);

    let start = s.stop_clock();
    popup.destroy();
    xdg_surface.destroy();
    surface.destroy();
    s.f.double_roundtrip(s.id);
    s.at(start, 0);
    let closing = draw(&mut s);
    let off = middle_apart(&open, &closing, BANNER_W);
    assert!(off <= 1, "off by {off}");

    s.at(start, 1000);
    let gone = draw(&mut s);
    let i = ((Y * W + X + 50) * 4) as usize;
    let wallpaper = stripes();
    let behind = [wallpaper[i + 2], wallpaper[i + 1], wallpaper[i]];
    assert_eq!(pixel(&gone, X + 50, Y), behind);
}

/// A notification comes in from the right, and ends at its place.
#[test]
fn egl_a_notification_slides_in() {
    let mut s = scene(false, "");
    s.settle();
    let before = draw(&mut s);
    let start = s.stop_clock();
    map_popup(&mut s, "porcelain-notice", BANNER_W, [0, 0, 0, 255]);
    s.frame();

    let y = Y + BANNER_H / 2;
    let (left, right) = (X - SHADOW, X + BANNER_W + SHADOW);
    let covered = |s: &mut Scene, x: i32| {
        let now = draw(s);
        apart(pixel(&now, x, y), pixel(&before, x, y)) > 0
    };
    s.at(start, 20);
    assert!(!covered(&mut s, left), "it starts at its place");
    assert!(covered(&mut s, right + 1), "it doesn't come from the right");
    s.at(start, 1000);
    assert!(covered(&mut s, left));
    assert!(!covered(&mut s, right + 1));
}
