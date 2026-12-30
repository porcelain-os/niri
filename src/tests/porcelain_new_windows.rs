//! Porcelain: a new window doesn't lie exactly over another one.

use smithay::desktop::Window;
use smithay::utils::{Logical, Point};

use super::porcelain_jitter::{scene_with_two_windows, Scene};
use crate::layout::title_bar::HEIGHT;

/// Where all windows are, by the order they were opened in.
fn places(scene: &mut Scene, windows: &[Window]) -> Vec<Point<f64, Logical>> {
    for _ in 0..30 {
        scene.frame();
    }
    let ws = scene.f.niri().layout.active_workspace().unwrap();
    let all: Vec<_> = ws.tiles_with_render_positions().collect();
    let place = |window: &Window| {
        let (_, pos, _) = all
            .iter()
            .find(|(tile, _, _)| tile.window().window == *window)
            .unwrap();
        *pos
    };
    windows.iter().map(place).collect()
}

#[test]
fn a_new_window_leaves_the_title_bar_of_the_one_below() {
    let (mut scene, _, _) = scene_with_two_windows();
    let windows: Vec<_> = (0..3).map(|_| scene.open(500, 400)).collect();
    let at = places(&mut scene, &windows);
    // One further each time, or more if something else is there already.
    for (below, above) in at.iter().zip(&at[1..]) {
        let away = *above - *below;
        assert!(away.x >= HEIGHT && away.x == away.y, "{at:?}");
        assert_eq!(away.x % HEIGHT, 0., "{at:?}");
    }

    // Where one was moved away, there is room again.
    let layout = &mut scene.f.niri().layout;
    layout.activate_window(&windows[0]);
    let middle = at[0];
    layout.move_floating_window(
        Some(&windows[0]),
        niri_ipc::PositionChange::AdjustFixed(-200.),
        niri_ipc::PositionChange::AdjustFixed(0.),
        false,
    );
    let new = scene.open(500, 400);
    assert_eq!(places(&mut scene, &[new])[0], middle);
}

#[test]
fn a_full_screen_starts_in_the_middle_again() {
    let (mut scene, _, _) = scene_with_two_windows();
    let first = scene.open(1700, 960);
    let second = scene.open(1700, 960);
    let third = scene.open(1700, 960);
    let at = places(&mut scene, &[first, second, third]);
    assert_eq!(at[2], at[0], "{at:?}");
    assert!(at.iter().all(|pos| pos.x >= 0. && pos.y >= 0.));
}
