//! Porcelain: `Mod { ... }` in the binds: Mod pressed and let go of alone, like the Windows key for
//! the Start menu.
//!
//! It acts when the key comes up, and only if nothing else was used meanwhile. What it opens needs
//! a moment before it has the keyboard, and people type on right away. So the keys wait for it
//! here; otherwise the first letters would land in the window before.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use calloop::timer::{TimeoutAction, Timer};
use calloop::RegistrationToken;
use niri_config::{Action, Bind, ModKey, Trigger};
use smithay::backend::input::{
    Axis, ButtonState, Event as _, InputBackend, InputEvent, KeyState, KeyboardKeyEvent,
    PointerAxisEvent, PointerButtonEvent as _,
};
use smithay::input::keyboard::{Keycode, Keysym};

use super::{allowed_during_screenshot, allowed_when_locked};
use crate::niri::{KeyboardFocus, State};

/// How long the keys wait at most, when nothing takes the keyboard.
const LONGEST_WAIT: Duration = Duration::from_millis(500); // not a design value

#[derive(Default)]
pub struct ModAlone {
    /// Mod is down, nothing else was used, and this is what it does when it comes up.
    ready: Option<(Keycode, Bind)>,
    /// It came up.
    tapped: Option<Bind>,
    /// The mouse buttons that are down.
    buttons: HashSet<u32>,
    waiting: Option<WaitingKeys>,
}

struct WaitingKeys {
    keys: Vec<KeyPress>,
    /// What had the keyboard when they began to wait.
    focus: KeyboardFocus,
    since: Instant,
    timer: RegistrationToken,
}

/// A key that was pressed or let go of, from any backend.
#[derive(Debug, Clone, Copy)]
pub struct KeyPress {
    key_code: Keycode,
    state: KeyState,
    pub time: u32,
}

impl KeyPress {
    pub fn new<I: InputBackend>(event: &I::KeyboardKeyEvent) -> Self {
        Self {
            key_code: event.key_code(),
            state: event.state(),
            time: event.time_msec(),
        }
    }

    pub fn key_code(&self) -> Keycode {
        self.key_code
    }

    pub fn state(&self) -> KeyState {
        self.state
    }
}

fn is_mod_key(key: Keysym, mod_key: ModKey) -> bool {
    match mod_key {
        ModKey::Super => matches!(key, Keysym::Super_L | Keysym::Super_R),
        ModKey::Alt => matches!(key, Keysym::Alt_L | Keysym::Alt_R),
        ModKey::Shift => matches!(key, Keysym::Shift_L | Keysym::Shift_R),
        ModKey::Ctrl => matches!(key, Keysym::Control_L | Keysym::Control_R),
        ModKey::IsoLevel3Shift => key == Keysym::ISO_Level3_Shift,
        ModKey::IsoLevel5Shift => key == Keysym::ISO_Level5_Shift,
    }
}

/// Whether this scrolls. Lifting the fingers after scrolling is an event, too.
fn scrolls<I: InputBackend>(event: &I::PointerAxisEvent) -> bool {
    [Axis::Horizontal, Axis::Vertical].into_iter().any(|axis| {
        let amounts = [event.amount(axis), event.amount_v120(axis)];
        amounts.into_iter().flatten().any(|amount| amount != 0.)
    })
}

#[cfg(test)]
impl ModAlone {
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }
}

impl State {
    /// A key from a keyboard, before anything else sees it.
    pub fn on_key(&mut self, key: KeyPress, consumed_by_a11y: &mut bool) {
        let mod_alone = &mut self.niri.mod_alone;
        if let Some(waiting) = &mut mod_alone.waiting {
            waiting.keys.push(key);
            return;
        }
        if key.state == KeyState::Pressed {
            mod_alone.ready = None;
        }

        self.on_keyboard(key, consumed_by_a11y);

        let Some(bind) = self.niri.mod_alone.tapped.take() else {
            return;
        };
        let opens_something = matches!(
            bind.action,
            Action::Spawn(_) | Action::SpawnSh(_) | Action::ShellKey(_, _)
        );
        self.handle_bind(bind);
        if opens_something {
            self.let_keys_wait();
        }
    }

    /// The same key, once niri knows which one it is, and that a screen reader didn't take it.
    pub fn watch_mod_key(
        &mut self,
        key: Option<Keysym>,
        key_code: Keycode,
        pressed: bool,
        mod_key: ModKey,
        is_inhibiting_shortcuts: bool,
    ) {
        if !pressed {
            let ready = self.niri.mod_alone.ready.take();
            if let Some((_, bind)) = ready.filter(|(code, _)| *code == key_code) {
                if self.can_use_mod_alone(&bind, is_inhibiting_shortcuts) {
                    self.niri.mod_alone.tapped = Some(bind);
                }
            }
            return;
        }

        let is_first = self.niri.seat.get_keyboard().unwrap().pressed_keys().len() == 1;
        if !is_first || !key.is_some_and(|key| is_mod_key(key, mod_key)) {
            return;
        }
        let bind = {
            let config = self.niri.config.borrow();
            let mut binds = config.binds.0.iter();
            binds
                .find(|bind| bind.key.trigger == Trigger::ModAlone)
                .cloned()
        };
        if let Some(bind) = bind {
            if self.can_use_mod_alone(&bind, is_inhibiting_shortcuts) {
                self.niri.mod_alone.ready = Some((key_code, bind));
            }
        }
    }

    fn can_use_mod_alone(&self, bind: &Bind, is_inhibiting_shortcuts: bool) -> bool {
        let niri = &self.niri;
        let is_locked_out = niri.is_locked()
            && !(bind.allow_when_locked || allowed_when_locked(&bind.action))
            || niri.screenshot_ui.is_open() && !allowed_during_screenshot(&bind.action)
            || is_inhibiting_shortcuts && bind.allow_inhibiting;
        !is_locked_out
            && niri.asking_password_window().is_none()
            && !niri.exit_confirm_dialog.is_open()
            && !niri.window_mru_ui.is_open()
            && niri.mod_alone.buttons.is_empty()
    }

    /// The mouse, a finger or a pen: Mod is held for them, as when moving a window.
    pub fn watch_pointer<I: InputBackend>(&mut self, event: &InputEvent<I>) {
        match event {
            InputEvent::PointerButton { event } => {
                let button = event.button_code();
                if event.state() == ButtonState::Pressed {
                    self.niri.mod_alone.buttons.insert(button);
                    // A click may move the keyboard somewhere else.
                    self.release_waiting_keys();
                } else {
                    self.niri.mod_alone.buttons.remove(&button);
                }
            }
            InputEvent::PointerAxis { event } if scrolls::<I>(event) => (),
            InputEvent::TouchDown { .. } | InputEvent::TabletToolTip { .. } => {
                self.release_waiting_keys();
            }
            InputEvent::TouchMotion { .. }
            | InputEvent::TouchUp { .. }
            | InputEvent::TabletToolButton { .. }
            | InputEvent::GestureSwipeBegin { .. }
            | InputEvent::GesturePinchBegin { .. } => (),
            _ => return,
        }
        self.niri.mod_alone.ready = None;
    }

    /// A virtual mouse can end with a button down.
    pub fn on_virtual_pointer_ended(&mut self) {
        self.niri.mod_alone.buttons.clear();
    }

    fn let_keys_wait(&mut self) {
        let timer = Timer::from_duration(LONGEST_WAIT);
        let timer = self.niri.event_loop.insert_source(timer, |_, _, state| {
            if let Some(waiting) = state.niri.mod_alone.waiting.take() {
                debug!("nothing took the keyboard after Mod was let go of");
                state.replay(waiting.keys);
            }
            TimeoutAction::Drop
        });
        self.niri.mod_alone.waiting = Some(WaitingKeys {
            keys: Vec::new(),
            focus: self.niri.keyboard_focus.clone(),
            since: Instant::now(),
            timer: timer.unwrap(),
        });
    }

    /// Something else has the keyboard now: the keys were meant for it.
    pub fn release_waiting_keys_if_focus_moved(&mut self) {
        let waiting = self.niri.mod_alone.waiting.as_ref();
        if let Some(waiting) = waiting.filter(|waiting| waiting.focus != self.niri.keyboard_focus) {
            let ms = waiting.since.elapsed().as_millis();
            debug!("the keyboard moved {ms} ms after Mod was let go of");
            self.stop_waiting();
        }
    }

    /// All keys go to what has the keyboard now, even if Mod is among them.
    pub fn release_waiting_keys(&mut self) {
        while self.niri.mod_alone.waiting.is_some() {
            self.stop_waiting();
        }
    }

    fn stop_waiting(&mut self) {
        if let Some(waiting) = self.niri.mod_alone.waiting.take() {
            self.niri.event_loop.remove(waiting.timer);
            self.replay(waiting.keys);
        }
    }

    fn replay(&mut self, keys: Vec<KeyPress>) {
        for key in keys {
            // If Mod is among them, the rest waits again.
            self.on_key(key, &mut false);
        }
    }
}
