//! Porcelain: the password window's protection, and that no other program gets it.
//!
//! Most tests open the same window twice: once by the program that asks for the password, and once
//! by an ordinary one that does everything the same way.

use std::fs::{self, File};
use std::io::{Seek as _, Write as _};
use std::os::fd::AsFd as _;
use std::os::unix::fs::{chown, symlink, PermissionsExt as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use client::ClientId;
use smithay::backend::allocator::Fourcc;
use smithay::desktop::LayerSurface;
use smithay::input::pointer::{CursorImageStatus, CursorImageSurfaceData};
use smithay::reexports::wayland_protocols::ext::session_lock::v1::client::ext_session_lock_manager_v1::ExtSessionLockManagerV1;
use smithay::reexports::wayland_protocols::ext::session_lock::v1::client::ext_session_lock_v1::ExtSessionLockV1;
use smithay::reexports::wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1;
use smithay::reexports::wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1;
use smithay::reexports::wayland_protocols::wp::pointer_constraints::zv1::client::zwp_confined_pointer_v1::ZwpConfinedPointerV1;
use smithay::reexports::wayland_protocols::wp::pointer_constraints::zv1::client::zwp_locked_pointer_v1::ZwpLockedPointerV1;
use smithay::reexports::wayland_protocols::wp::pointer_constraints::zv1::client::zwp_pointer_constraints_v1::{
    Lifetime, ZwpPointerConstraintsV1,
};
use smithay::reexports::wayland_protocols::xdg::shell::client::xdg_popup::XdgPopup;
use smithay::reexports::wayland_protocols::xdg::shell::client::xdg_positioner::{Anchor, Gravity};
use smithay::reexports::wayland_protocols::xdg::shell::client::xdg_surface::XdgSurface;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use smithay::reexports::wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    self, KeyboardInteractivity,
};
use smithay::reexports::wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;
use smithay::reexports::wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface as ServerSurface;
use smithay::reexports::wayland_server::Resource as _;
use smithay::utils::{Point, Rectangle, Scale, Transform};
use smithay::wayland::compositor::with_states;
use smithay::wayland::pointer_constraints::with_pointer_constraint;
use wayland_client::protocol::wl_keyboard::KeyState;
use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_keyboard_grab_v2::{
    self, ZwpInputMethodKeyboardGrabV2,
};
use wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_manager_v2::ZwpInputMethodManagerV2;
use wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_v2::ZwpInputMethodV2;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1;

use super::client::{LayerConfigureProps, LayerMargin};
use super::porcelain_glass::{self, picture, H, W};
use super::porcelain_input::{key_event, listen, motion_event, scene, Scene, SharedApp};
use super::porcelain_popup_glass::Popup;
use super::*;
use crate::niri::{DndIcon, NewClient};
use crate::porcelain_password::{
    is_allowed_bind, is_from_listener, is_in_the_way, is_password_surface, why_nobody_is_trusted,
    Identity, LISTENER,
};
use crate::render_helpers::{render_to_vec, RenderCtx, RenderTarget};
use crate::utils::id::IdCounter;

// From linux/input-event-codes.h.
const KEY_O: u32 = 24;
const KEY_A: u32 = 30;
const KEY_POWER: u32 = 116;
const KEY_LEFTMETA: u32 = 125;
const BTN_LEFT: u32 = 0x110;

/// Where the window is on the screen, and its size. The surface that has the keyboard is in its
/// corner.
const X: i32 = 500;
const Y: i32 = 300;
const POPUP_W: i32 = 200;
const POPUP_H: i32 = 100;
const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// An object of the test's client that has nothing to say.
#[derive(Clone)]
pub struct Quiet;

macro_rules! quiet {
    ($($interface:ty),*) => {$(
        impl Dispatch<$interface, Quiet> for client::State {
            fn event(
                _: &mut Self,
                _: &$interface,
                _: <$interface as Proxy>::Event,
                _: &Quiet,
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    )*};
}
quiet!(
    WlPointer,
    WlSeat,
    ZwpConfinedPointerV1,
    ZwpLockedPointerV1,
    ZwpPointerConstraintsV1,
    ExtSessionLockManagerV1,
    ExtSessionLockV1,
    ZwpKeyboardShortcutsInhibitManagerV1,
    ZwpKeyboardShortcutsInhibitorV1,
    ZwlrVirtualPointerManagerV1,
    ZwlrVirtualPointerV1,
    ZwpVirtualKeyboardManagerV1,
    ZwpVirtualKeyboardV1,
    ZwpInputMethodManagerV2,
    ZwpInputMethodV2
);

/// The keys that an input method got.
type Grabbed = Arc<Mutex<Vec<u32>>>;

impl Dispatch<ZwpInputMethodKeyboardGrabV2, Grabbed> for client::State {
    fn event(
        _: &mut Self,
        _: &ZwpInputMethodKeyboardGrabV2,
        event: zwp_input_method_keyboard_grab_v2::Event,
        grabbed: &Grabbed,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwp_input_method_keyboard_grab_v2::Event::Key {
            key,
            state: WEnum::Value(KeyState::Pressed),
            ..
        } = event
        {
            grabbed.lock().unwrap().push(key);
        }
    }
}

pub fn global<I: Proxy + 'static>(f: &mut Fixture, id: ClientId) -> I
where
    client::State: Dispatch<I, Quiet>,
{
    let client = f.client(id);
    let globals = &client.state.globals;
    let global = globals.iter().find(|g| g.interface == I::interface().name);
    let registry: WlRegistry = client.display.get_registry(&client.qh, ());
    registry.bind(global.unwrap().name, 1, &client.qh, Quiet)
}

/// A client that niri believes to be the program that asks for the password, or not.
fn add_client(f: &mut Fixture, trusted: bool) -> ClientId {
    f.niri().next_client_is_password = trusted;
    f.add_client()
}

/// A layer surface at the window's place, in one color.
pub fn open_layer(
    f: &mut Fixture,
    id: ClientId,
    (w, h): (i32, i32),
    color: [u8; 3],
    kb_interactivity: KeyboardInteractivity,
) -> WlSurface {
    let client = f.client(id);
    let buffer = client.picture_buffer(w, h, &picture(w, h, |_, _| color));
    // The name proves nothing: every program can use it.
    let layer = client.create_layer(None, Layer::Overlay, "porcelain-password");
    let surface = layer.surface.clone();
    layer.set_configure_props(LayerConfigureProps {
        anchor: Some(zwlr_layer_surface_v1::Anchor::Left | zwlr_layer_surface_v1::Anchor::Top),
        size: Some((w as u32, h as u32)),
        margin: Some(LayerMargin {
            top: Y,
            left: X,
            ..Default::default()
        }),
        exclusive_zone: Some(-1),
        kb_interactivity: Some(kb_interactivity),
        ..Default::default()
    });
    layer.commit();
    f.roundtrip(id);
    let layer = f.client(id).layer(&surface);
    layer.surface.attach(Some(&buffer), 0, 0);
    layer.set_size(w as u16, h as u16);
    layer.ack_last_and_commit();
    f.double_roundtrip(id);
    surface
}

/// A popup of a layer surface; with a seat, it asks for the keyboard and the mouse.
fn open_popup(
    f: &mut Fixture,
    id: ClientId,
    parent: &WlSurface,
    color: [u8; 3],
    seat: Option<&WlSeat>,
) -> (XdgPopup, XdgSurface, WlSurface) {
    let client = f.client(id);
    let pixels = picture(POPUP_W, POPUP_H, |_, _| color);
    let buffer = client.picture_buffer(POPUP_W, POPUP_H, &pixels);
    let qh = client.qh.clone();
    let base = client.state.xdg_wm_base.clone().unwrap();
    let positioner = base.create_positioner(&qh, Popup);
    positioner.set_size(POPUP_W, POPUP_H);
    positioner.set_anchor_rect(0, 0, 1, 1);
    positioner.set_anchor(Anchor::TopLeft);
    positioner.set_gravity(Gravity::BottomRight);
    let compositor = client.state.compositor.clone().unwrap();
    let surface = compositor.create_surface(&qh, ());
    let xdg_surface = base.get_xdg_surface(&surface, &qh, Popup);
    let popup = xdg_surface.get_popup(None, &positioner, &qh, Popup);
    client.layer(parent).layer_surface.get_popup(&popup);
    if let Some(seat) = seat {
        popup.grab(seat, 0);
    }
    surface.commit();
    f.double_roundtrip(id);
    surface.attach(Some(&buffer), 0, 0);
    surface.commit();
    f.double_roundtrip(id);
    (popup, xdg_surface, surface)
}

struct Asking {
    id: ClientId,
    /// What it's told about the keyboard.
    app: SharedApp,
    surface: WlSurface,
    popup: (XdgPopup, XdgSurface, WlSurface),
}

/// Opens the password window the way the shell does: a tiny surface that gets the keyboard, and
/// the window as its popup.
fn ask(f: &mut Fixture, trusted: bool) -> Asking {
    let was_open = f.niri().password_window().is_some();
    let id = add_client(f, trusted);
    let app = listen(f, id);
    let surface = open_layer(f, id, (2, 2), RED, KeyboardInteractivity::Exclusive);
    let popup = open_popup(f, id, &surface, RED, None);
    assert_eq!(f.niri().password_window().is_some(), trusted || was_open);
    Asking {
        id,
        app,
        surface,
        popup,
    }
}

/// For other tests: opens it, and it stays open. Returns what it's told about the keyboard.
pub fn open(f: &mut Fixture) -> SharedApp {
    ask(f, true).app
}

impl Asking {
    /// What the window does as soon as it's over, before it fades out, or to ask again.
    fn set_keyboard(&self, f: &mut Fixture, keyboard: KeyboardInteractivity) {
        let layer = f.client(self.id).layer(&self.surface);
        layer.set_configure_props(LayerConfigureProps {
            kb_interactivity: Some(keyboard),
            ..Default::default()
        });
        layer.commit();
        f.double_roundtrip(self.id);
    }

    fn close(self, f: &mut Fixture) {
        self.popup.0.destroy();
        self.popup.1.destroy();
        self.popup.2.destroy();
        f.client(self.id).layer(&self.surface).attach_null();
        f.client(self.id).layer(&self.surface).commit();
        f.double_roundtrip(self.id);
    }

    /// The program ends, however that happens.
    fn die(self, f: &mut Fixture) {
        let count = f.niri().mapped_layer_surfaces.len();
        f.state.clients.retain(|client| client.id != self.id);
        let start = Instant::now();
        while f.niri().mapped_layer_surfaces.len() == count {
            assert!(start.elapsed() < Duration::from_secs(10), "it stays open");
            f.dispatch();
        }
    }
}

pub fn press(f: &mut Fixture, codes: &[u32]) {
    let down = codes.iter().map(|code| (*code, true));
    let up = codes.iter().rev().map(|code| (*code, false));
    for (code, pressed) in down.chain(up) {
        f.niri_state().process_input_event(key_event(code, pressed));
    }
    let ids: Vec<_> = f.state.clients.iter().map(|client| client.id).collect();
    for id in ids {
        f.double_roundtrip(id);
    }
}

/// What the app wrote since the last time.
pub fn written(app: &SharedApp) -> String {
    std::mem::take(&mut app.lock().unwrap().text)
}

/// An app, and a shortcut that is easy to see.
fn app_and_shortcut() -> Scene {
    scene("binds { Super+O { toggle-overview; }\n}")
}

/// Everything is as if the window had never been there.
fn assert_back_to_normal(s: &mut Scene) {
    assert!(s.f.niri().password_window().is_none());
    written(&s.app);
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&s.app), "a");
    press(&mut s.f, &[KEY_LEFTMETA, KEY_O]);
    assert!(s.f.niri().layout.is_overview_open());
    press(&mut s.f, &[KEY_LEFTMETA, KEY_O]);
    assert!(!s.f.niri().layout.is_overview_open());
}

#[test]
fn shortcuts_rest() {
    for trusted in [true, false] {
        let mut s = app_and_shortcut();
        let asking = ask(&mut s.f, trusted);
        press(&mut s.f, &[KEY_LEFTMETA, KEY_O]);
        assert_eq!(s.f.niri().layout.is_overview_open(), !trusted);
        assert_eq!(written(&asking.app), "", "a shortcut isn't text");
    }
}

/// If the window hangs, the power key still works.
#[test]
fn the_power_key_works() {
    use niri_config::binds::Action;

    let mut s = app_and_shortcut();
    ask(&mut s.f, true);
    // Its release would be suppressed, but suspending forgets that.
    let state = s.f.niri_state();
    state.process_input_event(key_event(KEY_LEFTMETA, true));
    state.process_input_event(key_event(KEY_O, true));
    assert!(!state.niri.suppressed_keys.is_empty());
    state.process_input_event(key_event(KEY_POWER, true));
    assert!(state.niri.suppressed_keys.is_empty());

    assert!(is_allowed_bind(&Action::Suspend));
    assert!(is_allowed_bind(&Action::ChangeVt(2)));
    assert!(!is_allowed_bind(&Action::Spawn(vec!["foot".into()])));
    assert!(!is_allowed_bind(&Action::SpawnSh("foot".into())));
    assert!(!is_allowed_bind(&Action::Quit(true)));
}

#[test]
fn normal_again_once_it_closes() {
    let mut s = app_and_shortcut();
    let asking = ask(&mut s.f, true);
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&asking.app), "a");
    assert_eq!(written(&s.app), "");
    asking.close(&mut s.f);
    assert_back_to_normal(&mut s);
}

/// While it fades out, people type on.
#[test]
fn normal_again_while_it_fades_out() {
    let mut s = app_and_shortcut();
    let id = s.f.add_client();
    let manager: ZwlrVirtualPointerManagerV1 = global(&mut s.f, id);
    let mouse = manager.create_virtual_pointer(None, &s.f.client(id).qh, Quiet);
    let asking = ask(&mut s.f, true);
    let location = |s: &mut Scene| s.f.niri().seat.get_pointer().unwrap().current_location();
    let before = location(&mut s);

    asking.set_keyboard(&mut s.f, KeyboardInteractivity::None);
    assert!(s.f.niri().password_window().is_some(), "still on top");
    assert!(s.f.niri().asking_password_window().is_none());
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&s.app), "a");
    assert_eq!(written(&asking.app), "");
    press(&mut s.f, &[KEY_LEFTMETA, KEY_O]);
    assert!(s.f.niri().layout.is_overview_open());
    press(&mut s.f, &[KEY_LEFTMETA, KEY_O]);
    mouse.motion(0, 5., 5.);
    mouse.frame();
    s.f.double_roundtrip(id);
    assert_ne!(location(&mut s), before);

    // The next question, in a new window or in the same one, is protected again.
    let second = ask(&mut s.f, true);
    assert!(s.f.niri().asking_password_window().is_some());
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&second.app), "a");
    second.close(&mut s.f);
    s.f.niri().exit_confirm_dialog.show();
    asking.set_keyboard(&mut s.f, KeyboardInteractivity::Exclusive);
    assert!(!s.f.niri().exit_confirm_dialog.is_open());
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&asking.app), "a");
    assert_eq!(written(&s.app), "");

    asking.close(&mut s.f);
    assert_back_to_normal(&mut s);
}

/// It counts from the start, even if it doesn't ask for the keyboard yet.
#[test]
fn the_start_is_not_open() {
    let mut s = app_and_shortcut();
    let id = add_client(&mut s.f, true);
    open_layer(&mut s.f, id, (2, 2), RED, KeyboardInteractivity::None);
    assert!(s.f.niri().asking_password_window().is_some());
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&s.app), "");
}

#[test]
fn normal_again_once_its_program_ends() {
    let mut s = app_and_shortcut();
    let asking = ask(&mut s.f, true);
    asking.die(&mut s.f);
    assert_back_to_normal(&mut s);
}

/// A window that is gone from the screen doesn't keep the keyboard, even if it hangs.
#[test]
fn normal_again_once_its_screen_is_unplugged() {
    let mut s = app_and_shortcut();
    let output = s.f.niri_output(1);
    let asking = ask(&mut s.f, true);
    s.f.niri().remove_output(&output);
    s.f.double_roundtrip(asking.id);
    assert!(s.f.niri().password_window().is_none());
    s.f.add_output(2, (1280, 720));
    s.f.double_roundtrip(asking.id);
    assert_back_to_normal(&mut s);
}

/// Other surfaces of the same program are ordinary ones, and so is the window anywhere but on the
/// overlay layer.
#[test]
fn only_the_oldest_window_counts() {
    let mut s = app_and_shortcut();
    let first = ask(&mut s.f, true);
    let second = ask(&mut s.f, true);
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&first.app), "a");
    assert_eq!(written(&second.app), "");

    first.die(&mut s.f);
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&second.app), "a");
    second.die(&mut s.f);
    assert_back_to_normal(&mut s);

    let id = add_client(&mut s.f, true);
    let layer =
        s.f.client(id)
            .create_layer(None, Layer::Top, "porcelain-password");
    let surface = layer.surface.clone();
    layer.set_configure_props(LayerConfigureProps {
        size: Some((50, 50)),
        ..Default::default()
    });
    layer.commit();
    s.f.roundtrip(id);
    let layer = s.f.client(id).layer(&surface);
    layer.attach_new_buffer();
    layer.set_size(50, 50);
    layer.ack_last_and_commit();
    s.f.double_roundtrip(id);
    assert_eq!(s.f.niri().mapped_layer_surfaces.len(), 1);
    assert_back_to_normal(&mut s);
}

/// Another program that asks for the keyboard the same way doesn't get it, before or after.
#[test]
fn it_has_the_keyboard() {
    for first in [true, false] {
        let mut s = app_and_shortcut();
        let (asking, other) = if first {
            let asking = ask(&mut s.f, true);
            (asking, ask(&mut s.f, false))
        } else {
            let other = ask(&mut s.f, false);
            (ask(&mut s.f, true), other)
        };
        press(&mut s.f, &[KEY_A]);
        assert_eq!(written(&asking.app), "a");
        assert_eq!(written(&other.app), "");
    }
}

/// A menu of the shell, which has the keyboard and the mouse until it closes.
fn open_menu(f: &mut Fixture) -> SharedApp {
    let id = f.add_client();
    let app = listen(f, id);
    let seat: WlSeat = global(f, id);
    let bar = open_layer(f, id, (2, 2), BLUE, KeyboardInteractivity::OnDemand);
    open_popup(f, id, &bar, BLUE, Some(&seat));
    app
}

#[test]
fn an_open_menu_lets_go() {
    let mut s = app_and_shortcut();
    let menu = open_menu(&mut s.f);
    assert!(s.f.niri().popup_grab.is_some());
    assert!(s.f.niri().seat.get_pointer().unwrap().is_grabbed());

    let asking = ask(&mut s.f, true);
    assert!(s.f.niri().popup_grab.is_none());
    assert!(!s.f.niri().seat.get_pointer().unwrap().is_grabbed());
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&asking.app), "a");
    assert_eq!(written(&menu), "");
}

#[test]
fn a_new_menu_gets_nothing() {
    for trusted in [true, false] {
        let mut s = app_and_shortcut();
        let asking = ask(&mut s.f, trusted);
        let menu = open_menu(&mut s.f);
        assert_eq!(s.f.niri().popup_grab.is_some(), !trusted);
        if trusted {
            press(&mut s.f, &[KEY_A]);
            assert_eq!(written(&asking.app), "a");
            assert_eq!(written(&menu), "");
        }
    }
}

/// An on-screen keyboard is a virtual one, too.
#[test]
fn virtual_keyboards_are_ignored() {
    for trusted in [true, false] {
        let mut s = app_and_shortcut();
        let id = s.f.add_client();
        let manager: ZwpVirtualKeyboardManagerV1 = global(&mut s.f, id);
        let seat: WlSeat = global(&mut s.f, id);
        let keyboard = manager.create_virtual_keyboard(&seat, &s.f.client(id).qh, Quiet);
        let keymap = s.app.lock().unwrap().keymaps.last().unwrap().clone() + "\0";
        let path = temp_path("keymap");
        let mut file = File::create_new(&path).unwrap();
        fs::remove_file(&path).unwrap();
        file.write_all(keymap.as_bytes()).unwrap();
        file.rewind().unwrap();
        keyboard.keymap(1, file.as_fd(), keymap.len() as u32);

        let type_a = |s: &mut Scene| {
            keyboard.key(0, KEY_A, 1);
            keyboard.key(0, KEY_A, 0);
            s.f.double_roundtrip(id);
            for client in s.f.state.clients.iter().map(|c| c.id).collect::<Vec<_>>() {
                s.f.double_roundtrip(client);
            }
        };
        type_a(&mut s);
        assert_eq!(written(&s.app), "a");

        let asking = ask(&mut s.f, trusted);
        // Shift.
        keyboard.modifiers(1, 0, 0, 0);
        type_a(&mut s);
        assert_eq!(written(&asking.app), if trusted { "" } else { "A" });
        assert_eq!(written(&s.app), "");
        press(&mut s.f, &[KEY_A]);
        assert!(!written(&asking.app).is_empty(), "the real one types");

        if trusted {
            asking.close(&mut s.f);
            keyboard.modifiers(0, 0, 0, 0);
            type_a(&mut s);
            assert_eq!(written(&s.app), "a");
        }
    }
}

/// An input method can ask for all keys, before the window opens and while it's open.
#[test]
fn input_methods_get_no_keys() {
    for trusted in [true, false] {
        let mut s = app_and_shortcut();
        let id = s.f.add_client();
        let manager: ZwpInputMethodManagerV2 = global(&mut s.f, id);
        let seat: WlSeat = global(&mut s.f, id);
        let qh = s.f.client(id).qh.clone();
        let method = manager.get_input_method(&seat, &qh, Quiet);
        let grabbed = Grabbed::default();
        let grab = method.grab_keyboard(&qh, grabbed.clone());
        s.f.double_roundtrip(id);
        press(&mut s.f, &[KEY_A]);
        assert_eq!(std::mem::take(&mut *grabbed.lock().unwrap()), [KEY_A]);
        assert_eq!(written(&s.app), "");

        let asking = ask(&mut s.f, trusted);
        for again in [false, true] {
            if again {
                grab.release();
                method.grab_keyboard(&qh, grabbed.clone());
                s.f.double_roundtrip(id);
            }
            press(&mut s.f, &[KEY_A]);
            let to_method = std::mem::take(&mut *grabbed.lock().unwrap());
            assert_eq!(to_method.is_empty(), trusted);
            assert_eq!(written(&asking.app), if trusted { "a" } else { "" });
        }
    }
}

/// Programs can watch all keys over D-Bus, for screen readers. This one isn't connected to the
/// bus, so it panics when it hears of a key.
#[cfg(feature = "dbus")]
fn press_with_key_monitor(trusted: bool) {
    let mut s = app_and_shortcut();
    let asking = ask(&mut s.f, trusted);
    s.f.niri().a11y_keyboard_monitor = Some(crate::dbus::freedesktop_a11y::KeyboardMonitor::new());
    press(&mut s.f, &[KEY_A]);
    assert_eq!(written(&asking.app), "a");
}

#[cfg(feature = "dbus")]
#[test]
fn key_monitors_hear_nothing() {
    press_with_key_monitor(true);
}

#[cfg(feature = "dbus")]
#[test]
#[should_panic(expected = "None")]
fn key_monitors_hear_the_keys_of_others() {
    press_with_key_monitor(false);
}

#[test]
fn virtual_mice_are_ignored() {
    for trusted in [true, false] {
        let mut s = app_and_shortcut();
        let id = s.f.add_client();
        let manager: ZwlrVirtualPointerManagerV1 = global(&mut s.f, id);
        let qh = s.f.client(id).qh.clone();
        let mouse = manager.create_virtual_pointer(None, &qh, Quiet);
        ask(&mut s.f, trusted);

        let location = |s: &mut Scene| s.f.niri().seat.get_pointer().unwrap().current_location();
        let before = location(&mut s);
        mouse.motion(0, 50., 40.);
        mouse.frame();
        s.f.double_roundtrip(id);
        assert_eq!(location(&mut s) == before, trusted);
        mouse.motion_absolute(0, 1, 1, 4, 4);
        mouse.frame();
        s.f.double_roundtrip(id);
        assert_eq!(location(&mut s) == before, trusted);
    }

    // A button that was down before comes up, and nothing else happens.
    let mut s = app_and_shortcut();
    assert!(s.f.niri().takes_virtual_button(BTN_LEFT, true));
    let asking = ask(&mut s.f, true);
    assert!(!s.f.niri().takes_virtual_button(BTN_LEFT, true));
    assert!(s.f.niri().takes_virtual_button(BTN_LEFT, false));
    assert!(!s.f.niri().takes_virtual_button(BTN_LEFT, false));
    asking.close(&mut s.f);
    assert!(s.f.niri().takes_virtual_button(BTN_LEFT, true));
    assert!(s.f.niri().takes_virtual_button(BTN_LEFT, false));

    // Presses without an end don't fill the memory.
    for _ in 0..2 {
        for button in 0..5000 {
            s.f.niri().takes_virtual_button(button, true);
        }
    }
    assert!(s.f.niri().virtual_buttons_down.len() <= 0x300);
    assert!(s.f.niri().takes_virtual_button(BTN_LEFT, false));
}

/// A game that holds the mouse, elsewhere on the screen.
#[test]
fn a_held_mouse_is_let_go() {
    for (locks, trusted) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut s = app_and_shortcut();
        let id = s.id;
        let manager: ZwpPointerConstraintsV1 = global(&mut s.f, id);
        let seat: WlSeat = global(&mut s.f, id);
        let client = s.f.client(id);
        let surface = client.state.windows[0].surface.clone();
        let pointer = seat.get_pointer(&client.qh, Quiet);

        // Somewhere in the app's window, but beside the password window.
        let places = (0..1280 * 720).step_by(7).map(|i| (i % 1280, i / 1280));
        let mut places = places.map(|(x, y)| Point::from((f64::from(x), f64::from(y))));
        let window = Rectangle::new((X, Y).into(), (POPUP_W, POPUP_H).into()).to_f64();
        let place = places.find(|pos| {
            let under = s.f.niri().contents_under(*pos).surface;
            !window.contains(*pos)
                && under.is_some_and(|(s, _)| s.id().protocol_id() == surface.id().protocol_id())
        });
        let place = place.unwrap();
        s.f.niri_state().move_cursor(place);

        let qh = s.f.client(id).qh.clone();
        let lifetime = Lifetime::Persistent;
        if locks {
            manager.lock_pointer(&surface, &pointer, None, lifetime, &qh, Quiet);
        } else {
            manager.confine_pointer(&surface, &pointer, None, lifetime, &qh, Quiet);
        }
        s.f.double_roundtrip(id);

        // Moves the mouse to the password window.
        let goal = Point::from((f64::from(X + POPUP_W / 2), f64::from(Y + POPUP_H / 2)));
        let reaches_it = |s: &mut Scene| {
            s.f.niri_state().move_cursor(place);
            let way = goal - place;
            for _ in 0..4 {
                let event = motion_event(way.x / 4., way.y / 4.);
                s.f.niri_state().process_input_event(event);
            }
            let pointer = s.f.niri().seat.get_pointer().unwrap();
            let off = pointer.current_location() - goal;
            off.x.abs() < 1. && off.y.abs() < 1.
        };
        let is_active = |s: &mut Scene| {
            let pointer = s.f.niri().seat.get_pointer().unwrap();
            let surface = pointer.current_focus();
            surface.is_some_and(|surface| {
                with_pointer_constraint(&surface, &pointer, |constraint| {
                    constraint.is_some_and(|constraint| constraint.is_active())
                })
            })
        };
        assert!(is_active(&mut s));

        let asking = ask(&mut s.f, trusted);
        assert_eq!(is_active(&mut s), !trusted);
        assert_eq!(reaches_it(&mut s), trusted);
        s.f.double_roundtrip(id);

        // It comes back when the mouse is over the app again.
        asking.close(&mut s.f);
        s.f.niri_state().move_cursor(place);
        s.f.double_roundtrip(id);
        assert!(is_active(&mut s));
    }
}

/// Clicks go to the window even where another one covers it.
#[test]
fn the_mouse_finds_it_first() {
    for trusted in [true, false] {
        let mut s = app_and_shortcut();
        let asking = ask(&mut s.f, trusted);
        let id = s.f.add_client();
        let size = (POPUP_W, POPUP_H);
        let cover = open_layer(&mut s.f, id, size, BLUE, KeyboardInteractivity::None);
        open_popup(&mut s.f, id, &cover, BLUE, None);

        for (x, y) in [(1, 1), (POPUP_W / 2, POPUP_H / 2)] {
            let pos = Point::from((f64::from(X + x), f64::from(Y + y)));
            let surface = s.f.niri().contents_under(pos).surface.unwrap().0;
            assert_eq!(is_password_surface(&surface), trusted);
        }
        // Beside it, everything is as always.
        let pos = Point::from((f64::from(X + POPUP_W + 5), f64::from(Y)));
        let surface = s.f.niri().contents_under(pos).surface;
        assert!(!surface.is_some_and(|(surface, _)| is_password_surface(&surface)));

        asking.close(&mut s.f);
        let pos = Point::from((f64::from(X + 1), f64::from(Y + 1)));
        let surface = s.f.niri().contents_under(pos).surface.unwrap().0;
        assert!(!is_password_surface(&surface));
    }
}

/// Locks the screen, and shows nothing on it.
pub fn lock_screen(f: &mut Fixture) -> (ClientId, ExtSessionLockV1) {
    let id = f.add_client();
    let manager: ExtSessionLockManagerV1 = global(f, id);
    let lock = manager.lock(&f.client(id).qh, Quiet);
    let start = Instant::now();
    while !f.niri().is_locked() {
        assert!(start.elapsed() < Duration::from_secs(10), "it doesn't lock");
        f.roundtrip(id);
    }
    (id, lock)
}

/// The lock screen stays above it, and everything ends again when the screen is unlocked.
#[test]
fn the_lock_screen_is_above() {
    let mut s = app_and_shortcut();
    ask(&mut s.f, true);

    let (id, lock) = lock_screen(&mut s.f);
    assert!(s.f.niri().password_window().is_none());
    let pos = Point::from((f64::from(X + 1), f64::from(Y + 1)));
    assert!(s.f.niri().contents_under(pos).surface.is_none());
    assert!(s.f.niri().keyboard_focus.surface().is_none());

    s.f.double_roundtrip(id);
    // As if it had been opened meanwhile.
    s.f.niri().exit_confirm_dialog.show();
    lock.unlock_and_destroy();
    s.f.double_roundtrip(id);
    assert!(!s.f.niri().is_locked());
    assert!(s.f.niri().password_window().is_some());
    assert!(!s.f.niri().exit_confirm_dialog.is_open());
}

/// The screen, or a picture of it that a program takes.
fn drawn(s: &mut porcelain_glass::Scene, target: RenderTarget) -> Vec<u8> {
    draw(s, target, false)
}

fn draw(s: &mut porcelain_glass::Scene, target: RenderTarget, cursor: bool) -> Vec<u8> {
    let output = s.f.niri_output(1);
    let state = s.f.niri_state();
    state.niri.advance_animations();
    state.niri.update_render_elements(Some(&output));
    let niri = &state.niri;
    let draw = state.backend.headless().with_primary_renderer(|renderer| {
        let ctx = RenderCtx {
            renderer,
            target,
            xray: None,
        };
        let elements = niri.render_to_vec(ctx, &output, cursor);
        render_to_vec(
            renderer,
            (W, H).into(),
            Scale::from(1.),
            Transform::Normal,
            Fourcc::Abgr8888,
            elements.iter().rev(),
        )
        .unwrap()
    });
    draw.unwrap()
}

/// The color in the middle of the window.
fn middle(pixels: &[u8]) -> [u8; 3] {
    let i = (((Y + POPUP_H / 2) * W + X + POPUP_W / 2) * 4) as usize;
    pixels[i..i + 3].try_into().unwrap()
}

const PICTURES: [RenderTarget; 2] = [RenderTarget::Screencast, RenderTarget::ScreenCapture];

/// It's on the screen, above what opened later, and in no picture, also not while it fades out.
#[test]
fn egl_it_is_above_everything_and_in_no_picture() {
    for trusted in [true, false] {
        let mut s = porcelain_glass::Scene::new(false, &picture(W, H, |_, _| [90, 120, 60]), "");
        let without = PICTURES.map(|target| drawn(&mut s, target));

        let start = s.stop_clock();
        let asking = ask(&mut s.f, trusted);
        // It begins to open with the first frame that has it.
        for ms in [0, 60, 1000] {
            s.at(start, ms);
            drawn(&mut s, RenderTarget::Output);
            for (target, without) in std::iter::zip(PICTURES, &without) {
                let same = drawn(&mut s, target) == *without;
                assert!(same || !trusted, "{target:?} at {ms}");
                assert!(!same || trusted || ms == 0, "{target:?} at {ms}");
            }
        }
        assert_eq!(middle(&drawn(&mut s, RenderTarget::Output)), RED);

        // Another program does the same, later.
        let id = s.f.add_client();
        let cover = open_layer(&mut s.f, id, (2, 2), BLUE, KeyboardInteractivity::None);
        let popup = open_popup(&mut s.f, id, &cover, BLUE, None);
        drawn(&mut s, RenderTarget::Output);
        s.at(start, 2000);
        let color = middle(&drawn(&mut s, RenderTarget::Output));
        assert_eq!(color, if trusted { RED } else { BLUE });
        for target in PICTURES {
            assert_eq!(middle(&drawn(&mut s, target)), BLUE);
        }
        popup.0.destroy();
        popup.1.destroy();
        popup.2.destroy();
        s.f.double_roundtrip(id);
        s.f.state.clients.retain(|client| client.id != id);
        while s.f.niri().mapped_layer_surfaces.len() > 2 {
            s.f.dispatch();
        }
        s.at(start, 3000);

        // First its popup goes, and fades out.
        asking.popup.0.destroy();
        asking.popup.1.destroy();
        asking.popup.2.destroy();
        s.f.double_roundtrip(asking.id);
        s.at(start, 3010);
        assert_ne!(middle(&drawn(&mut s, RenderTarget::Output)), [90, 120, 60]);
        for (target, without) in std::iter::zip(PICTURES, &without) {
            assert_eq!(drawn(&mut s, target) == *without, trusted, "{target:?}");
        }
    }
}

/// Another program's cursor, or what is dragged from it, can be as big as the window.
#[test]
fn egl_no_foreign_cursor_covers_it() {
    let mut s = porcelain_glass::Scene::new(false, &picture(W, H, |_, _| [90, 120, 60]), "");
    let start = s.stop_clock();
    ask(&mut s.f, true);
    let id = s.f.add_client();
    let size = (POPUP_W, POPUP_H);
    open_layer(&mut s.f, id, size, BLUE, KeyboardInteractivity::None);
    drawn(&mut s, RenderTarget::Output);
    s.at(start, 1000);

    s.f.niri_state()
        .move_cursor((f64::from(X), f64::from(Y)).into());
    let niri = s.f.niri();
    let surfaces = niri.mapped_layer_surfaces.keys();
    let find = |own| {
        let is_it = |layer: &&LayerSurface| {
            layer.namespace() == "porcelain-password"
                && is_password_surface(layer.wl_surface()) == own
        };
        surfaces.clone().find(is_it).unwrap().wl_surface().clone()
    };
    let (own, foreign) = (find(true), find(false));

    let mut check = |cursor: CursorImageStatus, dragged: Option<&ServerSurface>, above| {
        if let CursorImageStatus::Surface(surface) = &cursor {
            with_states(surface, |states| {
                states
                    .data_map
                    .insert_if_missing_threadsafe(CursorImageSurfaceData::default)
            });
        }
        let niri = s.f.niri();
        niri.cursor_manager.set_cursor_image(cursor);
        niri.dnd_icon = dragged.map(|surface| DndIcon {
            surface: surface.clone(),
            offset: Point::default(),
        });
        assert_eq!(niri.is_cursor_above_password_window(), above);
        middle(&draw(&mut s, RenderTarget::Output, true))
    };
    let foreign_cursor = CursorImageStatus::Surface(foreign.clone());
    let own_cursor = CursorImageStatus::Surface(own);
    let arrow = CursorImageStatus::default_named();
    assert_eq!(check(foreign_cursor, None, false), RED);
    assert_eq!(check(arrow.clone(), Some(&foreign), false), RED);
    assert_eq!(check(own_cursor.clone(), Some(&foreign), false), RED);
    assert_eq!(check(own_cursor, None, true), RED);
    assert_eq!(check(arrow, None, true), RED);
}

/// What has the keyboard or the mouse closes when the window opens, and can't open until it's
/// gone.
#[test]
fn egl_nothing_gets_in_the_way() {
    use niri_config::binds::Action;

    for trusted in [true, false] {
        let mut s = porcelain_glass::Scene::new(false, &picture(W, H, |_, _| [90, 120, 60]), "");
        s.open();
        let show_all = |s: &mut porcelain_glass::Scene| {
            let state = s.f.niri_state();
            state.do_action(Action::Screenshot(true, None), false);
            let screenshot = state.niri.screenshot_ui.is_open();
            state.do_action(Action::CancelScreenshot, false);
            state.do_action(Action::Quit(false), false);
            state.do_action(Action::ShowHotkeyOverlay, false);
            let dialogs = [
                state.niri.exit_confirm_dialog.is_open(),
                state.niri.hotkey_overlay.is_open(),
            ];
            let (tx, rx) = async_channel::bounded(1);
            state.handle_pick_color(tx);
            // An answer at once is a refusal.
            let picking = rx.try_recv().is_err();
            (screenshot, dialogs, picking)
        };
        assert_eq!(show_all(&mut s), (true, [true, true], true));
        assert!(s.f.niri().seat.get_pointer().unwrap().is_grabbed());

        let asking = ask(&mut s.f, trusted);
        if trusted {
            assert!(!s.f.niri().exit_confirm_dialog.is_open());
            assert!(!s.f.niri().hotkey_overlay.is_open());
            assert!(!s.f.niri().seat.get_pointer().unwrap().is_grabbed());
            assert_eq!(show_all(&mut s), (false, [false, false], false));
            asking.close(&mut s.f);
            assert_eq!(show_all(&mut s), (true, [true, true], true));

            s.f.niri_state().open_screenshot_ui(false, None);
            assert!(s.f.niri().screenshot_ui.is_open());
            ask(&mut s.f, true);
            assert!(!s.f.niri().screenshot_ui.is_open());
        } else {
            assert_eq!(show_all(&mut s), (true, [true, true], true));
        }
    }
    assert!(is_in_the_way(&Action::DoScreenTransition(None)));
}

/// A path that no other test has.
fn temp_path(name: &str) -> PathBuf {
    static NEXT: IdCounter = IdCounter::new();
    let name = format!(
        "niri-password-{}-{}-{name}",
        std::process::id(),
        NEXT.next()
    );
    std::env::temp_dir().join(name)
}

/// Without the installed program, nobody is the one that asks for the password.
#[test]
fn an_ordinary_program_is_not_trusted() {
    let mut s = app_and_shortcut();
    assert_eq!(s.f.niri().password_listener, Path::new(LISTENER));
    assert_eq!(LISTENER, "/usr/libexec/porcelain-password");
    let missing = temp_path("missing");
    let (socket, _other) = UnixStream::pair().unwrap();
    assert!(!is_from_listener(
        &socket,
        &missing,
        Identity::own().as_ref()
    ));
    assert!(!is_from_listener(&socket, &missing, None));
    // Its own program, not setgid.
    let path = std::env::current_exe().unwrap();
    assert!(!is_from_listener(&socket, &path, Identity::own().as_ref()));
}

/// Real files, groups and users. Everything it changes, it changes only for itself.
mod as_root {
    use super::*;

    const GROUP: u32 = 780;
    const GROUP_WITH_MEMBER: u32 = 781;
    const GROUP_WITHOUT_NAME: u32 = 782;
    const USER: u32 = 1000;

    /// Gives this thread, not the whole process, another user and group.
    fn become_user(user: u32, group: u32) {
        let keep = -1;
        // SAFETY: only numbers. Root again first, or it couldn't change the group.
        let res = unsafe {
            [
                libc::syscall(libc::SYS_setresuid, keep, 0, keep),
                libc::syscall(libc::SYS_setresgid, keep, group, keep),
                libc::syscall(libc::SYS_setresuid, keep, user, keep),
            ]
        };
        assert_eq!(res, [0; 3]);
    }

    /// This thread sees another `/etc/group` from now on.
    fn replace_groups(groups: &str) {
        let path = temp_path("group");
        fs::write(&path, groups).unwrap();
        let mount = |from: &std::ffi::CStr, to: &std::ffi::CStr, flags| {
            let null = std::ptr::null();
            // SAFETY: all of the strings end with a zero.
            let res = unsafe { libc::mount(from.as_ptr(), to.as_ptr(), null, flags, null.cast()) };
            assert_eq!(res, 0, "{}", std::io::Error::last_os_error());
        };
        // SAFETY: it only takes a number.
        assert_eq!(unsafe { libc::unshare(libc::CLONE_NEWNS) }, 0);
        mount(c"none", c"/", libc::MS_REC | libc::MS_PRIVATE);
        let from = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
        mount(&from, c"/etc/group", libc::MS_BIND);
        fs::remove_file(&path).unwrap();
    }

    struct Socket {
        path: PathBuf,
        listener: UnixListener,
    }

    impl Socket {
        fn new() -> Self {
            let path = temp_path("socket");
            let listener = UnixListener::bind(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o777)).unwrap();
            Self { path, listener }
        }

        /// A program of this user and group connects. Returns niri's end, and the program's.
        fn connect(&self, user: u32, group: u32) -> (UnixStream, UnixStream) {
            become_user(user, group);
            let program = UnixStream::connect(&self.path);
            become_user(0, 0);
            (self.listener.accept().unwrap().0, program.unwrap())
        }
    }

    impl Drop for Socket {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    /// A file with this owner, group and mode.
    fn file(user: u32, group: u32, mode: u32) -> PathBuf {
        let path = temp_path("listener");
        fs::write(&path, "").unwrap();
        chown(&path, Some(user), Some(group)).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    #[test]
    #[ignore = "needs root, and may mount"]
    fn only_the_listeners_group_counts() {
        replace_groups(&format!(
            "root:x:0:\nporcelain-password:x:{GROUP}:\nother:x:{GROUP_WITH_MEMBER}:someone\n"
        ));
        let socket = Socket::new();
        let own = Identity {
            user: USER,
            groups: vec![USER, 10],
        };
        let good = file(0, GROUP, 0o2755);

        // Who connects.
        let check =
            |user, group| is_from_listener(&socket.connect(user, group).0, &good, Some(&own));
        assert!(check(USER, GROUP));
        assert!(!check(USER, USER), "another group");
        assert!(!check(USER, 0), "root's group");
        assert!(!check(USER, GROUP_WITH_MEMBER), "another group");
        assert!(!check(USER + 1, GROUP), "another user");
        assert!(!check(0, GROUP), "root");

        // Turning into the listener after connecting doesn't help, nor does leaving it hurt.
        let (ours, _theirs) = socket.connect(USER, USER);
        become_user(USER, GROUP);
        let is_trusted = is_from_listener(&ours, &good, Some(&own));
        become_user(0, 0);
        assert!(!is_trusted);

        // niri itself must not have the group: then every program could.
        let (ours, _theirs) = socket.connect(USER, GROUP);
        let member = Identity {
            user: USER,
            groups: vec![USER, GROUP],
        };
        assert!(is_from_listener(&ours, &good, Some(&own)));
        assert!(!is_from_listener(&ours, &good, Some(&member)));

        // The file. What the log says about it at the start agrees.
        let why = |path: &Path, group| {
            let (ours, _theirs) = socket.connect(USER, group);
            let is_trusted = is_from_listener(&ours, path, Some(&own));
            let why = why_nobody_is_trusted(path, Some(&own));
            assert_eq!(is_trusted, why.is_none());
            if path.is_dir() {
                fs::remove_dir(path).unwrap();
            } else {
                fs::remove_file(path).unwrap();
            }
            why.unwrap_or_default()
        };
        let good_mode = 0o2755;
        assert_eq!(why(&file(0, GROUP, good_mode), GROUP), "");
        assert_eq!(why(&file(0, GROUP, 0o2711), GROUP), "");
        for (user, group, mode, reason) in [
            (USER, GROUP, good_mode, "its owner is 1000, not root"),
            (0, GROUP, 0o755, "its mode is 755, so it isn't setgid"),
            // Not for the group.
            (0, GROUP, 0o2745, "its mode is 2745, so it isn't setgid"),
            (
                0,
                GROUP,
                0o2775,
                "its mode is 2775, so others can change it",
            ),
            (
                0,
                GROUP,
                0o2757,
                "its mode is 2757, so others can change it",
            ),
            (0, 0, good_mode, "its group is root's"),
            (
                0,
                GROUP_WITH_MEMBER,
                good_mode,
                "its group, 781, has members",
            ),
            // It can't have members.
            (0, GROUP_WITHOUT_NAME, good_mode, ""),
        ] {
            assert_eq!(why(&file(user, group, mode), group), reason);
        }
        let link = temp_path("link");
        symlink(&good, &link).unwrap();
        assert_eq!(why(&link, GROUP), "it isn't a file");
        let dir = temp_path("dir");
        fs::create_dir(&dir).unwrap();
        chown(&dir, Some(0), Some(GROUP)).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(good_mode)).unwrap();
        assert_eq!(why(&dir, GROUP), "it isn't a file");

        // Without it, there is nothing to say.
        let missing = temp_path("missing");
        let (ours, _theirs) = socket.connect(USER, GROUP);
        assert!(!is_from_listener(&ours, &missing, Some(&own)));
        assert_eq!(why_nobody_is_trusted(&missing, Some(&own)), None);

        let reason = why_nobody_is_trusted(&good, Some(&member)).unwrap();
        assert_eq!(reason, "niri itself has its group, 780");
        assert!(why_nobody_is_trusted(&good, None).is_some());
        fs::remove_file(&good).unwrap();
    }

    /// The same through niri: it asks once, when a program connects, and never trusts one from a
    /// sandbox or one that it can't ask about.
    #[test]
    #[ignore = "needs root, and may mount"]
    fn niri_asks_when_a_program_connects() {
        replace_groups(&format!("root:x:0:\nporcelain-password:x:{GROUP}:\n"));
        let socket = Socket::new();
        let good = file(0, GROUP, 0o2755);

        for (group, restricted, credentials_unknown, trusted) in [
            (GROUP, false, false, true),
            (GROUP, true, false, false),
            (GROUP, false, true, false),
            (0, false, false, false),
        ] {
            let mut s = app_and_shortcut();
            s.f.niri().password_listener = good.clone();
            let (client, program) = socket.connect(0, group);
            let client = NewClient {
                client,
                restricted,
                credentials_unknown,
            };
            let id = s.f.add_client_on(client, program);
            // Too late to matter.
            s.f.niri().password_listener = temp_path("missing");

            let window = s.f.client(id).create_window();
            let surface = window.surface.clone();
            window.commit();
            s.f.roundtrip(id);
            let window = s.f.client(id).window(&surface);
            window.attach_new_buffer();
            window.set_size(100, 100);
            window.ack_last_and_commit();
            s.f.double_roundtrip(id);
            let focus = s.f.niri().layout.focus().unwrap();
            assert_eq!(is_password_surface(focus.toplevel().wl_surface()), trusted);

            if !restricted {
                open_layer(&mut s.f, id, (2, 2), RED, KeyboardInteractivity::Exclusive);
                assert_eq!(s.f.niri().password_window().is_some(), trusted);
            }
        }
        fs::remove_file(&good).unwrap();
    }
}
