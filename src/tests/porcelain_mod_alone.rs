//! Porcelain: `Mod { ... }` in the binds, for the Engine key pressed and let go of alone.

use std::time::{Duration, Instant};

use client::ClientId;
use smithay::reexports::wayland_protocols::ext::session_lock::v1::client::ext_session_lock_manager_v1::ExtSessionLockManagerV1;
use smithay::reexports::wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::KeyboardInteractivity;
use smithay::reexports::wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use wayland_client::protocol::wl_pointer::ButtonState;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;

use super::porcelain_input::{
    button_event, key_event, listen, scene, wheel_event, Scene, SharedApp,
};
use super::porcelain_password::{self, global, lock_screen, open_layer, press, written, Quiet};
use super::*;

// From linux/input-event-codes.h.
const KEY_LEFTCTRL: u32 = 29;
const KEY_A: u32 = 30;
const KEY_B: u32 = 48;
const KEY_LEFTALT: u32 = 56;
const KEY_LEFTMETA: u32 = 125;
const KEY_RIGHTMETA: u32 = 126;
const BTN_LEFT: u32 = 0x110;

/// It switches the overview, which is easy to see.
const OVERVIEW: &str = "binds { Mod { toggle-overview; }\n}";
/// It starts a program, like the search. The test opens the search itself.
const SEARCH: &str = "binds { Mod { spawn \"true\"; }\n}";

fn key(s: &mut Scene, code: u32, pressed: bool) {
    let event = key_event(code, pressed);
    s.f.niri_state().process_input_event(event);
}

/// Presses these keys and lets go of them. Returns whether the overview opened, and closes it.
fn opens(s: &mut Scene, codes: &[u32]) -> bool {
    press(&mut s.f, codes);
    let is_open = s.f.niri().layout.is_overview_open();
    if is_open {
        s.f.niri().layout.close_overview();
    }
    is_open
}

#[test]
fn it_acts_when_the_key_comes_up() {
    let mut s = scene(OVERVIEW);
    for code in [KEY_LEFTMETA, KEY_RIGHTMETA] {
        for open in [true, false] {
            key(&mut s, code, true);
            assert_eq!(s.f.niri().layout.is_overview_open(), !open);
            key(&mut s, code, false);
            assert_eq!(s.f.niri().layout.is_overview_open(), open);
        }
    }
    assert!(!opens(&mut s, &[KEY_LEFTALT]));

    let mut s = scene(&format!("input {{ mod-key \"Alt\"; }}\n{OVERVIEW}"));
    assert!(opens(&mut s, &[KEY_LEFTALT]));
    assert!(!opens(&mut s, &[KEY_LEFTMETA]));

    let mut s = scene("");
    assert!(!opens(&mut s, &[KEY_LEFTMETA]));
}

#[test]
fn not_when_it_was_held_for_something() {
    let mut s = scene(OVERVIEW);
    for codes in [
        [KEY_LEFTMETA, KEY_A],
        [KEY_A, KEY_LEFTMETA],
        [KEY_LEFTMETA, KEY_LEFTCTRL],
        [KEY_LEFTCTRL, KEY_LEFTMETA],
        [KEY_LEFTMETA, KEY_RIGHTMETA],
    ] {
        assert!(!opens(&mut s, &codes), "{codes:?}");
        // The other one comes up first.
        key(&mut s, codes[0], true);
        key(&mut s, codes[1], true);
        key(&mut s, codes[0], false);
        key(&mut s, codes[1], false);
        assert!(!s.f.niri().layout.is_overview_open(), "{codes:?}");
        assert!(opens(&mut s, &[KEY_LEFTMETA]), "the next time");
    }
    // A key that niri never saw go down.
    key(&mut s, KEY_LEFTMETA, true);
    key(&mut s, KEY_A, false);
    assert!(!s.f.niri().layout.is_overview_open());
    key(&mut s, KEY_LEFTMETA, false);
    assert!(!s.f.niri().layout.is_overview_open());

    let button = |s: &mut Scene, pressed| {
        let event = button_event(BTN_LEFT, pressed);
        s.f.niri_state().process_input_event(event);
    };
    // A click.
    key(&mut s, KEY_LEFTMETA, true);
    button(&mut s, true);
    button(&mut s, false);
    key(&mut s, KEY_LEFTMETA, false);
    assert!(!s.f.niri().layout.is_overview_open());
    // It comes up first.
    key(&mut s, KEY_LEFTMETA, true);
    button(&mut s, true);
    key(&mut s, KEY_LEFTMETA, false);
    button(&mut s, false);
    assert!(!s.f.niri().layout.is_overview_open());
    // During a drag, and when a drag ends.
    button(&mut s, true);
    assert!(!opens(&mut s, &[KEY_LEFTMETA]));
    key(&mut s, KEY_LEFTMETA, true);
    button(&mut s, false);
    key(&mut s, KEY_LEFTMETA, false);
    assert!(!s.f.niri().layout.is_overview_open());
    // The wheel.
    key(&mut s, KEY_LEFTMETA, true);
    s.f.niri_state().process_input_event(wheel_event());
    key(&mut s, KEY_LEFTMETA, false);
    assert!(!s.f.niri().layout.is_overview_open());

    assert!(opens(&mut s, &[KEY_LEFTMETA]), "the next time");
}

/// A virtual mouse that ends with a button down.
#[test]
fn a_button_does_not_stay_down() {
    let mut s = scene(OVERVIEW);
    let id = s.f.add_client();
    let manager: ZwlrVirtualPointerManagerV1 = global(&mut s.f, id);
    let mouse = manager.create_virtual_pointer(None, &s.f.client(id).qh, Quiet);
    mouse.button(0, BTN_LEFT, ButtonState::Pressed);
    mouse.frame();
    s.f.double_roundtrip(id);
    assert!(!opens(&mut s, &[KEY_LEFTMETA]));
    mouse.destroy();
    s.f.double_roundtrip(id);
    assert!(opens(&mut s, &[KEY_LEFTMETA]));
}

#[test]
fn not_when_shortcuts_rest() {
    let mut s = scene(OVERVIEW);
    let (_, _lock) = lock_screen(&mut s.f);
    assert!(!opens(&mut s, &[KEY_LEFTMETA]));

    let mut s = scene(OVERVIEW);
    porcelain_password::open(&mut s.f);
    assert!(!opens(&mut s, &[KEY_LEFTMETA]));

    // A game or a virtual machine asks for all keys.
    for (allow, works) in [("", false), ("allow-inhibiting=false", true)] {
        let config = OVERVIEW.replace("Mod {", &format!("Mod {allow} {{"));
        let mut s = scene(&config);
        let id = s.id;
        let manager: ZwpKeyboardShortcutsInhibitManagerV1 = global(&mut s.f, id);
        let seat: WlSeat = global(&mut s.f, id);
        let client = s.f.client(id);
        let surface = client.state.windows[0].surface.clone();
        let inhibitor = manager.inhibit_shortcuts(&surface, &seat, &client.qh, Quiet);
        s.f.double_roundtrip(id);
        assert_eq!(opens(&mut s, &[KEY_LEFTMETA]), works);
        inhibitor.destroy();
        s.f.double_roundtrip(id);
        assert!(opens(&mut s, &[KEY_LEFTMETA]));
    }
}

/// The search: something else that takes the keyboard.
fn open_search(s: &mut Scene) -> (ClientId, WlSurface, SharedApp) {
    let id = s.f.add_client();
    let app = listen(&mut s.f, id);
    let surface = open_layer(
        &mut s.f,
        id,
        (50, 50),
        [0; 3],
        KeyboardInteractivity::Exclusive,
    );
    (id, surface, app)
}

fn close_search(s: &mut Scene, id: ClientId, surface: &WlSurface) {
    s.f.client(id).layer(surface).attach_null();
    s.f.client(id).layer(surface).commit();
    s.f.double_roundtrip(id);
    s.f.double_roundtrip(s.id);
}

/// What is typed right after it goes to what it opens.
#[test]
fn no_letter_gets_lost() {
    let mut s = scene(SEARCH);
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_A]);
    press(&mut s.f, &[KEY_B]);
    assert_eq!(written(&s.app), "");
    let (id, surface, search) = open_search(&mut s);
    assert_eq!(written(&search), "ab");
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&search), "a", "nothing waits any more");

    // The same when it closes.
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_B]);
    assert_eq!(written(&search), "");
    close_search(&mut s, id, &surface);
    assert_eq!(written(&s.app), "b");
    assert!(s.app.lock().unwrap().down.is_empty(), "a key is stuck");
}

/// Pressed twice in a hurry, it opens and closes, and each letter goes where it belongs.
#[test]
fn twice_in_a_hurry() {
    let mut s = scene(SEARCH);
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_A]);
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_B]);
    let (id, surface, search) = open_search(&mut s);
    assert_eq!(written(&search), "a");
    close_search(&mut s, id, &surface);
    assert_eq!(written(&search), "");
    assert_eq!(written(&s.app), "b");
}

/// If nothing opens, the letters come a little later.
#[test]
fn nothing_waits_forever() {
    let mut s = scene(SEARCH);
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_A]);
    let start = Instant::now();
    while written(&s.app) != "a" {
        assert!(start.elapsed() < Duration::from_secs(10), "it's lost");
        s.f.state.server.dispatch();
        s.f.double_roundtrip(s.id);
    }
    press(&mut s.f, &[KEY_B]);
    assert_eq!(written(&s.app), "b");

    // A click doesn't wait, and what was typed before it stays before it.
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&s.app), "");
    let event = button_event(BTN_LEFT, true);
    s.f.niri_state().process_input_event(event);
    s.f.double_roundtrip(s.id);
    assert_eq!(written(&s.app), "a");

    // Without a program to open, nothing waits at all.
    let mut s = scene(OVERVIEW);
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&s.app), "a");
}

/// What was typed before the lock screen or the password window came isn't for them.
#[test]
fn letters_never_reach_a_password() {
    let typed = [KEY_LEFTMETA, KEY_A, KEY_LEFTMETA, KEY_B];

    let mut s = scene(SEARCH);
    for code in typed {
        press(&mut s.f, &[code]);
    }
    porcelain_password::open(&mut s.f);
    s.f.double_roundtrip(s.id);
    assert_eq!(written(&s.app), "ab");

    let mut s = scene(SEARCH);
    for code in typed {
        press(&mut s.f, &[code]);
    }
    let id = s.f.add_client();
    let manager: ExtSessionLockManagerV1 = global(&mut s.f, id);
    let _lock = manager.lock(&s.f.client(id).qh, Quiet);
    s.f.double_roundtrip(id);
    s.f.double_roundtrip(s.id);
    assert_eq!(written(&s.app), "ab");
    assert!(!s.f.niri().is_locked(), "too late to tell");

    // Nor does Mod hold up a password.
    let mut s = scene(SEARCH);
    let password = porcelain_password::open(&mut s.f);
    press(&mut s.f, &[KEY_LEFTMETA]);
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&password), "a");
    let mut s = scene(SEARCH);
    let (_, _lock) = lock_screen(&mut s.f);
    press(&mut s.f, &[KEY_LEFTMETA]);
    assert!(!s.f.niri().mod_alone.is_waiting());
}
