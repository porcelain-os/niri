//! Porcelain: the mouse, touchpad and keyboard settings set through IPC (`Request::SetInput`).
//!
//! They are laid over the config's `input {}` section. The pointer settings and the key repeat go
//! right into niri's config, so everything that reads it (a mouse plugged in later, for example)
//! gets them. The keyboard layouts can also come from the system (locale1), so they are laid over
//! that only when the keymap is made: see [`Niri::xkb_with_settings`].

use niri_config::binds::{Action, Bind, Key};
use niri_config::input::{ClickMethod, ScrollFactor};
use niri_config::{FloatOrInt, Input, Modifiers, Trigger, Xkb};
use niri_ipc::{
    KeyboardLayout, KeyboardSettings, LayoutSwitchShortcut, LayoutSwitchTarget, RightClick,
    Touchpad,
};
use smithay::input::keyboard::{xkb, Keycode, Keysym, Layout, ModifiersState};

use crate::input::apply_libinput_settings;
use crate::niri::{Niri, State};

/// The wire format of a keymap has room for this many layouts.
const MAX_LAYOUTS: usize = 4;

/// The option of xkeyboard-config that makes Caps Lock switch layouts.
const CAPS_LOCK_SWITCHES: &str = "grp:caps_toggle";

/// The input settings set through IPC.
#[derive(Default)]
pub struct InputSettings {
    settings: niri_ipc::InputSettings,
    /// The config's values, without the settings.
    config: Option<Input>,
    pub alt_shift: AltShift,
    /// A US keymap, once one was needed (see [`Self::latin`]).
    us: Option<xkb::Keymap>,
}

impl InputSettings {
    /// Lays the settings over the input section of a config that was just loaded.
    pub fn lay_over(&mut self, input: &mut Input) {
        self.config = Some(input.clone());
        lay_over(&self.settings, input);
    }

    fn switch_shortcut(&self) -> Option<LayoutSwitchShortcut> {
        self.settings.keyboard.as_ref()?.switch_shortcut
    }

    /// The key for shortcuts: the Latin letter in the same place if no layout has one there, as
    /// with only a Greek or a Russian layout. Without it, no shortcut with a letter would work.
    pub fn latin(&mut self, raw: Option<Keysym>, key_code: Keycode) -> Option<Keysym> {
        let letter = raw.and_then(Keysym::key_char);
        if letter.is_none_or(|c| c.is_ascii()) {
            return raw;
        }
        if self.us.is_none() {
            self.us = compile(&with_layouts(
                Xkb::default(),
                &[KeyboardLayout {
                    layout: String::from("us"),
                    variant: String::new(),
                }],
            ));
        }
        let us = self.us.as_ref()?;
        let latin = us.key_get_syms_by_level(key_code, 0, 0).first().copied();
        latin
            .filter(|sym| sym.key_char().is_some_and(|c| c.is_ascii_alphabetic()))
            .or(raw)
    }
}

/// Notices Alt and Shift pressed and let go with nothing else in between.
///
/// A keymap can switch layouts on Alt+Shift itself, but it does so as soon as both are down, and
/// Shift doesn't count as Shift then: Alt+Shift+Tab would switch layouts and then go to the next
/// window instead of the previous one.
#[derive(Default)]
pub struct AltShift {
    /// Both are down, so letting go of one switches.
    ready: bool,
    /// Something else was pressed since the first key went down.
    interrupted: bool,
}

impl AltShift {
    /// The mouse was used, so the keys are part of something else (Alt+Shift+click).
    pub fn interrupt(&mut self) {
        self.ready = false;
        self.interrupted = true;
    }

    /// Returns whether to switch the layout. `first` is whether no other key is down.
    fn on_key(
        &mut self,
        raw: Option<Keysym>,
        mods: ModifiersState,
        pressed: bool,
        first: bool,
    ) -> bool {
        let is_alt_or_shift = matches!(
            raw,
            Some(Keysym::Alt_L | Keysym::Alt_R | Keysym::Shift_L | Keysym::Shift_R)
        );
        if !pressed {
            let ready = std::mem::take(&mut self.ready);
            return ready && is_alt_or_shift;
        }

        if first {
            self.interrupted = false;
        }
        if !is_alt_or_shift {
            self.interrupt();
        }
        self.ready = !self.interrupted && mods.alt && mods.shift;
        false
    }
}

impl Niri {
    /// What the keymap is made from: the config's `xkb {}` section, or the system's keyboard
    /// (locale1) if that is empty, with the layouts and the shortcut set through IPC.
    pub fn xkb_with_settings(&self, config: &Xkb) -> Xkb {
        self.xkb_with(config, self.input_settings.settings.keyboard.as_ref())
    }

    fn xkb_with(&self, config: &Xkb, settings: Option<&KeyboardSettings>) -> Xkb {
        let mut xkb = config.clone();
        if xkb == Xkb::default() {
            xkb = self.xkb_from_locale1.clone().unwrap_or_default();
        }
        let Some(settings) = settings else {
            return xkb;
        };

        if let Some(layouts) = &settings.layouts {
            xkb = with_layouts(xkb, layouts);
        }
        if let Some(shortcut) = settings.switch_shortcut {
            // The installer may have set up another shortcut.
            let old = xkb.options.as_deref().unwrap_or_default();
            let mut options = old
                .split(',')
                .filter(|option| !option.is_empty() && !option.starts_with("grp:"))
                .collect::<Vec<_>>();
            // With one layout, Caps Lock stays Caps Lock.
            if shortcut == LayoutSwitchShortcut::CapsLock && xkb.layout.contains(',') {
                options.push(CAPS_LOCK_SWITCHES);
            }
            let options = options.join(",");
            if options != old {
                xkb.options = Some(options);
            }
        }
        xkb
    }
}

impl Niri {
    /// The connected touchpads, by name.
    pub fn touchpads(&self) -> Vec<Touchpad> {
        let mut touchpads = self
            .devices
            .iter()
            // As in apply_libinput_settings().
            .filter(|device| device.config_tap_finger_count() > 0)
            .map(|device| {
                let methods = device.config_click_methods();
                let mut right_click = Vec::new();
                if methods.contains(&input::ClickMethod::ButtonAreas) {
                    right_click.push(RightClick::Corner);
                }
                if methods.contains(&input::ClickMethod::Clickfinger) {
                    right_click.push(RightClick::TwoFingers);
                }
                Touchpad {
                    name: device.name().into_owned(),
                    right_click,
                }
            })
            .collect::<Vec<_>>();
        touchpads.sort_by(|a, b| a.name.cmp(&b.name));
        touchpads
    }
}

impl State {
    /// Sets the input settings over the config's. On an error nothing changes.
    pub fn set_input(&mut self, settings: niri_ipc::InputSettings) -> Result<(), String> {
        if self.niri.input_settings.settings == settings {
            return Ok(());
        }
        check(&settings)?;

        let old = self.niri.config.borrow().input.clone();
        // Before the first request, niri's config has nothing laid over it.
        let config = self.niri.input_settings.config.clone();
        let config = config.unwrap_or_else(|| old.clone());

        let old_xkb = self.niri.xkb_with_settings(&config.keyboard.xkb);
        let keyboard = settings.keyboard.as_ref();
        let new_xkb = self.niri.xkb_with(&config.keyboard.xkb, keyboard);
        if new_xkb != old_xkb {
            let layouts = keyboard.and_then(|keyboard| keyboard.layouts.as_deref());
            check_keymap(&new_xkb, layouts.unwrap_or_default())?;
        }

        // Everything is fine: apply it.
        let mut new = config.clone();
        lay_over(&settings, &mut new);
        self.niri.input_settings.settings = settings;
        self.niri.input_settings.config = Some(config);

        if new_xkb != old_xkb {
            self.change_keymap(new_xkb);
        }

        if new.keyboard.repeat_rate != old.keyboard.repeat_rate
            || new.keyboard.repeat_delay != old.keyboard.repeat_delay
        {
            self.niri.seat.get_keyboard().unwrap().change_repeat_info(
                new.keyboard.repeat_rate.into(),
                new.keyboard.repeat_delay.into(),
            );
        }

        if new != old {
            for mut device in self.niri.devices.iter().cloned() {
                apply_libinput_settings(&new, &mut device);
            }
        }

        self.niri.config.borrow_mut().input = new;
        Ok(())
    }

    fn change_keymap(&mut self, mut xkb: Xkb) {
        let active = self.active_layout_name();

        let from_file = xkb.file.take().is_some_and(|file| {
            self.set_xkb_file(file)
                .inspect_err(|err| warn!("error loading xkb_file: {err:?}"))
                .is_ok()
        });
        if !from_file {
            self.set_xkb_config(xkb.to_xkb_config());
        }

        // Adding a layout, or changing their order, doesn't switch to another one.
        let keyboard = self.niri.seat.get_keyboard().unwrap();
        keyboard.with_xkb_state(self, |mut context| {
            let layout = {
                let xkb = context.xkb().lock().unwrap();
                let layout = xkb.layouts().find(|l| xkb.layout_name(*l) == active);
                layout
            };
            if let Some(layout) = layout.filter(|layout| *layout != Layout(0)) {
                context.set_layout(layout);
            }
        });

        self.ipc_keyboard_layouts_changed();
    }

    fn active_layout_name(&mut self) -> String {
        let keyboard = self.niri.seat.get_keyboard().unwrap();
        keyboard.with_xkb_state(self, |context| {
            let xkb = context.xkb().lock().unwrap();
            xkb.layout_name(xkb.active_layout()).to_owned()
        })
    }

    /// Switches the layout if this key event completes Alt+Shift and that is the shortcut.
    pub fn switch_layout_on_alt_shift(
        &mut self,
        raw: Option<Keysym>,
        mods: ModifiersState,
        pressed: bool,
    ) {
        let first = self.niri.seat.get_keyboard().unwrap().pressed_keys().len() == 1;
        let settings = &mut self.niri.input_settings;
        if settings.alt_shift.on_key(raw, mods, pressed, first)
            && settings.switch_shortcut() == Some(LayoutSwitchShortcut::AltShift)
        {
            // Also on the lock screen, where the password may need another layout.
            self.do_action(Action::SwitchLayout(LayoutSwitchTarget::Next), true);
        }
    }

    /// The bind for Super+Space, if this is it, that is the shortcut, and there are layouts to
    /// switch between.
    ///
    /// Not left to the keymap (`grp:win_space_toggle`), which would replace what Space does with
    /// other modifiers in some layouts (a no-break space with AltGr).
    pub fn super_space_bind(&mut self, raw: Option<Keysym>, modifiers: Modifiers) -> Option<Bind> {
        if raw != Some(Keysym::space)
            || modifiers != Modifiers::SUPER
            || self.niri.input_settings.switch_shortcut() != Some(LayoutSwitchShortcut::SuperSpace)
        {
            return None;
        }
        let keyboard = self.niri.seat.get_keyboard().unwrap();
        let layouts = keyboard.with_xkb_state(self, |context| {
            context.xkb().lock().unwrap().layouts().count()
        });
        (layouts > 1).then(|| Bind {
            key: Key {
                trigger: Trigger::Keysym(Keysym::space),
                modifiers,
            },
            action: Action::SwitchLayout(LayoutSwitchTarget::Next),
            repeat: false,
            cooldown: None,
            allow_when_locked: true,
            allow_inhibiting: true,
            hotkey_overlay_title: None,
        })
    }
}

/// Lays everything but the layouts over the config's values.
fn lay_over(settings: &niri_ipc::InputSettings, input: &mut Input) {
    fn set<T: Copy>(value: &mut T, setting: Option<T>) {
        if let Some(setting) = setting {
            *value = setting;
        }
    }
    let scroll_factor = |factor: f64| ScrollFactor {
        base: Some(FloatOrInt(factor)),
        horizontal: None,
        vertical: None,
    };

    if let Some(mouse) = &settings.mouse {
        let speed = mouse.speed.map(FloatOrInt);

        let c = &mut input.mouse;
        set(&mut c.natural_scroll, mouse.natural_scroll);
        set(&mut c.accel_speed, speed);
        set(&mut c.left_handed, mouse.left_handed);
        set(
            &mut c.scroll_factor,
            mouse.scroll_speed.map(|factor| Some(scroll_factor(factor))),
        );

        // To the user these are mice too, and there are no other settings for them.
        let c = &mut input.trackpoint;
        set(&mut c.natural_scroll, mouse.natural_scroll);
        set(&mut c.accel_speed, speed);
        set(&mut c.left_handed, mouse.left_handed);

        let c = &mut input.trackball;
        set(&mut c.natural_scroll, mouse.natural_scroll);
        set(&mut c.accel_speed, speed);
        set(&mut c.left_handed, mouse.left_handed);
    }

    if let Some(touchpad) = &settings.touchpad {
        let c = &mut input.touchpad;
        set(&mut c.natural_scroll, touchpad.natural_scroll);
        set(&mut c.accel_speed, touchpad.speed.map(FloatOrInt));
        set(&mut c.left_handed, touchpad.left_handed);
        match touchpad.right_click {
            Some(RightClick::Corner) => c.click_method = Some(ClickMethod::ButtonAreas),
            Some(RightClick::TwoFingers) => c.click_method = Some(ClickMethod::Clickfinger),
            Some(RightClick::Unknown) | None => (),
        }
        set(&mut c.tap, touchpad.tap_to_click);
        set(&mut c.dwt, touchpad.ignore_while_typing);
        set(
            &mut c.scroll_factor,
            touchpad
                .scroll_speed
                .map(|factor| Some(scroll_factor(factor))),
        );
    }

    if let Some(keyboard) = &settings.keyboard {
        let c = &mut input.keyboard;
        set(&mut c.repeat_delay, keyboard.repeat_delay);
        set(&mut c.repeat_rate, keyboard.repeat_rate);
    }
}

fn with_layouts(mut xkb: Xkb, layouts: &[KeyboardLayout]) -> Xkb {
    let join = |name: fn(&KeyboardLayout) -> &str| {
        let names = layouts.iter().map(name).collect::<Vec<_>>();
        names.join(",")
    };
    xkb.layout = join(|layout| &layout.layout);
    xkb.variant = join(|layout| &layout.variant);
    xkb.file = None;
    xkb
}

/// Checks everything that can be checked without a keymap.
fn check(settings: &niri_ipc::InputSettings) -> Result<(), String> {
    fn within<T: Copy + PartialOrd + std::fmt::Display>(
        name: &str,
        value: Option<T>,
        min: T,
        max: T,
    ) -> Result<(), String> {
        match value {
            Some(value) if !(min..=max).contains(&value) => {
                Err(format!("{name} must be from {min} to {max}, not {value}"))
            }
            _ => Ok(()),
        }
    }

    if let Some(mouse) = &settings.mouse {
        within("mouse speed", mouse.speed, -1., 1.)?;
        within("mouse scroll_speed", mouse.scroll_speed, 0.1, 10.)?;
    }
    if let Some(touchpad) = &settings.touchpad {
        within("touchpad speed", touchpad.speed, -1., 1.)?;
        within("touchpad scroll_speed", touchpad.scroll_speed, 0.1, 10.)?;
    }
    if let Some(keyboard) = &settings.keyboard {
        within("repeat_delay", keyboard.repeat_delay, 100, 5000)?;
        within("repeat_rate", keyboard.repeat_rate, 0, 100)?;

        if let Some(layouts) = &keyboard.layouts {
            within("the number of layouts", Some(layouts.len()), 1, MAX_LAYOUTS)?;
            for KeyboardLayout { layout, variant } in layouts {
                // Other characters have a meaning in xkb: "us,de" is two layouts.
                let is_name = |name: &str| {
                    name.chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                };
                if layout.is_empty() || !is_name(layout) || !is_name(variant) {
                    return Err(format!("bad keyboard layout name: {layout:?} {variant:?}"));
                }
            }
        }
    }
    Ok(())
}

/// Checks that a keymap can be made, with all of these layouts.
fn check_keymap(xkb: &Xkb, layouts: &[KeyboardLayout]) -> Result<(), String> {
    let count = |xkb: &Xkb| compile(xkb).map(|keymap| keymap.num_layouts() as usize);

    if layouts.is_empty() {
        // Only the config's or the system's layouts, which niri has a fallback for.
        return Ok(());
    }
    if count(xkb) == Some(layouts.len()) {
        return Ok(());
    }

    for layout in layouts {
        if count(&with_layouts(xkb.clone(), std::slice::from_ref(layout))).is_none() {
            let KeyboardLayout { layout, variant } = layout;
            return Err(format!("unknown keyboard layout: {layout:?} {variant:?}"));
        }
    }
    Err(String::from("these keyboard layouts don't work together"))
}

fn compile(config: &Xkb) -> Option<xkb::Keymap> {
    xkb::Keymap::new_from_names(
        &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        &config.rules,
        &config.model,
        &config.layout,
        &config.variant,
        config.options.clone(),
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )
}
