//! Porcelain: tests for the floating-by-default layout.

use client::ClientId;
use insta::assert_snapshot;
use niri_config::Config;
use niri_ipc::WindowLayout;
use wayland_client::protocol::wl_surface::WlSurface;

use super::*;

/// Opens a window that picks `w` × `h` for itself on a 1920 × 1080 output.
fn open_window(config: Config, w: u16, h: u16) -> (Fixture, ClientId, WlSurface) {
    let mut f = Fixture::with_porcelain_config(config);
    f.add_output(1, (1920, 1080));

    let id = f.add_client();
    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    window.commit();
    f.roundtrip(id);

    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(w, h);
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

#[test]
fn new_window_floats_centered_at_its_own_size() {
    let mut f = Fixture::with_porcelain_config(Config::default());
    f.add_output(1, (1920, 1080));

    let id = f.add_client();
    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    window.commit();
    f.roundtrip(id);

    // The initial configure lets the app pick its size, bounded by the output.
    assert_snapshot!(
        f.client(id).window(&surface).format_recent_configures(),
        @"size: 0 × 0, bounds: 1920 × 1080, states: []"
    );

    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(800, 600);
    window.ack_last_and_commit();
    f.double_roundtrip(id);

    let layout = only_window_layout(&mut f);
    assert_eq!(layout.pos_in_scrolling_layout, None, "window should float");
    assert_eq!(layout.window_size, (800, 600));
    assert_eq!(layout.tile_pos_in_workspace_view, Some((560., 240.)));
}

#[test]
fn floating_by_default_false_tiles() {
    let config = Config::parse_mem("layout { floating-by-default false; }").unwrap();
    let (mut f, _, _) = open_window(config, 800, 600);

    let layout = only_window_layout(&mut f);
    assert_eq!(layout.pos_in_scrolling_layout, Some((1, 1)));
}

#[test]
fn open_floating_false_rule_tiles() {
    let config = Config::parse_mem("window-rule { open-floating false; }").unwrap();
    let (mut f, _, _) = open_window(config, 800, 600);

    let layout = only_window_layout(&mut f);
    assert_eq!(layout.pos_in_scrolling_layout, Some((1, 1)));
}
