//! Porcelain: a floating window's title bar always stays where the mouse can reach it, like on
//! macOS. It can't end up behind the top bar or the dock: let go of it there and it glides back.

use std::time::Duration;

use client::{ClientId, LayerConfigureProps, LayerMargin};
use niri_config::Config;
use niri_ipc::PositionChange;
use smithay::output::{Mode as OutputMode, Scale};
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;
use smithay::utils::{Logical, Point, Size};
use wayland_client::protocol::wl_surface::WlSurface;

use super::*;
use crate::layout::title_bar;

/// The top bar's height, as the shell reserves it.
const BAR: f64 = 30.;
/// The dock's reserved height: 60 px tall, 12 px above the screen's edge.
const DOCK: f64 = 60. + 12.;
/// The title bar's height.
const TITLE: f64 = title_bar::HEIGHT;

/// The top of the working area: just below the top bar.
const TOP: f64 = BAR;
/// The bottom of the working area: just above the dock.
const BOTTOM: f64 = 1080. - DOCK;

pub(super) fn add_layer(f: &mut Fixture, id: ClientId, props: LayerConfigureProps) -> WlSurface {
    let layer = f.client(id).create_layer(None, Layer::Top, "");
    let surface = layer.surface.clone();
    layer.set_configure_props(props);
    layer.commit();
    f.roundtrip(id);

    let layer = f.client(id).layer(&surface);
    layer.attach_new_buffer();
    let size = props.size.unwrap();
    layer.set_size(size.0.max(1) as u16, size.1 as u16);
    layer.ack_last_and_commit();
    f.double_roundtrip(id);
    surface
}

/// A 1920 × 1080 screen with a top bar and a dock that reserve their space, and one window of
/// `w` × `h` with a Porcelain title bar.
fn desktop_with_window(w: u16, h: u16) -> (Fixture, ClientId, WlSurface) {
    let mut f = Fixture::with_porcelain_config(Config::default());
    f.add_output(1, (1920, 1080));

    let shell = f.add_client();
    let _bar = add_layer(
        &mut f,
        shell,
        LayerConfigureProps {
            anchor: Some(Anchor::Left | Anchor::Right | Anchor::Top),
            size: Some((0, BAR as u32)),
            exclusive_zone: Some(BAR as i32),
            ..Default::default()
        },
    );
    let _dock = add_layer(
        &mut f,
        shell,
        LayerConfigureProps {
            anchor: Some(Anchor::Bottom),
            size: Some((400, 60)),
            margin: Some(LayerMargin {
                bottom: 12,
                ..Default::default()
            }),
            exclusive_zone: Some(60),
            ..Default::default()
        },
    );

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
    f.double_roundtrip(id);
    f.niri_complete_animations();

    (f, id, surface)
}

/// Where the window's tile is drawn on screen (its title bar's top left corner), animations
/// included.
fn drawn_pos(f: &mut Fixture) -> Point<f64, Logical> {
    let ws = f.niri().layout.active_workspace().unwrap();
    let mut tiles = ws.tiles_with_render_positions();
    let (_, pos, _) = tiles.next().unwrap();
    assert!(tiles.next().is_none());
    pos
}

fn tile_size(f: &mut Fixture) -> Size<f64, Logical> {
    let ws = f.niri().layout.active_workspace().unwrap();
    ws.tiles().next().unwrap().tile_size()
}

/// Drags the window by its title bar by `by`, in steps, and lets go.
fn drag_by(f: &mut Fixture, by: Point<f64, Logical>) {
    let output = f.niri_output(1);
    let window = f.niri().layout.windows().next().unwrap().1.window.clone();
    let start = drawn_pos(f) + Point::from((100., TITLE / 2.));

    let layout = &mut f.niri().layout;
    assert!(layout.interactive_move_begin(window.clone(), &output, start));
    let steps = 10;
    for step in 1..=steps {
        let delta = by.downscale(f64::from(steps));
        let pos = start + by.downscale(f64::from(steps)).upscale(f64::from(step));
        f.niri()
            .layout
            .interactive_move_update(&window, delta, output.clone(), pos);
        f.niri_complete_animations();
    }
    f.niri().layout.interactive_move_end(&window);
}

#[test]
fn a_new_window_opens_inside_the_working_area() {
    let (mut f, _, _) = desktop_with_window(800, 600);
    let pos = drawn_pos(&mut f);
    let size = tile_size(&mut f);
    assert_eq!(size.h, 600. + TITLE);
    assert!(TOP <= pos.y && pos.y + size.h <= BOTTOM, "{pos:?}");
}

#[test]
fn let_go_behind_the_top_bar_it_glides_back_below_it() {
    let (mut f, _, _) = desktop_with_window(800, 600);
    let start = drawn_pos(&mut f);

    // Drag it 500 px up: the title bar ends up far behind the top bar.
    drag_by(&mut f, Point::from((0., -500.)));

    // It doesn't jump: on letting go it is still drawn where it was dropped...
    let dropped = drawn_pos(&mut f);
    assert!((dropped.y - (start.y - 500.)).abs() < 1., "{dropped:?}");

    // ...and glides down, on the window-movement animation (calm glide).
    let niri = f.niri();
    let now = niri.clock.now_unadjusted() + Duration::from_millis(80);
    niri.clock.set_unadjusted(now);
    niri.advance_animations();
    let midway = drawn_pos(&mut f);
    assert!(dropped.y < midway.y && midway.y < TOP, "{midway:?}");

    f.niri_complete_animations();
    let end = drawn_pos(&mut f);
    assert_eq!(end.y, TOP, "the title bar sits right below the top bar");
    assert_eq!(end.x, start.x, "only up and down changed");
}

#[test]
fn let_go_behind_the_dock_it_glides_back_above_it() {
    let (mut f, _, _) = desktop_with_window(800, 600);

    // Drag it 1000 px down: the title bar ends up behind the dock, or off screen.
    drag_by(&mut f, Point::from((0., 1000.)));
    f.niri_complete_animations();

    let end = drawn_pos(&mut f);
    assert_eq!(
        end.y,
        BOTTOM - TITLE,
        "the whole title bar shows above the dock"
    );
}

#[test]
fn a_window_lower_than_the_dock_but_with_its_title_bar_clear_stays() {
    let (mut f, _, _) = desktop_with_window(800, 600);
    let start = drawn_pos(&mut f);

    // The body may go behind the dock and off screen, as on macOS; the title bar is clear.
    let by = BOTTOM - TITLE - 10. - start.y;
    drag_by(&mut f, Point::from((0., by)));
    f.niri_complete_animations();

    let end = drawn_pos(&mut f);
    assert!((end.y - (BOTTOM - TITLE - 10.)).abs() < 1., "{end:?}");
}

#[test]
fn a_window_taller_than_the_screen_hangs_from_below_the_top_bar() {
    let (mut f, _, _) = desktop_with_window(800, 1400);
    assert_eq!(drawn_pos(&mut f).y, TOP);

    drag_by(&mut f, Point::from((0., -300.)));
    f.niri_complete_animations();
    assert_eq!(drawn_pos(&mut f).y, TOP);
}

#[test]
fn keyboard_moves_stop_with_the_title_bar_reachable() {
    let (mut f, _, _) = desktop_with_window(800, 600);

    f.niri().layout.move_floating_window(
        None,
        PositionChange::AdjustFixed(0.),
        PositionChange::AdjustFixed(-2000.),
        true,
    );
    f.niri_complete_animations();
    assert_eq!(drawn_pos(&mut f).y, TOP);

    f.niri().layout.move_floating_window(
        None,
        PositionChange::AdjustFixed(0.),
        PositionChange::AdjustFixed(4000.),
        true,
    );
    f.niri_complete_animations();
    assert_eq!(drawn_pos(&mut f).y, BOTTOM - TITLE);
}

#[test]
fn a_smaller_screen_keeps_the_title_bar_reachable() {
    let (mut f, shell, _) = desktop_with_window(800, 600);

    // Put the window at the bottom, title bar just above the dock.
    f.niri().layout.move_floating_window(
        None,
        PositionChange::AdjustFixed(0.),
        PositionChange::AdjustFixed(4000.),
        false,
    );
    f.niri_complete_animations();

    // The resolution drops to 1280 × 720 at 1.5× scale: 853 × 480 logical pixels.
    let output = f.niri_output(1);
    let mode = OutputMode {
        size: (1280, 720).into(),
        refresh: 60_000,
    };
    output.change_current_state(Some(mode), None, Some(Scale::Fractional(1.5)), None);
    f.niri().output_resized(&output);
    f.double_roundtrip(shell);
    f.niri_complete_animations();

    let pos = drawn_pos(&mut f);
    let bottom = 480. - DOCK;
    assert!(TOP <= pos.y, "{pos:?}");
    assert!(pos.y + TITLE <= bottom + 1., "{pos:?}");
}
