//! Porcelain: which window is in front when one is maximized.
//!
//! Maximized windows live in niri's tiled layout, below the floating windows. To the user all are
//! just windows: the focused one is in front, maximized or not.

use smithay::backend::renderer::element::Element as _;
use smithay::desktop::Window;
use smithay::utils::{Logical, Point, Scale};

use super::porcelain_jitter::{scene_with_two_windows, Scene};
use crate::render_helpers::{RenderCtx, RenderTarget};

/// A point that A, B and C all cover.
const MIDDLE: Point<f64, Logical> = Point::new(960., 540.);

/// Three windows over each other, A in front: A, C, B.
fn three_windows() -> (Scene, Window, Window, Window) {
    let (mut scene, a, b) = scene_with_two_windows();
    let c = scene.open(500, 400);
    settle(&mut scene);
    scene.f.niri().layout.activate_window(&a);
    settle(&mut scene);
    check(&mut scene, &[&a, &c, &b]);
    (scene, a, b, c)
}

fn settle(scene: &mut Scene) {
    for _ in 0..30 {
        scene.frame();
    }
}

fn focused(scene: &mut Scene) -> Window {
    scene.f.niri().layout.focus().unwrap().window.clone()
}

/// Checks that the windows are stacked in this order, the front one first: as listed, as drawn, and
/// for the mouse.
#[track_caller]
fn check(scene: &mut Scene, expected: &[&Window]) {
    let ws = scene.f.niri().layout.active_workspace().unwrap();
    let listed: Vec<_> = ws
        .tiles_with_render_positions()
        .filter(|(_, _, visible)| *visible)
        .map(|(tile, _, _)| tile.window().window.clone())
        .collect();
    assert!(listed.iter().eq(expected.iter().copied()), "listed");

    // While a window changes size, the mouse already goes by its new size.
    let resizing = ws.tiles().any(|tile| tile.resize_animation().is_some());
    if !resizing {
        let (under, _) = ws.window_under(MIDDLE).unwrap();
        assert!(under.window == *expected[0], "under the mouse");
    }

    // The window's own surface among what is drawn, front to back.
    let sizes: Vec<_> = ws
        .tiles_with_render_positions()
        .map(|(tile, pos, _)| (tile.window().window.clone(), pos, tile))
        .filter(|(_, _, tile)| tile.resize_animation().is_none())
        .map(|(window, pos, tile)| {
            let loc = pos + tile.window_loc();
            let size = tile.window_size();
            (
                window,
                loc.to_i32_round::<i32>(),
                size.to_i32_round::<i32>(),
            )
        })
        .collect();
    let output = scene.f.niri_output(1);
    let state = scene.f.niri_state();
    state.niri.update_render_elements(Some(&output));
    let niri = &state.niri;
    let drawn: Vec<_> = state
        .backend
        .headless()
        .with_primary_renderer(|renderer| {
            let ctx = RenderCtx {
                renderer,
                target: RenderTarget::Output,
                xray: None,
            };
            niri.render_to_vec(ctx, &output, false)
                .iter()
                .map(|elem| elem.geometry(Scale::from(1.)))
                .collect::<Vec<_>>()
        })
        .unwrap();
    let mut places = Vec::new();
    for window in expected {
        let Some((_, loc, size)) = sizes.iter().find(|(w, _, _)| w == *window) else {
            // It is changing size, so its surface isn't drawn as is.
            continue;
        };
        let place = drawn.iter().position(|geo| {
            (geo.loc.x, geo.loc.y) == (loc.x, loc.y) && (geo.size.w, geo.size.h) == (size.w, size.h)
        });
        places.push(place.expect("the window must be drawn"));
    }
    assert!(places.is_sorted(), "drawn: {places:?}");
}

#[test]
fn a_maximized_window_stays_in_front_all_the_way() {
    for lag in [0, 8] {
        let (mut scene, a, b, c) = three_windows();
        scene.app(&a).lag = lag;

        scene.f.niri().layout.toggle_maximized(&a);
        for _ in 0..40 {
            check(&mut scene, &[&a, &c, &b]);
            scene.frame();
        }
        assert!(focused(&mut scene) == a);

        scene.f.niri().layout.toggle_maximized(&a);
        for _ in 0..40 {
            check(&mut scene, &[&a, &c, &b]);
            scene.frame();
        }
        assert!(focused(&mut scene) == a);
    }
}

#[test]
fn a_window_brought_back_comes_in_front_of_the_maximized_one_alone() {
    let (mut scene, a, b, c) = three_windows();
    scene.f.niri().layout.toggle_maximized(&a);
    settle(&mut scene);

    scene.f.niri().layout.activate_window(&b);
    check(&mut scene, &[&b, &a, &c]);
    settle(&mut scene);
    check(&mut scene, &[&b, &a, &c]);

    // Clicking the maximized window covers it again.
    scene.f.niri().layout.activate_window(&a);
    check(&mut scene, &[&a, &b, &c]);

    // Restoring it from behind another window's back changes nothing for the others.
    scene.f.niri().layout.activate_window(&c);
    check(&mut scene, &[&c, &a, &b]);
}

#[test]
fn a_new_window_opens_in_front_of_the_maximized_one() {
    let (mut scene, a, b, c) = three_windows();
    scene.f.niri().layout.toggle_maximized(&a);
    settle(&mut scene);
    let d = scene.open(600, 500);
    settle(&mut scene);
    check(&mut scene, &[&d, &a, &c, &b]);
    assert!(focused(&mut scene) == d);
}

#[test]
fn the_maximized_window_gets_the_focus_back() {
    // From a window that is minimized.
    let (mut scene, a, b, c) = three_windows();
    scene.f.niri().layout.toggle_maximized(&a);
    settle(&mut scene);
    scene.f.niri().layout.activate_window(&b);
    settle(&mut scene);
    scene.f.niri().layout.minimize_window(&b);
    settle(&mut scene);
    assert!(focused(&mut scene) == a);
    check(&mut scene, &[&a, &c]);

    // From a window that closes.
    scene.f.niri().layout.activate_window(&c);
    settle(&mut scene);
    check(&mut scene, &[&c, &a]);
    let app = scene.app(&c);
    let (id, surface) = (app.id, app.surface.clone());
    scene.apps.retain(|app| app.window != c);
    let window = scene.f.client(id).window(&surface);
    window.attach_null();
    window.commit();
    scene.f.double_roundtrip(id);
    settle(&mut scene);
    assert!(focused(&mut scene) == a);
    check(&mut scene, &[&a]);
}

#[test]
fn a_dialog_stays_in_front_of_its_maximized_window() {
    let (mut scene, a, b, c) = three_windows();
    let app = scene.app(&a);
    let (id, surface) = (app.id, app.surface.clone());
    let dialog = scene.open_dialog(id, &surface, 300, 200);
    settle(&mut scene);

    scene.f.niri().layout.activate_window(&a);
    scene.f.niri().layout.toggle_maximized(&a);
    settle(&mut scene);
    check(&mut scene, &[&dialog, &a, &c, &b]);

    scene.f.niri().layout.activate_window(&b);
    check(&mut scene, &[&b, &dialog, &a, &c]);
    scene.f.niri().layout.activate_window(&a);
    check(&mut scene, &[&dialog, &a, &b, &c]);
}

#[test]
fn the_last_maximized_window_is_in_front_of_the_others() {
    let (mut scene, a, b, c) = three_windows();
    scene.f.niri().layout.toggle_maximized(&a);
    settle(&mut scene);
    scene.f.niri().layout.activate_window(&b);
    scene.f.niri().layout.toggle_maximized(&b);
    for _ in 0..40 {
        check(&mut scene, &[&b, &a, &c]);
        scene.frame();
    }
    scene.f.niri().layout.toggle_maximized(&b);
    for _ in 0..40 {
        check(&mut scene, &[&b, &a, &c]);
        scene.frame();
    }
}
