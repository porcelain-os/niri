//! Porcelain: tests for compositor-drawn title bars and minimize.
//!
//! Windows that use server-side decorations get a 36 px title bar above them. Windows that draw
//! their own (client-side decorations, or no decoration protocol at all, like GTK 4) don't.

use client::ClientId;
use insta::assert_snapshot;
use niri_config::Config;
use niri_ipc::WindowLayout;
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_server::Resource as _;
use smithay::utils::{Point, Size};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::Proxy as _;

use super::*;
use crate::layout::title_bar::{ControlsState, TitleBarButton, TitleBarHit};

/// Opens an 800 × 600 window on a 1920 × 1080 output, asking for `mode` decorations if any.
fn open_window(mode: Option<Mode>) -> (Fixture, ClientId, WlSurface) {
    let mut f = Fixture::with_porcelain_config(Config::default());
    f.add_output(1, (1920, 1080));

    let id = f.add_client();
    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    if let Some(mode) = mode {
        f.client(id).state.request_decoration(&surface, mode);
    }
    f.client(id).window(&surface).commit();
    f.roundtrip(id);

    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(800, 600);
    window.ack_last_and_commit();
    f.double_roundtrip(id);

    (f, id, surface)
}

fn only_window_layout(f: &mut Fixture) -> WindowLayout {
    let ws = f.niri().layout.active_workspace().unwrap();
    let mut layouts = ws.tiles_with_ipc_layouts().map(|(_, layout)| layout);
    let layout = layouts.next().unwrap();
    assert!(layouts.next().is_none());
    layout
}

fn title_bar_hit(f: &mut Fixture, x: f64, y: f64) -> Option<TitleBarHit> {
    let output = f.niri_output(1);
    f.niri()
        .layout
        .title_bar_under(&output, Point::from((x, y)))
}

#[test]
fn server_side_window_gets_a_title_bar() {
    let (mut f, id, surface) = open_window(Some(Mode::ServerSide));

    // The app is told to leave decorations to us.
    let window = f.client(id).window(&surface);
    assert_eq!(window.decoration_mode, Some(Mode::ServerSide));

    // The tile is the window plus the bar on top, still centered on the output.
    let layout = only_window_layout(&mut f);
    assert_eq!(layout.window_size, (800, 600));
    assert_eq!(layout.tile_size, (800., 636.));
    assert_eq!(layout.window_offset_in_tile, (0., 36.));
    assert_eq!(layout.tile_pos_in_workspace_view, Some((560., 222.)));
}

#[test]
fn client_side_window_keeps_its_own_title_bar() {
    let (mut f, id, surface) = open_window(Some(Mode::ClientSide));

    // We honor the app's wish to draw its own decorations.
    let window = f.client(id).window(&surface);
    assert_eq!(window.decoration_mode, Some(Mode::ClientSide));

    let layout = only_window_layout(&mut f);
    assert_eq!(layout.tile_size, (800., 600.));
    assert_eq!(layout.window_offset_in_tile, (0., 0.));
    assert_eq!(title_bar_hit(&mut f, 960., 250.), None);
}

#[test]
fn window_without_decoration_protocol_has_no_title_bar() {
    // Like GTK 4 and libadwaita apps, which never use xdg-decoration.
    let (mut f, _, _) = open_window(None);

    let layout = only_window_layout(&mut f);
    assert_eq!(layout.tile_size, (800., 600.));
    assert_eq!(layout.window_offset_in_tile, (0., 0.));
}

#[test]
fn title_bar_hits() {
    let (mut f, _, _) = open_window(Some(Mode::ServerSide));

    // The bar spans x 560..1360 and y 222..258. Controls sit on the right, 28 px apart, the
    // close icon's center 18 px from the edge.
    let y = 240.;
    let button = |b| Some(TitleBarHit::Button(b));
    assert_eq!(
        title_bar_hit(&mut f, 1360. - 18., y),
        button(TitleBarButton::Close)
    );
    assert_eq!(
        title_bar_hit(&mut f, 1360. - 46., y),
        button(TitleBarButton::Maximize)
    );
    assert_eq!(
        title_bar_hit(&mut f, 1360. - 74., y),
        button(TitleBarButton::Minimize)
    );
    assert_eq!(title_bar_hit(&mut f, 960., y), Some(TitleBarHit::Drag));

    // The window itself is not the bar.
    assert_eq!(title_bar_hit(&mut f, 960., 300.), None);
    // Neither is the empty desktop.
    assert_eq!(title_bar_hit(&mut f, 100., 100.), None);
}

#[test]
fn a_window_that_belongs_to_another_only_has_an_x() {
    let (mut f, id, parent) = open_window(Some(Mode::ServerSide));
    let parent = f.client(id).window(&parent).xdg_toplevel.clone();

    // A dialog, 400 × 300. It opens centered over its parent: x 760..1160, y 372..708.
    let window = f.client(id).create_window();
    let dialog = window.surface.clone();
    window.set_parent(Some(&parent));
    f.client(id)
        .state
        .request_decoration(&dialog, Mode::ServerSide);
    f.client(id).window(&dialog).commit();
    f.roundtrip(id);
    let window = f.client(id).window(&dialog);
    window.attach_new_buffer();
    window.set_size(400, 300);
    window.ack_last_and_commit();
    f.double_roundtrip(id);
    f.niri_complete_animations();

    let y = 390.;
    let button = |b| Some(TitleBarHit::Button(b));
    let close = 1160. - 18.;
    assert_eq!(
        title_bar_hit(&mut f, close, y),
        button(TitleBarButton::Close)
    );
    // Where the others would be, it moves.
    for x in [close - 28., close - 56.] {
        assert_eq!(title_bar_hit(&mut f, x, y), Some(TitleBarHit::Drag));
    }

    // Two clicks don't maximize it.
    let _ = f.client(id).window(&dialog).recent_configures();
    move_pointer(&mut f, 960., y);
    for _ in 0..2 {
        left_button(&mut f, true);
        left_button(&mut f, false);
    }
    f.double_roundtrip(id);
    let configures = f.client(id).window(&dialog).format_recent_configures();
    assert!(!configures.contains("Maximized"), "{configures}");

    // On its own again, it has all of them.
    f.client(id).window(&dialog).set_parent(None);
    f.client(id).window(&dialog).commit();
    f.double_roundtrip(id);
    assert_eq!(
        title_bar_hit(&mut f, close - 56., y),
        button(TitleBarButton::Minimize)
    );
}

#[test]
fn maximized_window_keeps_its_title_bar() {
    let (mut f, id, surface) = open_window(Some(Mode::ServerSide));
    let _ = f.client(id).window(&surface).recent_configures();

    let niri = f.niri();
    let window = niri.layout.windows().next().unwrap().1.window.clone();
    niri.layout.toggle_maximized(&window);
    f.double_roundtrip(id);

    // The window gets the full height minus the bar and the gap around it.
    assert_snapshot!(
        f.client(id).window(&surface).format_recent_configures(),
        @"size: 1916 × 1040, bounds: 1888 × 1048, states: [TiledLeft, TiledRight, TiledTop, TiledBottom, Activated, Maximized]"
    );

    let window = f.client(id).window(&surface);
    window.set_size(1916, 1040);
    window.ack_last_and_commit();
    f.double_roundtrip(id);

    let layout = only_window_layout(&mut f);
    assert_eq!(layout.tile_size, (1916., 1076.));
    assert_eq!(layout.window_offset_in_tile, (0., 36.));
}

#[test]
fn fullscreen_window_has_no_title_bar() {
    let (mut f, id, surface) = open_window(Some(Mode::ServerSide));
    let _ = f.client(id).window(&surface).recent_configures();

    let niri = f.niri();
    let window = niri.layout.windows().next().unwrap().1.window.clone();
    niri.layout.set_fullscreen(&window, true);
    f.double_roundtrip(id);

    // Fullscreen gets the whole output.
    assert_snapshot!(
        f.client(id).window(&surface).format_recent_configures(),
        @"size: 1920 × 1080, bounds: 1888 × 1048, states: [TiledLeft, TiledRight, TiledTop, TiledBottom, Activated, Fullscreen]"
    );

    let window = f.client(id).window(&surface);
    window.set_size(1920, 1080);
    window.ack_last_and_commit();
    f.double_roundtrip(id);

    let layout = only_window_layout(&mut f);
    assert_eq!(layout.tile_size, (1920., 1080.));
    assert_eq!(layout.window_offset_in_tile, (0., 0.));
}

#[test]
fn porcelain_config_section_parses() {
    let config = Config::parse_mem("porcelain { dark-mode; reduce-transparency; }").unwrap();
    assert!(config.porcelain.dark_mode);
    assert!(config.porcelain.reduce_transparency);

    // Light mode with glass is the default.
    let config = Config::default();
    assert!(!config.porcelain.dark_mode);
    assert!(!config.porcelain.reduce_transparency);
}

// Minimize.

/// Opens another 800 × 600 window from client `id` and returns its surface.
fn open_another_window(f: &mut Fixture, id: ClientId) -> WlSurface {
    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    window.commit();
    f.roundtrip(id);

    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(800, 600);
    window.ack_last_and_commit();
    f.double_roundtrip(id);
    surface
}

fn mapped_window(f: &mut Fixture, surface: &WlSurface) -> smithay::desktop::Window {
    let niri = f.niri();
    niri.layout
        .windows()
        .map(|(_, mapped)| mapped)
        .find(|mapped| {
            mapped.toplevel().wl_surface().id().protocol_id() == surface.id().protocol_id()
        })
        .unwrap()
        .window
        .clone()
}

fn is_minimized(f: &mut Fixture, window: &smithay::desktop::Window) -> bool {
    use crate::layout::LayoutElement as _;
    f.niri()
        .layout
        .windows()
        .find(|(_, mapped)| mapped.window == *window)
        .unwrap()
        .1
        .is_minimized()
}

fn focused(f: &mut Fixture) -> Option<smithay::desktop::Window> {
    f.niri().layout.focus().map(|mapped| mapped.window.clone())
}

#[test]
fn minimize_hides_the_window_and_activation_restores_it() {
    let (mut f, id, first) = open_window(Some(Mode::ServerSide));
    let second = open_another_window(&mut f, id);
    let first = mapped_window(&mut f, &first);
    let second = mapped_window(&mut f, &second);
    assert_eq!(focused(&mut f), Some(second.clone()));

    f.niri().layout.minimize_window(&second);
    f.double_roundtrip(id);

    // Focus moves to the window below, and the minimized one can't be clicked.
    assert!(is_minimized(&mut f, &second));
    assert_eq!(focused(&mut f), Some(first.clone()));
    let output = f.niri_output(1);
    let under = f
        .niri()
        .layout
        .window_under(&output, Point::from((960., 540.)))
        .map(|(mapped, _)| mapped.window.clone());
    assert_eq!(under, Some(first.clone()));

    // It still exists for Alt+Tab, the dock and IPC.
    assert_eq!(f.niri().layout.windows().count(), 2);

    // Activating it (Alt+Tab, the dock) brings it back on top, focused.
    f.niri().layout.activate_window(&second);
    f.double_roundtrip(id);
    assert!(!is_minimized(&mut f, &second));
    assert_eq!(focused(&mut f), Some(second));
}

#[test]
fn minimizing_the_only_window_leaves_nothing_focused() {
    let (mut f, id, surface) = open_window(Some(Mode::ServerSide));
    let window = mapped_window(&mut f, &surface);

    f.niri().layout.minimize_window(&window);
    f.double_roundtrip(id);

    assert!(is_minimized(&mut f, &window));
    assert_eq!(focused(&mut f), None);

    // A new window takes focus as usual.
    let new = open_another_window(&mut f, id);
    let new = mapped_window(&mut f, &new);
    assert_eq!(focused(&mut f), Some(new));
    assert!(is_minimized(&mut f, &window));
}

#[test]
fn minimizing_a_maximized_window_restores_it_floating() {
    let (mut f, id, surface) = open_window(Some(Mode::ServerSide));
    let window = mapped_window(&mut f, &surface);

    f.niri().layout.toggle_maximized(&window);
    f.double_roundtrip(id);
    let w = f.client(id).window(&surface);
    w.set_size(1920, 1044);
    w.ack_last_and_commit();
    f.double_roundtrip(id);

    f.niri().layout.minimize_window(&window);
    f.double_roundtrip(id);
    assert!(is_minimized(&mut f, &window));

    f.niri().layout.activate_window(&window);
    f.double_roundtrip(id);
    assert!(!is_minimized(&mut f, &window));
    let layout = only_window_layout(&mut f);
    assert_eq!(layout.pos_in_scrolling_layout, None, "window should float");
}

#[test]
fn app_minimize_button_minimizes() {
    // An app's own (client-side) minimize button sends xdg_toplevel.set_minimized.
    let (mut f, id, surface) = open_window(Some(Mode::ClientSide));
    let window = mapped_window(&mut f, &surface);

    f.client(id).window(&surface).xdg_toplevel.set_minimized();
    f.double_roundtrip(id);

    assert!(is_minimized(&mut f, &window));
    assert_eq!(focused(&mut f), None);
}

// Hover and press.

fn move_pointer(f: &mut Fixture, x: f64, y: f64) {
    use smithay::input::pointer::MotionEvent;
    use smithay::utils::SERIAL_COUNTER;

    let state = f.niri_state();
    state.niri.pointer_visibility = crate::niri::PointerVisibility::Visible;
    let pointer = state.niri.seat.get_pointer().unwrap();
    let event = MotionEvent {
        location: Point::from((x, y)),
        serial: SERIAL_COUNTER.next_serial(),
        time: 0,
    };
    pointer.motion(state, None, &event);
    state.update_title_bar_hover();
}

fn left_button(f: &mut Fixture, pressed: bool) {
    use smithay::backend::input::ButtonState;
    use smithay::input::pointer::ButtonEvent;
    use smithay::utils::SERIAL_COUNTER;

    const BTN_LEFT: u32 = 0x110;
    let state = f.niri_state();
    let pointer = state.niri.seat.get_pointer().unwrap();
    let serial = SERIAL_COUNTER.next_serial();
    if pressed {
        let window = state.niri.window_under_cursor().unwrap().window.clone();
        assert!(state.on_title_bar_press(&window, BTN_LEFT, serial));
    } else {
        let event = ButtonEvent {
            button: BTN_LEFT,
            state: ButtonState::Released,
            serial,
            time: 0,
        };
        pointer.button(state, &event);
        pointer.frame(state);
    }
}

fn controls(f: &mut Fixture) -> ControlsState {
    use crate::layout::LayoutElement as _;
    f.niri()
        .layout
        .windows()
        .next()
        .unwrap()
        .1
        .title_bar_controls()
}

#[test]
fn hovering_a_control_highlights_it() {
    let (mut f, _, _) = open_window(Some(Mode::ServerSide));
    let y = 240.;

    move_pointer(&mut f, 1360. - 18., y);
    assert_eq!(controls(&mut f).hovered, Some(TitleBarButton::Close));

    move_pointer(&mut f, 1360. - 74., y);
    assert_eq!(controls(&mut f).hovered, Some(TitleBarButton::Minimize));

    // The title area and the window body highlight nothing.
    move_pointer(&mut f, 960., y);
    assert_eq!(controls(&mut f), ControlsState::default());
    move_pointer(&mut f, 960., 400.);
    assert_eq!(controls(&mut f), ControlsState::default());
}

#[test]
fn pressing_a_control_acts_on_release() {
    let (mut f, id, surface) = open_window(Some(Mode::ServerSide));
    let _ = f.client(id).window(&surface).recent_configures();
    let y = 240.;

    // Press maximize: it looks pressed.
    move_pointer(&mut f, 1360. - 46., y);
    left_button(&mut f, true);
    let held = ControlsState {
        hovered: Some(TitleBarButton::Maximize),
        pressed: Some(TitleBarButton::Maximize),
    };
    assert_eq!(controls(&mut f), held);

    // Release on it: the window maximizes, and nothing stays pressed.
    left_button(&mut f, false);
    f.double_roundtrip(id);
    assert_eq!(controls(&mut f).pressed, None);
    let configures = f.client(id).window(&surface).format_recent_configures();
    assert!(configures.contains("Maximized"), "{configures}");
}

#[test]
fn sliding_off_a_pressed_control_cancels_it() {
    let (mut f, id, surface) = open_window(Some(Mode::ServerSide));
    let _ = f.client(id).window(&surface).recent_configures();
    let y = 240.;

    move_pointer(&mut f, 1360. - 46., y);
    left_button(&mut f, true);

    // Slide to the title: maximize no longer looks pressed.
    move_pointer(&mut f, 960., y);
    assert_eq!(controls(&mut f).hovered, None);
    assert_eq!(controls(&mut f).pressed, Some(TitleBarButton::Maximize));

    // Releasing there does nothing.
    left_button(&mut f, false);
    f.double_roundtrip(id);
    assert_eq!(controls(&mut f), ControlsState::default());
    let configures = f.client(id).window(&surface).format_recent_configures();
    assert!(!configures.contains("Maximized"), "{configures}");
}

// Dragging by the title bar.

#[test]
fn dragging_the_title_bar_keeps_the_grab_point() {
    let (mut f, id, _) = open_window(Some(Mode::ServerSide));
    let output = f.niri_output(1);
    let window = f.niri().layout.windows().next().unwrap().1.window.clone();

    // Grab the bar 8 px from its top (the window itself starts 36 px down), and move right.
    let start = Point::from((960., 230.));
    let layout = &mut f.niri().layout;
    assert!(layout.interactive_move_begin(window.clone(), &output, start));
    for step in 1..=4 {
        let delta: Point<f64, smithay::utils::Logical> = Point::from((25., 0.));
        let pos = start + Point::from((25. * f64::from(step), 0.));
        f.niri()
            .layout
            .interactive_move_update(&window, delta, output.clone(), pos);
        // Let the window slide to where the move puts it, as it would on screen.
        f.niri_complete_animations();
    }
    f.niri().layout.interactive_move_end(&window);
    f.double_roundtrip(id);
    f.niri_complete_animations();

    // The window moved with the pointer and nothing else: it didn't jump to put the window's
    // top edge under the pointer.
    let layout = only_window_layout(&mut f);
    let (x, y) = layout.tile_pos_in_workspace_view.unwrap();
    assert!(x > 600., "moved right: {x}");
    assert_eq!(y, 222.);
}

// Resizing from the edges.

#[test]
fn the_band_around_a_window_resizes_it() {
    use smithay::input::pointer::MotionEvent;
    use smithay::utils::SERIAL_COUNTER;

    const BTN_LEFT: u32 = 0x110;
    let (mut f, _, _) = open_window(Some(Mode::ServerSide));

    // Just outside the right edge (the tile spans x 560..1360): the band is under the pointer.
    move_pointer(&mut f, 1363., 500.);
    let state = f.niri_state();
    let edges = state
        .niri
        .resize_band_hover
        .as_ref()
        .map(|(_, edges)| *edges);
    assert_eq!(edges, Some(crate::utils::ResizeEdge::RIGHT));

    // Press there and drag 100 px right.
    assert!(state.on_resize_band_press(BTN_LEFT, SERIAL_COUNTER.next_serial()));
    let pointer = state.niri.seat.get_pointer().unwrap();
    for x in [1393., 1423., 1463.] {
        let event = MotionEvent {
            location: Point::from((x, 500.)),
            serial: SERIAL_COUNTER.next_serial(),
            time: 0,
        };
        pointer.motion(state, None, &event);
    }
    // The app is asked to be 100 px wider.
    {
        use crate::layout::LayoutElement as _;
        let mapped = state.niri.layout.windows().next().unwrap().1;
        assert_eq!(mapped.requested_size(), Some(Size::from((900, 600))));
    }
    left_button(&mut f, false);
    assert!(!f.niri_state().niri.seat.get_pointer().unwrap().is_grabbed());
}

#[test]
fn the_window_body_is_not_the_band() {
    let (mut f, _, _) = open_window(Some(Mode::ServerSide));
    move_pointer(&mut f, 960., 500.);
    assert!(f.niri_state().niri.resize_band_hover.is_none());
    // Far outside isn't either.
    move_pointer(&mut f, 1380., 500.);
    assert!(f.niri_state().niri.resize_band_hover.is_none());
}

/// Moves the pointer the way real input does: the surface under it gets pointer focus.
fn move_cursor(f: &mut Fixture, x: f64, y: f64) {
    let state = f.niri_state();
    state.niri.pointer_visibility = crate::niri::PointerVisibility::Visible;
    state.move_cursor(Point::from((x, y)));
    state.update_title_bar_hover();
}

fn cursor(f: &mut Fixture) -> smithay::input::pointer::CursorImageStatus {
    f.niri_state().niri.cursor_manager.cursor_image().clone()
}

#[test]
fn leaving_the_band_inside_a_window_restores_the_apps_cursor() {
    use smithay::input::pointer::{CursorIcon, CursorImageStatus};
    use smithay::input::SeatHandler as _;

    let (mut f, _, surface) = open_window(Some(Mode::ServerSide));

    // The window's surface spans x 560..1360. On it, the app asks for a text cursor.
    move_cursor(&mut f, 700., 500.);
    let state = f.niri_state();
    let under = state.niri.pointer_contents.surface.as_ref();
    let under = under.map(|(s, _)| s.id().protocol_id());
    assert_eq!(under, Some(surface.id().protocol_id()));
    let seat = state.niri.seat.clone();
    state.cursor_image(&seat, CursorImageStatus::Named(CursorIcon::Text));
    assert_eq!(cursor(&mut f), CursorImageStatus::Named(CursorIcon::Text));

    // 1 px inside the left edge is still the band (and still the app's surface).
    move_cursor(&mut f, 561., 500.);
    assert_eq!(
        cursor(&mut f),
        CursorImageStatus::Named(CursorIcon::WResize)
    );

    // Back into the window: the app's cursor, not the resize cursor. The pointer never left the
    // app's surface, so the app doesn't ask for its cursor again.
    move_cursor(&mut f, 600., 500.);
    assert!(f.niri_state().niri.resize_band_hover.is_none());
    assert_eq!(cursor(&mut f), CursorImageStatus::Named(CursorIcon::Text));
}

#[test]
fn the_band_shows_the_resize_cursor_whatever_the_app_asks() {
    use smithay::input::pointer::{CursorIcon, CursorImageStatus};
    use smithay::input::SeatHandler as _;

    let (mut f, _, _) = open_window(Some(Mode::ServerSide));
    move_cursor(&mut f, 561., 500.);
    let state = f.niri_state();
    let seat = state.niri.seat.clone();
    state.cursor_image(&seat, CursorImageStatus::Named(CursorIcon::Text));
    assert_eq!(
        cursor(&mut f),
        CursorImageStatus::Named(CursorIcon::WResize)
    );
}

#[test]
fn leaving_the_band_onto_nothing_shows_the_default_cursor() {
    use smithay::input::pointer::CursorImageStatus;

    let (mut f, _, _) = open_window(Some(Mode::ServerSide));
    move_cursor(&mut f, 557., 500.);
    assert!(f.niri_state().niri.resize_band_hover.is_some());
    move_cursor(&mut f, 400., 500.);
    assert!(f.niri_state().niri.resize_band_hover.is_none());
    assert_eq!(cursor(&mut f), CursorImageStatus::default_named());
}
