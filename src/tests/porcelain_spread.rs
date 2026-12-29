//! Porcelain: the overview, where the windows of a desktop are spread out (`layout/spread.rs`).

use super::client::ClientId;
use super::porcelain_input::{button_event, key_event, motion_event};
use super::*;
use crate::utils::with_toplevel_role;

const BTN_LEFT: u32 = 0x110;
const KEY_ESC: u32 = 1;

fn open_window(f: &mut Fixture, id: ClientId, title: &str) {
    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    window.set_title(title);
    window.commit();
    f.roundtrip(id);
    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(800, 600);
    window.ack_last_and_commit();
    f.double_roundtrip(id);
    f.niri_complete_animations();
}

fn focused(f: &mut Fixture) -> String {
    let window = f.niri().layout.focus().unwrap();
    with_toplevel_role(window.toplevel(), |role| role.title.clone().unwrap())
}

fn move_to(f: &mut Fixture, x: f64, y: f64) {
    let pointer = f.niri().seat.get_pointer().unwrap();
    let now = pointer.current_location();
    f.niri_state()
        .process_input_event(motion_event(x - now.x, y - now.y));
}

fn click(f: &mut Fixture) {
    for pressed in [true, false] {
        f.niri_state()
            .process_input_event(button_event(BTN_LEFT, pressed));
    }
}

fn fixture() -> (Fixture, ClientId) {
    let mut f = Fixture::with_porcelain_config(niri_config::Config::default());
    f.add_output(1, (1920, 1080));
    let id = f.add_client();
    (f, id)
}

#[test]
fn a_click_chooses_a_window() {
    let (mut f, id) = fixture();
    // In the middle of the screen, one on the other.
    open_window(&mut f, id, "one");
    open_window(&mut f, id, "two");
    assert_eq!(focused(&mut f), "two");

    f.niri().layout.toggle_overview();
    f.niri_complete_animations();
    let under = |f: &mut Fixture, x: f64| {
        let output = f.niri_output(1);
        let mon = f.niri().layout.monitor_for_output(&output).unwrap();
        let (window, _) = mon.window_under((x, 540.).into())?;
        Some(with_toplevel_role(window.toplevel(), |role| {
            role.title.clone().unwrap()
        }))
    };
    // Now they are side by side.
    let sides = [500., 1400.].map(|x| under(&mut f, x).unwrap());
    assert_ne!(sides[0], sides[1]);
    let x = if sides[0] == "one" { 500. } else { 1400. };
    move_to(&mut f, x, 540.);
    click(&mut f);
    assert!(!f.niri().layout.is_overview_open());
    assert_eq!(focused(&mut f), "one");
    f.niri_complete_animations();
    assert_eq!(under(&mut f, 960.).unwrap(), "one");
}

#[test]
fn a_click_beside_the_windows_goes_back() {
    let (mut f, id) = fixture();
    open_window(&mut f, id, "one");
    f.niri().layout.toggle_overview();
    f.niri_complete_animations();
    move_to(&mut f, 5., 540.);
    click(&mut f);
    assert!(!f.niri().layout.is_overview_open());
    assert_eq!(focused(&mut f), "one");

    f.niri_complete_animations();
    f.niri().layout.toggle_overview();
    f.niri_state().refresh_and_flush_clients();
    f.niri_state().process_input_event(key_event(KEY_ESC, true));
    f.niri_state()
        .process_input_event(key_event(KEY_ESC, false));
    assert!(!f.niri().layout.is_overview_open());
}

#[test]
fn nothing_to_spread_on_an_empty_desktop() {
    let (mut f, id) = fixture();
    f.niri().layout.toggle_overview();
    assert!(!f.niri().layout.is_overview_open());
    f.niri().layout.overview_gesture_begin();
    assert!(!f.niri().layout.is_overview_open());
    assert!(!f.niri().layout.overview_gesture_end());

    open_window(&mut f, id, "one");
    f.niri().layout.toggle_overview();
    assert!(f.niri().layout.is_overview_open());
    // A new window is there to be used.
    open_window(&mut f, id, "two");
    assert!(!f.niri().layout.is_overview_open());
}

#[test]
fn the_window_under_the_mouse_has_a_ring() {
    let (mut f, id) = fixture();
    open_window(&mut f, id, "one");
    open_window(&mut f, id, "two");
    let rings = |f: &mut Fixture| {
        let output = f.niri_output(1);
        let niri = f.niri();
        niri.update_render_elements(Some(&output));
        niri.layout.monitor_for_output(&output).unwrap().rings()
    };
    move_to(&mut f, 500., 540.);
    assert!(rings(&mut f).is_empty());

    f.niri().layout.toggle_overview();
    f.niri_complete_animations();
    move_to(&mut f, 510., 540.);
    f.niri_complete_animations();
    let left = rings(&mut f);
    assert_eq!(left.len(), 1);
    assert!(left[0].contains((510., 540.)));

    move_to(&mut f, 1400., 540.);
    f.niri_complete_animations();
    move_to(&mut f, 1401., 540.);
    let right = rings(&mut f);
    assert_eq!(right.len(), 1);
    assert!(right[0].contains((1401., 540.)));
    assert!(!right[0].overlaps(left[0]));

    // Between the windows, and back on the desktop, there is none.
    move_to(&mut f, 5., 540.);
    f.niri_complete_animations();
    move_to(&mut f, 6., 540.);
    assert!(rings(&mut f).is_empty());
    move_to(&mut f, 500., 540.);
    f.niri().layout.toggle_overview();
    f.niri_complete_animations();
    assert!(rings(&mut f).is_empty());
}

#[test]
fn an_unseen_window_is_nowhere() {
    let config = r#"window-rule { match title="^hidden$"; unseen true; }"#;
    let mut f = Fixture::with_porcelain_config(niri_config::Config::parse_mem(config).unwrap());
    f.add_output(1, (1920, 1080));
    let id = f.add_client();
    open_window(&mut f, id, "one");
    open_window(&mut f, id, "hidden");
    assert_eq!(f.niri().layout.windows().count(), 1);
    assert_eq!(focused(&mut f), "one");
    // It closes like any other.
    let surface = f.client(id).state.windows.last().unwrap().surface.clone();
    f.client(id).window(&surface).attach_null();
    f.client(id).window(&surface).commit();
    f.double_roundtrip(id);
    assert_eq!(f.niri().layout.windows().count(), 1);
}
