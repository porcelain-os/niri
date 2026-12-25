//! Porcelain: the mouse, touchpad and keyboard settings set through IPC (`Request::SetInput`).
//!
//! The keyboard tests press keys and look at what an app gets. `real_devices_get_the_settings`
//! needs /dev/uinput and root, so it only runs when asked to.

use std::fs::File;
use std::io::{Read as _, Write as _};
use std::os::unix::fs::FileExt as _;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};

use client::ClientId;
use niri_config::input::ClickMethod;
use niri_config::{Config, FloatOrInt, Xkb};
use niri_ipc::{InputSettings, Request};
use smithay::backend::input::{
    Axis, AxisRelativeDirection, AxisSource, ButtonState, Event, InputBackend, InputEvent,
    KeyState, KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    UnusedEvent,
};
use smithay::input::keyboard::{xkb, Keycode};
use wayland_client::protocol::wl_keyboard::{self, WlKeyboard};
use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};

use super::*;
use crate::ipc::server::IpcServer;

// Key codes, from linux/input-event-codes.h.
const KEY_2: u32 = 3;
const KEY_TAB: u32 = 15;
const KEY_Y: u32 = 21;
const KEY_LEFTSHIFT: u32 = 42;
const KEY_LEFTALT: u32 = 56;
const KEY_SPACE: u32 = 57;
const KEY_CAPSLOCK: u32 = 58;
const KEY_NUMLOCK: u32 = 69;
const KEY_KP7: u32 = 71;
const KEY_LEFTMETA: u32 = 125;

fn settings(json: &str) -> InputSettings {
    serde_json::from_str(json).unwrap()
}

/// Sets only the keyboard's settings.
fn set_keyboard(f: &mut Fixture, json: &str) -> Result<(), String> {
    let settings = settings(&format!(r#"{{"keyboard":{json}}}"#));
    f.niri_state().set_input(settings)
}

/// A keyboard and a mouse that send what the test wants.
pub struct Fake;

/// A key pressed or let go of.
pub fn key_event(code: u32, pressed: bool) -> InputEvent<Fake> {
    let event = FakeEvent { code, pressed };
    InputEvent::Keyboard { event }
}

/// A mouse button pressed or let go of.
pub fn button_event(code: u32, pressed: bool) -> InputEvent<Fake> {
    let event = FakeEvent { code, pressed };
    InputEvent::PointerButton { event }
}

/// The wheel, turned one step.
pub fn wheel_event() -> InputEvent<Fake> {
    let event = FakeScroll(AxisSource::Wheel);
    InputEvent::PointerAxis { event }
}

/// The mouse, moved by this much.
pub fn motion_event(x: f64, y: f64) -> InputEvent<Fake> {
    let event = FakeMotion(x, y);
    InputEvent::PointerMotion { event }
}

pub struct FakeMotion(f64, f64);

impl Event<Fake> for FakeMotion {
    fn time(&self) -> u64 {
        0
    }

    fn device(&self) -> ::input::Device {
        unreachable!()
    }
}

impl PointerMotionEvent<Fake> for FakeMotion {
    fn delta_x(&self) -> f64 {
        self.0
    }

    fn delta_y(&self) -> f64 {
        self.1
    }

    fn delta_x_unaccel(&self) -> f64 {
        self.0
    }

    fn delta_y_unaccel(&self) -> f64 {
        self.1
    }
}

pub struct FakeEvent {
    code: u32,
    pressed: bool,
}

impl InputBackend for Fake {
    // Never made: nothing asks an event for its device.
    type Device = ::input::Device;
    type KeyboardKeyEvent = FakeEvent;
    type PointerAxisEvent = FakeScroll;
    type PointerButtonEvent = FakeEvent;
    type PointerMotionEvent = FakeMotion;
    type PointerMotionAbsoluteEvent = UnusedEvent;
    type GestureSwipeBeginEvent = UnusedEvent;
    type GestureSwipeUpdateEvent = UnusedEvent;
    type GestureSwipeEndEvent = UnusedEvent;
    type GesturePinchBeginEvent = UnusedEvent;
    type GesturePinchUpdateEvent = UnusedEvent;
    type GesturePinchEndEvent = UnusedEvent;
    type GestureHoldBeginEvent = UnusedEvent;
    type GestureHoldEndEvent = UnusedEvent;
    type TouchDownEvent = UnusedEvent;
    type TouchUpEvent = UnusedEvent;
    type TouchMotionEvent = UnusedEvent;
    type TouchCancelEvent = UnusedEvent;
    type TouchFrameEvent = UnusedEvent;
    type TabletToolAxisEvent = UnusedEvent;
    type TabletToolProximityEvent = UnusedEvent;
    type TabletToolTipEvent = UnusedEvent;
    type TabletToolButtonEvent = UnusedEvent;
    type SwitchToggleEvent = UnusedEvent;
    type SpecialEvent = ();
}

impl Event<Fake> for FakeEvent {
    fn time(&self) -> u64 {
        0
    }

    fn device(&self) -> ::input::Device {
        unreachable!()
    }
}

impl KeyboardKeyEvent<Fake> for FakeEvent {
    fn key_code(&self) -> Keycode {
        (self.code + 8).into()
    }

    fn state(&self) -> KeyState {
        if self.pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        }
    }

    fn count(&self) -> u32 {
        1
    }
}

impl PointerButtonEvent<Fake> for FakeEvent {
    fn button_code(&self) -> u32 {
        self.code
    }

    fn state(&self) -> ButtonState {
        if self.pressed {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        }
    }
}

/// Scrolls down by 10 pixels.
pub struct FakeScroll(AxisSource);

impl Event<Fake> for FakeScroll {
    fn time(&self) -> u64 {
        0
    }

    fn device(&self) -> ::input::Device {
        unreachable!()
    }
}

impl PointerAxisEvent<Fake> for FakeScroll {
    fn amount(&self, axis: Axis) -> Option<f64> {
        (axis == Axis::Vertical).then_some(10.)
    }

    fn amount_v120(&self, _: Axis) -> Option<f64> {
        None
    }

    fn source(&self) -> AxisSource {
        self.0
    }

    fn relative_direction(&self, _: Axis) -> AxisRelativeDirection {
        AxisRelativeDirection::Identical
    }
}

/// What an app was told about the keyboard, and about scrolling.
#[derive(Default)]
pub struct App {
    /// Every keymap it got, the newest last.
    pub keymaps: Vec<String>,
    /// Repeats a second, and the delay in milliseconds.
    pub repeat: (i32, i32),
    /// Pressed, latched and locked modifiers, and the layout.
    pub mods: (u32, u32, u32, u32),
    /// Keys that are down.
    pub down: Vec<u32>,
    /// What it wrote.
    pub text: String,
    /// How far it scrolled.
    pub scrolled: f64,
}

pub type SharedApp = Arc<Mutex<App>>;

impl App {
    fn keymap(&self) -> xkb::Keymap {
        xkb::Keymap::new_from_string(
            &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            self.keymaps.last().unwrap().clone(),
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .unwrap()
    }

    fn layouts(&self) -> Vec<String> {
        self.keymap().layouts().map(String::from).collect()
    }
}

impl Dispatch<WlSeat, ()> for client::State {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlKeyboard, SharedApp> for client::State {
    fn event(
        _: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        app: &SharedApp,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let mut app = app.lock().unwrap();
        match event {
            wl_keyboard::Event::Keymap { fd, size, .. } => {
                let mut text = vec![0; size as usize];
                File::from(fd).read_exact_at(&mut text, 0).unwrap();
                let text = String::from_utf8(text).unwrap();
                app.keymaps.push(text.trim_end_matches('\0').to_owned());
            }
            wl_keyboard::Event::RepeatInfo { rate, delay } => app.repeat = (rate, delay),
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => app.mods = (mods_depressed, mods_latched, mods_locked, group),
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                app.down.push(key);
                let mut state = xkb::State::new(&app.keymap());
                let (depressed, latched, locked, group) = app.mods;
                state.update_mask(depressed, latched, locked, 0, 0, group);
                let text = state.key_get_utf8((key + 8).into());
                app.text += &text;
            }
            wl_keyboard::Event::Key { key, .. } => app.down.retain(|k| *k != key),
            wl_keyboard::Event::Enter { keys, .. } => {
                let keys = keys.chunks_exact(4);
                app.down = keys
                    .map(|key| u32::from_ne_bytes(key.try_into().unwrap()))
                    .collect();
            }
            wl_keyboard::Event::Leave { .. } => app.down.clear(),
            _ => unreachable!(),
        }
    }
}

impl Dispatch<WlPointer, SharedApp> for client::State {
    fn event(
        _: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        app: &SharedApp,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_pointer::Event::Axis { value, .. } = event {
            app.lock().unwrap().scrolled += value;
        }
    }
}

pub struct Scene {
    pub f: Fixture,
    pub id: ClientId,
    pub app: SharedApp,
}

/// What this client is told about the keyboard and the pointer from now on.
pub fn listen(f: &mut Fixture, id: ClientId) -> SharedApp {
    let client = f.client(id);
    let seat = client
        .state
        .globals
        .iter()
        .find(|global| global.interface == "wl_seat")
        .unwrap();
    let registry: WlRegistry = client.display.get_registry(&client.qh, ());
    let seat: WlSeat = registry.bind(seat.name, 7, &client.qh, ());
    let app = SharedApp::default();
    seat.get_keyboard(&client.qh, app.clone());
    seat.get_pointer(&client.qh, app.clone());
    app
}

/// A focused window that listens to the keyboard and the pointer.
pub fn scene(config: &str) -> Scene {
    let config = Config::parse_mem(config).unwrap();
    let mut f = Fixture::with_porcelain_config(config);
    f.add_output(1, (1920, 1080));
    let id = f.add_client();

    let app = listen(&mut f, id);

    let window = f.client(id).create_window();
    let surface = window.surface.clone();
    window.commit();
    f.roundtrip(id);
    let window = f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(800, 600);
    window.ack_last_and_commit();
    f.double_roundtrip(id);

    let mut scene = Scene { f, id, app };
    scene.sync();
    assert_eq!(scene.app.lock().unwrap().keymaps.len(), 1);
    scene
}

impl Scene {
    fn sync(&mut self) {
        self.f.double_roundtrip(self.id);
    }

    fn set(&mut self, json: &str) {
        set_keyboard(&mut self.f, json).unwrap();
        self.sync();
    }

    fn key(&mut self, code: u32, pressed: bool) {
        let event = key_event(code, pressed);
        self.f.niri_state().process_input_event(event);
        self.sync();
    }

    fn click(&mut self) {
        for pressed in [true, false] {
            let event = FakeEvent {
                code: 0x110,
                pressed,
            };
            let event = InputEvent::<Fake>::PointerButton { event };
            self.f.niri_state().process_input_event(event);
        }
        self.sync();
    }

    /// Presses the keys in this order, and lets go of them in the opposite order.
    fn press(&mut self, codes: &[u32]) {
        for code in codes {
            self.key(*code, true);
        }
        for code in codes.iter().rev() {
            self.key(*code, false);
        }
    }

    /// What the app gets when these keys are pressed.
    fn types(&mut self, codes: &[u32]) -> String {
        self.app.lock().unwrap().text.clear();
        self.press(codes);
        self.app.lock().unwrap().text.clone()
    }

    fn active_layout(&mut self) -> u32 {
        let state = self.f.niri_state();
        let keyboard = state.niri.seat.get_keyboard().unwrap();
        let active = keyboard.with_xkb_state(state, |context| {
            context.xkb().lock().unwrap().active_layout().0
        });
        assert_eq!(self.app.lock().unwrap().mods.3, active, "the app's layout");
        active
    }

    /// Whether these keys switch the layout, and back if pressed again.
    fn switches(&mut self, codes: &[u32]) -> bool {
        assert_eq!(self.active_layout(), 0);
        self.press(codes);
        let switched = self.active_layout() == 1;
        self.press(codes);
        assert_eq!(self.active_layout(), 0);
        assert!(self.app.lock().unwrap().down.is_empty(), "a key is stuck");
        switched
    }
}

const TWO_LAYOUTS: &str = r#""layouts":[{"layout":"us","variant":""},{"layout":"cz"}]"#;

/// What Porcelain's settings daemon sends.
#[test]
fn request_json() {
    let json = r#"{"SetInput": {
        "mouse": {
            "natural_scroll": false, "speed": 0.0, "scroll_speed": 1.0, "left_handed": false
        },
        "touchpad": {
            "natural_scroll": true, "speed": 0.0, "scroll_speed": 1.0, "left_handed": false,
            "right_click": "corner", "tap_to_click": true,
            "ignore_while_typing": true
        },
        "keyboard": {
            "layouts": [{"layout": "us", "variant": ""}], "switch_shortcut": "super_space",
            "repeat_delay": 600, "repeat_rate": 25
        }
    }}"#;
    let Request::SetInput(settings) = serde_json::from_str(json).unwrap() else {
        panic!("not SetInput");
    };
    let mut f = Fixture::new();
    f.niri_state().set_input(settings).unwrap();

    for name in ["super_space", "alt_shift", "caps_lock", "none"] {
        set_keyboard(&mut f, &format!(r#"{{"switch_shortcut":"{name}"}}"#)).unwrap();
    }
    // A misspelled value is an error, not nothing.
    let bad = r#"{"SetInput":{"keyboard":{"switch_shortcut":"super"}}}"#;
    assert!(serde_json::from_str::<Request>(bad).is_err());
}

/// Every pointer setting ends up in the config that devices are set up from, those plugged in
/// later included. One that is left out has the config's value, before and after a reload.
#[test]
fn pointer_settings_are_laid_over_the_config() {
    let text = r#"
        input {
            mouse { left-handed; middle-emulation; }
            touchpad { tap; natural-scroll; accel-speed 0.3; }
        }
    "#;
    let config = || Config::parse_mem(text).unwrap();
    let mut f = Fixture::with_porcelain_config(config());

    let all = settings(
        r#"{
            "mouse": {
                "natural_scroll": true, "speed": -0.5, "scroll_speed": 2, "left_handed": false
            },
            "touchpad": {
                "natural_scroll": false, "speed": 0.75, "scroll_speed": 0.5, "left_handed": true,
                "tap_to_click": false, "ignore_while_typing": true
            }
        }"#,
    );
    f.niri_state().set_input(all).unwrap();

    for reload in [false, true] {
        if reload {
            f.niri_state().reload_config(Ok(config()));
        }
        let config = f.niri().config.borrow();

        let c = &config.input.mouse;
        assert!(c.natural_scroll && !c.left_handed);
        assert_eq!(c.accel_speed, FloatOrInt(-0.5));
        assert_eq!(c.scroll_factor.unwrap().h_v_factors(), (2., 2.));
        assert!(c.middle_emulation, "not a setting: the config's");

        // They follow the mouse.
        let c = &config.input.trackpoint;
        assert!(c.natural_scroll && !c.left_handed);
        assert_eq!(c.accel_speed, FloatOrInt(-0.5));
        let c = &config.input.trackball;
        assert!(c.natural_scroll && !c.left_handed);
        assert_eq!(c.accel_speed, FloatOrInt(-0.5));

        let c = &config.input.touchpad;
        assert!(!c.natural_scroll && c.left_handed && !c.tap && c.dwt);
        assert_eq!(c.accel_speed, FloatOrInt(0.75));
        assert_eq!(c.scroll_factor.unwrap().h_v_factors(), (0.5, 0.5));
    }

    // A request replaces the one before.
    let one = settings(r#"{"touchpad":{"tap_to_click":false}}"#);
    f.niri_state().set_input(one).unwrap();
    {
        let config = f.niri().config.borrow();
        assert!(config.input.mouse.left_handed && !config.input.mouse.natural_scroll);
        assert_eq!(config.input.trackpoint, Default::default());
        let c = &config.input.touchpad;
        assert!(!c.tap && c.natural_scroll && !c.left_handed && !c.dwt);
        assert_eq!(c.accel_speed, FloatOrInt(0.3));
        assert_eq!(c.scroll_factor, None);
    }

    // The config changes under it.
    f.niri_state().reload_config(Ok(
        Config::parse_mem("input { touchpad { tap; dwt; }; }").unwrap()
    ));
    assert!(!f.niri().config.borrow().input.touchpad.tap);
    f.niri_state().set_input(InputSettings::default()).unwrap();
    let config = f.niri().config.borrow();
    assert!(config.input.touchpad.tap && config.input.touchpad.dwt);
    assert!(!config.input.mouse.left_handed);
}

/// What makes pressing a touchpad down a right click. Something niri doesn't know counts as not
/// said, and doesn't stop the other settings.
#[test]
fn right_click_is_laid_over_the_config() {
    use ClickMethod::{ButtonAreas, Clickfinger};

    for (config, usual) in [
        ("", None),
        (r#"click-method "clickfinger""#, Some(Clickfinger)),
        (r#"click-method "button-areas""#, Some(ButtonAreas)),
    ] {
        let config = || Config::parse_mem(&format!("input {{ touchpad {{\n{config}\n}}; }}"));
        let mut f = Fixture::with_porcelain_config(config().unwrap());
        for (right_click, method) in [
            (r#""corner""#, Some(ButtonAreas)),
            (r#""two_fingers""#, Some(Clickfinger)),
            (r#""three_fingers""#, usual),
            (r#""corner""#, Some(ButtonAreas)),
            ("null", usual),
        ] {
            let json = format!(
                r#"{{"touchpad":{{"right_click":{right_click},"left_handed":true,
                     "tap_to_click":true}}}}"#
            );
            f.niri_state().set_input(settings(&json)).unwrap();
            for reload in [false, true] {
                if reload {
                    f.niri_state().reload_config(Ok(config().unwrap()));
                }
                let config = f.niri().config.borrow();
                let c = &config.input.touchpad;
                assert_eq!(c.click_method, method, "{right_click} over {usual:?}");
                assert!(c.left_handed && c.tap);
            }
        }
        // Not said at all.
        f.niri_state()
            .set_input(settings(r#"{"touchpad":{"right_click":"corner"}}"#))
            .unwrap();
        f.niri_state()
            .set_input(settings(r#"{"touchpad":{"left_handed":true}}"#))
            .unwrap();
        assert_eq!(f.niri().config.borrow().input.touchpad.click_method, usual);
    }
}

#[test]
fn scroll_speed_reaches_apps() {
    let mut s = scene("");
    s.f.niri_state().move_cursor((960., 500.).into());
    s.sync();
    let mut scrolled = |json: &str| {
        s.f.niri_state().set_input(settings(json)).unwrap();
        // A wheel, a trackpoint and a touchpad.
        [
            AxisSource::Wheel,
            AxisSource::Continuous,
            AxisSource::Finger,
        ]
        .map(|source| {
            s.app.lock().unwrap().scrolled = 0.;
            let event = InputEvent::<Fake>::PointerAxis {
                event: FakeScroll(source),
            };
            s.f.niri_state().process_input_event(event);
            s.sync();
            s.app.lock().unwrap().scrolled
        })
    };
    assert_eq!(scrolled("{}"), [10., 10., 10.]);
    assert_eq!(
        scrolled(r#"{"mouse":{"scroll_speed":2},"touchpad":{"scroll_speed":0.5}}"#),
        [20., 20., 5.]
    );
}

/// Connects to niri's socket. Its name must differ between tests.
fn connect(f: &mut Fixture, name: &str) -> UnixStream {
    let name = format!("test-{name}-{}", std::process::id());
    let server = IpcServer::start(&f.niri().event_loop, Some(name.as_ref())).unwrap();
    let socket = UnixStream::connect(server.socket_path.as_ref().unwrap()).unwrap();
    f.niri().ipc_server = Some(server);
    f.niri_state().ipc_keyboard_layouts_changed();
    socket.set_nonblocking(true).unwrap();
    socket
}

/// Sends a request and waits for the reply.
fn request(f: &mut Fixture, socket: &mut UnixStream, request: &str) -> String {
    writeln!(socket, "{request}").unwrap();
    let mut reply = Vec::new();
    while !reply.ends_with(b"\n") {
        f.dispatch();
        let mut buf = [0; 1024];
        match socket.read(&mut buf) {
            Ok(n) => reply.extend_from_slice(&buf[..n]),
            Err(err) => assert_eq!(err.kind(), std::io::ErrorKind::WouldBlock),
        }
    }
    String::from_utf8(reply).unwrap()
}

/// The way the settings daemon does it: through the socket, with a reply once it's applied.
#[test]
fn request_through_the_socket() {
    let mut f = Fixture::with_porcelain_config(Config::default());
    let mut socket = connect(&mut f, "input");
    let mut request = |f: &mut Fixture, settings: &str| {
        request(f, &mut socket, &format!(r#"{{"SetInput":{settings}}}"#))
    };

    let reply = request(&mut f, r#"{"mouse":{"speed":0.5}}"#);
    assert_eq!(reply, "{\"Ok\":\"Handled\"}\n");
    let speed = |f: &mut Fixture| f.niri().config.borrow().input.mouse.accel_speed;
    assert_eq!(speed(&mut f), FloatOrInt(0.5));

    let reply = request(&mut f, r#"{"mouse":{"speed":5}}"#);
    assert_eq!(
        reply,
        "{\"Err\":\"mouse speed must be from -1 to 1, not 5\"}\n"
    );
    assert_eq!(speed(&mut f), FloatOrInt(0.5));
}

#[test]
fn key_repeat_reaches_apps() {
    let config = "input { keyboard { repeat-delay 400; repeat-rate 30; }; }";
    let mut s = scene(config);
    assert_eq!(s.app.lock().unwrap().repeat, (30, 400));

    s.set(r#"{"repeat_delay":250,"repeat_rate":50}"#);
    assert_eq!(s.app.lock().unwrap().repeat, (50, 250));

    let reloaded = Config::parse_mem(config).unwrap();
    s.f.niri_state().reload_config(Ok(reloaded));
    s.sync();
    assert_eq!(s.app.lock().unwrap().repeat, (50, 250));

    s.set(r#"{"repeat_rate":0}"#);
    assert_eq!(s.app.lock().unwrap().repeat, (0, 400));
    // niri's own shortcuts repeat from here.
    let input = &s.f.niri().config.borrow().input.keyboard;
    assert_eq!((input.repeat_rate, input.repeat_delay), (0, 400));
}

#[test]
fn layouts_reach_apps() {
    let mut s = scene("");
    assert_eq!(s.app.lock().unwrap().layouts(), ["English (US)"]);
    assert_eq!(s.types(&[KEY_2]), "2");

    s.set(r#"{"layouts":[{"layout":"cz"}]}"#);
    assert_eq!(s.app.lock().unwrap().layouts(), ["Czech"]);
    assert_eq!(s.types(&[KEY_2, KEY_Y]), "ěz");

    s.set(r#"{"layouts":[{"layout":"cz","variant":"qwerty"}]}"#);
    assert_eq!(s.types(&[KEY_2, KEY_Y]), "ěy");

    // A reload keeps it, also one that changes the config's own layout.
    for config in ["", "input { keyboard { xkb { layout \"de\"; }; }; }"] {
        let config = Config::parse_mem(config).unwrap();
        s.f.niri_state().reload_config(Ok(config));
        s.sync();
        assert_eq!(s.app.lock().unwrap().layouts(), ["Czech (QWERTY)"]);
    }

    // Without layouts, the config's again.
    s.set("{}");
    assert_eq!(s.app.lock().unwrap().layouts(), ["German"]);
}

/// A request that changes nothing doesn't send apps another keymap, and neither does one that
/// changes something else.
#[test]
fn the_keymap_is_sent_only_when_it_changes() {
    let mut s = scene("");
    s.set(&format!("{{{TWO_LAYOUTS}}}"));
    let sent = s.app.lock().unwrap().keymaps.len();
    s.set(&format!("{{{TWO_LAYOUTS}}}"));
    s.set(&format!(r#"{{{TWO_LAYOUTS},"repeat_rate":40}}"#));
    s.set(&format!(
        r#"{{{TWO_LAYOUTS},"repeat_rate":40,"switch_shortcut":"super_space"}}"#
    ));
    assert_eq!(s.app.lock().unwrap().keymaps.len(), sent);
}

/// Bad values are errors, and nothing from their request is applied.
#[test]
fn errors_change_nothing() {
    let mut s = scene("");
    let good = r#"{
        "mouse": {"speed": 0.5},
        "keyboard": {"layouts": [{"layout": "cz"}], "repeat_rate": 40}
    }"#;
    s.f.niri_state().set_input(settings(good)).unwrap();
    s.sync();
    let sent = s.app.lock().unwrap().keymaps.len();

    let bad = [
        (r#""mouse":{"speed":1.5}"#, "mouse speed"),
        (r#""mouse":{"speed":-1.01}"#, "mouse speed"),
        (r#""mouse":{"scroll_speed":0}"#, "mouse scroll_speed"),
        (r#""touchpad":{"speed":2}"#, "touchpad speed"),
        (r#""touchpad":{"scroll_speed":11}"#, "touchpad scroll_speed"),
        (r#""keyboard":{"repeat_delay":0}"#, "repeat_delay"),
        (r#""keyboard":{"repeat_rate":200}"#, "repeat_rate"),
        (r#""keyboard":{"layouts":[]}"#, "number of layouts"),
        (r#""keyboard":{"layouts":[{"layout":"zz"}]}"#, "\"zz\""),
        (r#""keyboard":{"layouts":[{"layout":""}]}"#, "bad"),
        (r#""keyboard":{"layouts":[{"layout":"us,de"}]}"#, "us,de"),
        (r#""keyboard":{"layouts":[{"layout":"us(intl)"}]}"#, "bad"),
        (
            r#""keyboard":{"layouts":[{"layout":"us"},{"layout":"cz","variant":"nope"}]}"#,
            "nope",
        ),
        (
            r#""keyboard":{"layouts":[{"layout":"us"},{"layout":"cz"},{"layout":"de"},
               {"layout":"fr"},{"layout":"es"}]}"#,
            "number of layouts",
        ),
    ];
    for (bad, reason) in bad {
        // With something good that must not be applied either.
        let json = format!(r#"{{"touchpad":{{"tap_to_click":true}},{bad}}}"#);
        let json = if bad.starts_with("\"touchpad") {
            format!(r#"{{"mouse":{{"left_handed":true}},{bad}}}"#)
        } else {
            json
        };
        let err = s.f.niri_state().set_input(settings(&json)).unwrap_err();
        assert!(err.contains(reason), "{bad}: {err}");
        s.sync();

        let config = s.f.niri().config.borrow();
        assert_eq!(config.input.mouse.accel_speed, FloatOrInt(0.5), "{bad}");
        assert!(!config.input.mouse.left_handed && !config.input.touchpad.tap);
        let app = s.app.lock().unwrap();
        assert_eq!(app.repeat.0, 40, "{bad}");
        assert_eq!(app.keymaps.len(), sent, "{bad}");
    }
    assert_eq!(s.types(&[KEY_2]), "ě");

    // The settings that were good still survive a reload.
    s.f.niri_state().reload_config(Ok(Config::default()));
    assert_eq!(s.types(&[KEY_2]), "ě");
}

/// Four layouts is what fits.
#[test]
fn four_layouts() {
    let mut s = scene("");
    s.set(
        r#"{"layouts":[{"layout":"us"},{"layout":"cz"},{"layout":"de"},{"layout":"fr"}],
            "switch_shortcut":"super_space"}"#,
    );
    assert_eq!(s.app.lock().unwrap().layouts().len(), 4);
    for expected in [1, 2, 3, 0] {
        s.press(&[KEY_LEFTMETA, KEY_SPACE]);
        assert_eq!(s.active_layout(), expected);
    }
}

#[test]
fn each_shortcut_switches_layouts() {
    let shortcuts: [(&str, &[u32]); 3] = [
        ("super_space", &[KEY_LEFTMETA, KEY_SPACE]),
        ("alt_shift", &[KEY_LEFTALT, KEY_LEFTSHIFT]),
        ("caps_lock", &[KEY_CAPSLOCK]),
    ];
    let mut s = scene("");
    for chosen in ["super_space", "alt_shift", "caps_lock", "none"] {
        s.set(&format!(
            r#"{{{TWO_LAYOUTS},"switch_shortcut":"{chosen}"}}"#
        ));
        for (name, keys) in shortcuts {
            assert_eq!(s.switches(keys), name == chosen, "{name}, chosen: {chosen}");
        }
        // Caps Lock isn't left on, and typing works.
        assert_eq!(s.types(&[KEY_Y]), "y");
    }

    s.set(&format!(
        r#"{{{TWO_LAYOUTS},"switch_shortcut":"super_space"}}"#
    ));
    s.press(&[KEY_LEFTMETA, KEY_SPACE]);
    assert_eq!(s.types(&[KEY_2]), "ě");
    // The app doesn't see the Space.
    assert_eq!(s.types(&[KEY_LEFTMETA, KEY_SPACE]), "");
}

/// Alt+Shift is also the start of other shortcuts, such as Alt+Shift+Tab.
#[test]
fn alt_shift_alone_switches() {
    let mut s = scene("");
    s.set(&format!(
        r#"{{{TWO_LAYOUTS},"switch_shortcut":"alt_shift"}}"#
    ));

    assert!(s.switches(&[KEY_LEFTSHIFT, KEY_LEFTALT]));
    assert!(!s.switches(&[KEY_LEFTALT]));
    assert!(!s.switches(&[KEY_LEFTSHIFT]));
    assert!(!s.switches(&[KEY_LEFTALT, KEY_LEFTSHIFT, KEY_TAB]));
    assert!(!s.switches(&[KEY_LEFTALT, KEY_LEFTSHIFT, KEY_2]));
    assert!(!s.switches(&[KEY_LEFTMETA, KEY_LEFTALT, KEY_LEFTSHIFT]));

    // Alt+Tab, then Shift to go back, without a Tab after it.
    s.key(KEY_LEFTALT, true);
    s.press(&[KEY_TAB]);
    s.press(&[KEY_LEFTSHIFT]);
    s.key(KEY_LEFTALT, false);
    assert_eq!(s.active_layout(), 0);

    // Alt+Shift+click.
    s.key(KEY_LEFTALT, true);
    s.key(KEY_LEFTSHIFT, true);
    s.click();
    s.key(KEY_LEFTSHIFT, false);
    s.key(KEY_LEFTALT, false);
    assert_eq!(s.active_layout(), 0);

    // Shift again while Alt stays down switches again.
    s.key(KEY_LEFTALT, true);
    s.press(&[KEY_LEFTSHIFT]);
    assert_eq!(s.active_layout(), 1);
    s.press(&[KEY_LEFTSHIFT]);
    assert_eq!(s.active_layout(), 0);
    s.key(KEY_LEFTALT, false);
}

/// With one layout there is nothing to switch, so the keys keep doing what they do.
#[test]
fn one_layout_leaves_the_keys_alone() {
    let mut s = scene("");
    let one = r#""layouts":[{"layout":"us"}]"#;
    s.set(&format!(r#"{{{one},"switch_shortcut":"caps_lock"}}"#));
    s.press(&[KEY_CAPSLOCK]);
    assert_eq!(s.types(&[KEY_Y]), "Y");
    s.press(&[KEY_CAPSLOCK]);

    s.set(&format!(r#"{{{one},"switch_shortcut":"super_space"}}"#));
    assert_eq!(s.types(&[KEY_LEFTMETA, KEY_SPACE]), " ");
}

/// Shift+Caps Lock is Caps Lock while Caps Lock switches layouts.
#[test]
fn caps_lock_is_still_there() {
    let mut s = scene("");
    s.set(&format!(
        r#"{{{TWO_LAYOUTS},"switch_shortcut":"caps_lock"}}"#
    ));
    s.press(&[KEY_LEFTSHIFT, KEY_CAPSLOCK]);
    assert_eq!(s.active_layout(), 0);
    assert_eq!(s.types(&[KEY_Y]), "Y");
}

/// A bind the user made for the same keys wins.
#[test]
fn a_bind_in_the_config_wins() {
    let mut s = scene("binds { Super+Space { close-window; }; }");
    s.set(&format!(
        r#"{{{TWO_LAYOUTS},"switch_shortcut":"super_space"}}"#
    ));
    s.press(&[KEY_LEFTMETA, KEY_SPACE]);
    assert_eq!(s.active_layout(), 0);
}

/// Without layouts, those the installer set up (locale1) stay. Its own shortcut stays as well,
/// until one is chosen.
#[cfg(feature = "dbus")]
#[test]
fn the_installers_layouts_stay() {
    use crate::dbus::freedesktop_locale1::Locale1ToNiri;

    let installed = |layout: &str| {
        Locale1ToNiri::XkbChanged(Xkb {
            layout: String::from(layout),
            options: Some(String::from("grp:alt_shift_toggle,compose:ralt")),
            ..Default::default()
        })
    };
    let options = |s: &mut Scene| {
        let xkb = s.f.niri().xkb_with_settings(&Xkb::default());
        xkb.options.unwrap()
    };

    let mut s = scene("");
    s.f.niri_state().on_locale1_msg(installed("cz,us"));
    s.set(r#"{"repeat_rate":40}"#);
    assert_eq!(s.app.lock().unwrap().layouts(), ["Czech", "English (US)"]);
    assert_eq!(options(&mut s), "grp:alt_shift_toggle,compose:ralt");

    // Only the shortcut: the layouts stay, and the other options.
    s.set(r#"{"switch_shortcut":"super_space"}"#);
    assert_eq!(s.app.lock().unwrap().layouts(), ["Czech", "English (US)"]);
    assert_eq!(options(&mut s), "compose:ralt");
    assert!(s.switches(&[KEY_LEFTMETA, KEY_SPACE]));
    assert!(!s.switches(&[KEY_LEFTALT, KEY_LEFTSHIFT]));
    s.set(r#"{"switch_shortcut":"caps_lock"}"#);
    assert!(s.switches(&[KEY_CAPSLOCK]));

    // The system's layouts change while they're used, and while they're not.
    s.f.niri_state().on_locale1_msg(installed("de,us"));
    s.sync();
    assert_eq!(s.app.lock().unwrap().layouts(), ["German", "English (US)"]);
    assert!(s.switches(&[KEY_CAPSLOCK]));
    s.set(r#"{"layouts":[{"layout":"fr"}]}"#);
    s.f.niri_state().on_locale1_msg(installed("es"));
    s.sync();
    assert_eq!(s.app.lock().unwrap().layouts(), ["French"]);
    s.set("{}");
    assert_eq!(s.app.lock().unwrap().layouts(), ["Spanish"]);
}

/// Adding a layout doesn't switch away from the one in use, and Num Lock stays on, also for apps.
#[test]
fn changing_layouts_keeps_the_rest_of_the_keyboard() {
    let mut s = scene("");
    s.press(&[KEY_NUMLOCK]);
    assert_eq!(s.types(&[KEY_KP7]), "7");

    s.set(&format!(
        r#"{{{TWO_LAYOUTS},"switch_shortcut":"super_space"}}"#
    ));
    assert_eq!(s.types(&[KEY_KP7]), "7");

    s.press(&[KEY_LEFTMETA, KEY_SPACE]);
    s.set(r#"{"layouts":[{"layout":"us"},{"layout":"de"},{"layout":"cz"}]}"#);
    assert_eq!(s.active_layout(), 2);
    assert_eq!(s.types(&[KEY_2]), "ě");
    assert_eq!(s.types(&[KEY_KP7]), "7");

    // The one in use is gone: the first one.
    s.set(r#"{"layouts":[{"layout":"de"},{"layout":"us"}]}"#);
    assert_eq!(s.active_layout(), 0);
}

/// Keys held while the layout changes aren't stuck afterwards.
#[test]
fn no_key_gets_stuck() {
    let mut s = scene("");
    for held in [
        KEY_LEFTSHIFT,
        KEY_LEFTMETA,
        KEY_LEFTALT,
        KEY_CAPSLOCK,
        KEY_Y,
    ] {
        for json in [
            format!(r#"{{{TWO_LAYOUTS},"switch_shortcut":"caps_lock"}}"#),
            String::from("{}"),
        ] {
            s.key(held, true);
            s.set(&json);
            s.key(held, false);
            {
                let app = s.app.lock().unwrap();
                assert!(app.down.is_empty(), "{held}");
                assert_eq!(app.mods.0, 0, "{held}");
            }
            let keyboard = s.f.niri().seat.get_keyboard().unwrap();
            assert!(keyboard.pressed_keys().is_empty());
            let mods = keyboard.modifier_state();
            assert!(!mods.shift && !mods.logo && !mods.alt && !mods.ctrl);
        }
    }

    // Held for the shortcut itself, and let go in the other order.
    s.set(&format!(
        r#"{{{TWO_LAYOUTS},"switch_shortcut":"super_space"}}"#
    ));
    s.key(KEY_LEFTMETA, true);
    s.key(KEY_SPACE, true);
    s.key(KEY_LEFTMETA, false);
    s.key(KEY_SPACE, false);
    assert_eq!(s.active_layout(), 1);
    let app = s.app.lock().unwrap();
    assert_eq!((app.down.len(), app.mods.0), (0, 0));
}

/// Shortcuts with a letter work when no layout has Latin letters.
#[test]
fn shortcuts_work_with_only_a_russian_layout() {
    let mut s = scene("binds { Super+Y { focus-workspace 2; }; }");
    s.set(r#"{"layouts":[{"layout":"ru"}]}"#);
    assert_eq!(s.types(&[KEY_Y]), "н");
    assert_eq!(s.types(&[KEY_LEFTMETA, KEY_Y]), "", "the bind takes it");
}

/// Virtual devices that go through the kernel and libinput, as real ones do.
///
/// `cargo test porcelain_input -- --ignored`, as root and with /dev/uinput, for example in
/// `docker run --privileged`. Without a running udev: it writes what udev would know about each
/// device to /run/udev/data.
mod real {
    use std::fs::{self, OpenOptions};
    use std::os::fd::{AsRawFd as _, OwnedFd};
    use std::os::unix::fs::OpenOptionsExt as _;
    use std::path::Path;
    use std::process::Command;
    use std::thread::sleep;
    use std::time::Duration;

    use ::input::event::pointer::{ButtonState, PointerEvent};
    use ::input::event::EventTrait as _;
    use ::input::{ClickMethod, Device, Libinput, LibinputInterface};
    use smithay::backend::libinput::LibinputInputBackend;

    use super::*;

    struct Open;

    impl LibinputInterface for Open {
        fn open_restricted(&mut self, path: &Path, flags: i32) -> Result<OwnedFd, i32> {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(flags)
                .open(path);
            file.map(Into::into)
                .map_err(|err| err.raw_os_error().unwrap())
        }

        fn close_restricted(&mut self, fd: OwnedFd) {
            drop(fd);
        }
    }

    // From linux/uinput.h and linux/input-event-codes.h.
    const UI_DEV_CREATE: u64 = 0x5501;
    const UI_DEV_SETUP: u64 = 0x405c_5503;
    const UI_ABS_SETUP: u64 = 0x401c_5504;
    const UI_SET_EVBIT: u64 = 0x4004_5564;
    const UI_SET_KEYBIT: u64 = 0x4004_5565;
    const UI_SET_RELBIT: u64 = 0x4004_5566;
    const UI_SET_PROPBIT: u64 = 0x4004_556e;
    const UI_GET_SYSNAME: u64 = 0x8040_552c;
    const EV_KEY: u64 = 1;
    const EV_REL: u64 = 2;
    const EV_ABS: u64 = 3;
    const BUS_I8042: u16 = 0x11;

    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Mouse,
        /// A touchpad that is pressed down itself.
        Clickpad,
        /// A touchpad with buttons next to it.
        PadWithButtons,
    }

    /// Makes a device and returns it with its node in /dev.
    fn plug_in(name: &str, udev: &str, kind: Kind) -> (File, String) {
        let touchpad = kind != Kind::Mouse;
        let file = OpenOptions::new().write(true).open("/dev/uinput").unwrap();
        let fd = file.as_raw_fd();
        let ioctl = |request: u64, value: u64| {
            let res = unsafe { libc::ioctl(fd, request as _, value) };
            assert!(res >= 0, "{}", std::io::Error::last_os_error());
        };

        ioctl(UI_SET_EVBIT, EV_KEY);
        if touchpad {
            // BTN_LEFT, BTN_TOOL_FINGER, BTN_TOUCH, BTN_TOOL_DOUBLETAP; INPUT_PROP_POINTER and
            // INPUT_PROP_BUTTONPAD.
            for key in [0x110, 0x145, 0x14a, 0x14d] {
                ioctl(UI_SET_KEYBIT, key);
            }
            ioctl(UI_SET_PROPBIT, 0);
            if kind == Kind::Clickpad {
                ioctl(UI_SET_PROPBIT, 2);
            } else {
                // BTN_RIGHT.
                ioctl(UI_SET_KEYBIT, 0x111);
            }
            ioctl(UI_SET_EVBIT, EV_ABS);
            // ABS_X, ABS_Y, and ABS_MT_SLOT, _POSITION_X, _POSITION_Y, _TRACKING_ID.
            for (code, maximum, resolution) in [
                (0x00, 4000, 40),
                (0x01, 2400, 40),
                (0x2f, 1, 0),
                (0x35, 4000, 40),
                (0x36, 2400, 40),
                (0x39, 65535, 0),
            ] {
                let mut setup: libc::uinput_abs_setup = unsafe { std::mem::zeroed() };
                setup.code = code;
                setup.absinfo.maximum = maximum;
                setup.absinfo.resolution = resolution;
                ioctl(UI_ABS_SETUP, &setup as *const _ as u64);
            }
        } else {
            // BTN_LEFT, BTN_RIGHT, BTN_MIDDLE; REL_X, REL_Y, REL_WHEEL.
            for key in [0x110, 0x111, 0x112] {
                ioctl(UI_SET_KEYBIT, key);
            }
            ioctl(UI_SET_EVBIT, EV_REL);
            for axis in [0, 1, 8] {
                ioctl(UI_SET_RELBIT, axis);
            }
        }
        let mut setup: libc::uinput_setup = unsafe { std::mem::zeroed() };
        setup.id.bustype = BUS_I8042;
        setup.id.vendor = 1;
        setup.id.product = 1;
        for (to, from) in setup.name.iter_mut().zip(name.bytes()) {
            *to = from as _;
        }
        ioctl(UI_DEV_SETUP, &setup as *const _ as u64);
        ioctl(UI_DEV_CREATE, 0);

        let mut sysname = [0u8; 64];
        ioctl(UI_GET_SYSNAME, sysname.as_mut_ptr() as u64);
        let sysname = String::from_utf8_lossy(&sysname);
        let sys = format!(
            "/sys/devices/virtual/input/{}",
            sysname.trim_end_matches('\0')
        );
        let node = (0..100)
            .find_map(|_| {
                sleep(Duration::from_millis(10));
                fs::read_dir(&sys).unwrap().find_map(|entry| {
                    let name = entry.unwrap().file_name().into_string().unwrap();
                    name.starts_with("event").then_some(name)
                })
            })
            .unwrap();
        let number = fs::read_to_string(format!("{sys}/{node}/dev")).unwrap();
        let (major, minor) = number.trim().split_once(':').unwrap();

        let path = format!("/dev/input/{node}");
        fs::create_dir_all("/dev/input").unwrap();
        // An old node with this number can still mean a device that is gone.
        let _ = fs::remove_file(&path);
        let args = [path.as_str(), "c", major, minor];
        assert!(Command::new("mknod").args(args).status().unwrap().success());
        fs::create_dir_all("/run/udev/data").unwrap();
        // Trackpoints and trackballs are mice to udev as well.
        let kind = if touchpad { udev } else { "ID_INPUT_MOUSE" };
        let known = format!("I:1\nE:ID_INPUT=1\nE:{kind}=1\nE:{udev}=1\n");
        fs::write(format!("/run/udev/data/c{major}:{minor}"), known).unwrap();
        (file, path)
    }

    struct Devices {
        libinput: Libinput,
        plugged: Vec<File>,
    }

    impl Devices {
        fn new() -> Self {
            Self {
                libinput: Libinput::new_from_path(Open),
                plugged: Vec::new(),
            }
        }

        fn add(&mut self, f: &mut Fixture, name: &str, udev: &str, kind: Kind) -> Device {
            let (file, path) = plug_in(name, udev, kind);
            self.plugged.push(file);
            let device = self
                .libinput
                .path_add_device(&path)
                .expect("libinput takes it");
            self.libinput.dispatch().unwrap();
            // What niri gets when a device is plugged in.
            for event in &mut self.libinput {
                if let ::input::Event::Device(::input::event::DeviceEvent::Added(event)) = event {
                    let device = event.device();
                    let mut event = InputEvent::<LibinputInputBackend>::DeviceAdded { device };
                    f.niri_state().process_libinput_event(&mut event);
                }
            }
            device
        }

        /// Presses the touchpad plugged in as number `index` down with fingers at these places
        /// and lets go. Returns the button that libinput makes of it.
        fn press(&mut self, index: usize, fingers: &[(i32, i32)]) -> u32 {
            self.touch(index, fingers, true)
        }

        /// Taps the touchpad instead.
        fn tap(&mut self, index: usize, fingers: &[(i32, i32)]) -> u32 {
            self.touch(index, fingers, false)
        }

        fn touch(&mut self, index: usize, fingers: &[(i32, i32)], press: bool) -> u32 {
            let send = |events: &[(u64, u16, i32)]| {
                for (kind, code, value) in events.iter().chain(&[(0, 0, 0)]) {
                    let mut event: libc::input_event = unsafe { std::mem::zeroed() };
                    event.type_ = *kind as u16;
                    event.code = *code;
                    event.value = *value;
                    let len = std::mem::size_of_val(&event);
                    let bytes =
                        unsafe { std::slice::from_raw_parts(&event as *const _ as *const u8, len) };
                    (&self.plugged[index]).write_all(bytes).unwrap();
                }
            };
            // BTN_TOOL_FINGER or BTN_TOOL_DOUBLETAP.
            let tool = if fingers.len() == 1 { 0x145 } else { 0x14d };

            let mut down = vec![(EV_KEY, 0x14a, 1), (EV_KEY, tool, 1)];
            let mut up = vec![(EV_KEY, 0x14a, 0), (EV_KEY, tool, 0)];
            for (slot, (x, y)) in (0..).zip(fingers) {
                down.push((EV_ABS, 0x2f, slot));
                down.push((EV_ABS, 0x39, slot + 1));
                down.push((EV_ABS, 0x35, *x));
                down.push((EV_ABS, 0x36, *y));
                up.push((EV_ABS, 0x2f, slot));
                up.push((EV_ABS, 0x39, -1));
            }
            down.push((EV_ABS, 0x00, fingers[0].0));
            down.push((EV_ABS, 0x01, fingers[0].1));

            let mut pressed = Vec::new();
            let button: [&[_]; 2] = if press {
                [&[(EV_KEY, 0x110, 1)], &[(EV_KEY, 0x110, 0)]]
            } else {
                [&[], &[]]
            };
            // After a tap, libinput waits whether it becomes a drag.
            let wait = if press { 0 } else { 300 };
            for (events, ms) in [
                (down.as_slice(), 5),
                (button[0], 5),
                (button[1], 5),
                (&up, 5),
                (&[], wait),
            ] {
                send(events);
                sleep(Duration::from_millis(ms));
                self.libinput.dispatch().unwrap();
                for event in &mut self.libinput {
                    if let ::input::Event::Pointer(PointerEvent::Button(event)) = event {
                        if event.button_state() == ButtonState::Pressed {
                            pressed.push(event.button());
                        }
                    }
                }
            }
            assert_eq!(pressed.len(), 1, "{pressed:?} {fingers:?} press {press}");
            pressed[0]
        }
    }

    /// Every pointer setting reaches a device that is already there and one plugged in later, and
    /// goes away again.
    #[test]
    #[ignore = "needs root and /dev/uinput"]
    fn real_devices_get_the_settings() {
        let mut f = Fixture::with_porcelain_config(Config::default());
        let mut devices = Devices::new();
        let mut add = |f: &mut Fixture, name: &str, udev: &str, touchpad: bool| {
            let kind = if touchpad {
                Kind::Clickpad
            } else {
                Kind::Mouse
            };
            devices.add(f, name, udev, kind)
        };

        let mut before = Vec::new();
        before.push((add(&mut f, "mouse", "ID_INPUT_MOUSE", false), false));
        before.push((
            add(&mut f, "trackpoint", "ID_INPUT_POINTINGSTICK", false),
            false,
        ));
        before.push((add(&mut f, "trackball", "ID_INPUT_TRACKBALL", false), false));
        before.push((add(&mut f, "touchpad", "ID_INPUT_TOUCHPAD", true), true));

        fn check(devices: &[(Device, bool)], set: bool) {
            for (device, touchpad) in devices {
                let name = device.name().to_string();
                let speed = match (set, touchpad) {
                    (false, _) => 0.,
                    (true, false) => -0.5,
                    (true, true) => 0.75,
                };
                assert_eq!(device.config_accel_speed(), speed, "{name}");
                assert_eq!(device.config_scroll_natural_scroll_enabled(), set, "{name}");
                assert_eq!(device.config_left_handed(), set, "{name}");
                if *touchpad {
                    assert!(device.config_dwt_is_available());
                    assert_eq!(device.config_tap_enabled(), set, "{name}");
                    assert_eq!(device.config_dwt_enabled(), set, "{name}");
                }
            }
        }

        check(&before, false);
        let all = settings(
            r#"{
                "mouse": {"natural_scroll": true, "speed": -0.5, "left_handed": true},
                "touchpad": {
                    "natural_scroll": true, "speed": 0.75, "left_handed": true,
                    "tap_to_click": true, "ignore_while_typing": true
                }
            }"#,
        );
        f.niri_state().set_input(all).unwrap();
        check(&before, true);

        let after = [
            (add(&mut f, "mouse 2", "ID_INPUT_MOUSE", false), false),
            (add(&mut f, "touchpad 2", "ID_INPUT_TOUCHPAD", true), true),
        ];
        check(&after, true);

        f.niri_state().reload_config(Ok(Config::default()));
        check(&before, true);
        check(&after, true);

        f.niri_state().set_input(InputSettings::default()).unwrap();
        check(&before, false);
        check(&after, false);
    }

    /// What makes pressing a touchpad down a right click, at once and for a touchpad plugged in
    /// later. One with buttons of its own can't do either and doesn't mind.
    #[test]
    #[ignore = "needs root and /dev/uinput"]
    fn right_click_on_real_touchpads() {
        const LEFT: u32 = 0x110;
        const RIGHT: u32 = 0x111;
        const MIDDLE: &[(i32, i32)] = &[(2000, 1000)];
        // Not at the very edge, where libinput takes a tap for a palm.
        const CORNER: &[(i32, i32)] = &[(3400, 2100)];
        const OTHER_CORNER: &[(i32, i32)] = &[(600, 2100)];
        const TWO_FINGERS: &[(i32, i32)] = &[(1600, 1000), (2400, 1000)];

        let mut f = Fixture::with_porcelain_config(Config::default());
        let mut devices = Devices::new();
        let pad = "ID_INPUT_TOUCHPAD";
        let mut socket = connect(&mut f, "touchpads");
        let mut touchpads = |f: &mut Fixture| request(f, &mut socket, r#""Touchpads""#);
        assert_eq!(touchpads(&mut f), "{\"Ok\":{\"Touchpads\":[]}}\n");

        devices.add(&mut f, "mouse", "ID_INPUT_MOUSE", Kind::Mouse);
        let mut pads = vec![devices.add(&mut f, "clickpad", pad, Kind::Clickpad)];
        let buttons = devices.add(&mut f, "with buttons", pad, Kind::PadWithButtons);
        assert_eq!(buttons.config_click_methods(), []);
        assert_eq!(
            touchpads(&mut f).trim_end(),
            r#"{"Ok":{"Touchpads":[{"name":"clickpad","right_click":["corner","two_fingers"]},{"name":"with buttons","right_click":[]}]}}"#
        );
        let usual = pads[0].config_click_default_method();
        assert_eq!(usual, Some(ClickMethod::ButtonAreas));

        let set = |f: &mut Fixture, right_click: &str, left_handed: bool| {
            let json = format!(
                r#"{{"touchpad":{{"right_click":"{right_click}","left_handed":{left_handed}}}}}"#
            );
            f.niri_state().set_input(settings(&json)).unwrap();
        };

        set(&mut f, "two_fingers", false);
        assert_eq!(
            pads[0].config_click_method(),
            Some(ClickMethod::Clickfinger)
        );
        assert_eq!(devices.press(1, MIDDLE), LEFT);
        assert_eq!(devices.press(1, CORNER), LEFT);
        assert_eq!(devices.press(1, TWO_FINGERS), RIGHT);

        pads.push(devices.add(&mut f, "clickpad 2", pad, Kind::Clickpad));
        assert_eq!(
            pads[1].config_click_method(),
            Some(ClickMethod::Clickfinger)
        );
        assert_eq!(devices.press(3, TWO_FINGERS), RIGHT);

        set(&mut f, "corner", false);
        for (index, pad) in [(1, &pads[0]), (3, &pads[1])] {
            assert_eq!(pad.config_click_method(), Some(ClickMethod::ButtonAreas));
            assert_eq!(devices.press(index, MIDDLE), LEFT);
            assert_eq!(devices.press(index, CORNER), RIGHT);
            assert_eq!(devices.press(index, TWO_FINGERS), LEFT);
        }

        // Left-handed: the corner is the bottom left one, and two fingers stay a right click.
        set(&mut f, "corner", true);
        assert_eq!(devices.press(1, MIDDLE), LEFT);
        assert_eq!(devices.press(1, CORNER), LEFT);
        assert_eq!(devices.press(1, OTHER_CORNER), RIGHT);
        set(&mut f, "two_fingers", true);
        assert_eq!(devices.press(1, MIDDLE), LEFT);
        assert_eq!(devices.press(1, OTHER_CORNER), LEFT);
        assert_eq!(devices.press(1, TWO_FINGERS), RIGHT);

        // It is only about pressing: tapping is the same in both, and also when left-handed.
        for right_click in ["corner", "two_fingers"] {
            for left_handed in [false, true] {
                let json = format!(
                    r#"{{"touchpad":{{"right_click":"{right_click}","left_handed":{left_handed},
                         "tap_to_click":true}}}}"#
                );
                f.niri_state().set_input(settings(&json)).unwrap();
                assert_eq!(devices.tap(1, MIDDLE), LEFT, "{json}");
                assert_eq!(devices.tap(1, CORNER), LEFT, "{json}");
                assert_eq!(devices.tap(1, TWO_FINGERS), RIGHT, "{json}");
            }
        }

        set(&mut f, "two_fingers", false);
        set(&mut f, "something else", false);
        assert_eq!(pads[0].config_click_method(), usual);

        assert_eq!(buttons.config_click_method(), None);
    }
}
