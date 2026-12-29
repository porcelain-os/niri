//! Porcelain: pointer handling for compositor-drawn title bars.
//!
//! - Dragging the bar moves the window (the same move niri does for client-side title bars).
//! - Double-clicking it maximizes or restores the window.
//! - The minimize, maximize and close buttons act on release, and only if the pointer is still over
//!   the button it pressed, like on a Mac.
//! - The control under the pointer is highlighted, and looks pressed while held.

use smithay::backend::input::ButtonState;
use smithay::desktop::Window;
use smithay::input::pointer::{
    AxisFrame, ButtonEvent, CursorImageStatus, Focus, GestureHoldBeginEvent, GestureHoldEndEvent,
    GesturePinchBeginEvent, GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
    GestureSwipeEndEvent, GestureSwipeUpdateEvent, GrabStartData as PointerGrabStartData,
    MotionEvent, PointerGrab, PointerInnerHandle, RelativeMotionEvent,
};
use smithay::input::SeatHandler;
use smithay::utils::{Logical, Point, Serial};

use super::move_grab::MoveGrab;
use super::resize_grab::ResizeGrab;
use super::{PointerOrTouchStartData, DOUBLE_CLICK_TIME};
use crate::layout::title_bar::{ControlsState, TitleBarButton, TitleBarHit};
use crate::layout::LayoutElement as _;
use crate::niri::State;
use crate::utils::get_monotonic_time;

impl State {
    /// Handles a left-button press that may be on a compositor-drawn title bar.
    ///
    /// `window` is the window under the pointer. Returns `true` if the press was on its title bar.
    pub(crate) fn on_title_bar_press(
        &mut self,
        window: &Window,
        button_code: u32,
        serial: Serial,
    ) -> bool {
        let pointer = self.niri.seat.get_pointer().unwrap();
        if pointer.is_grabbed() {
            return false;
        }

        let location = pointer.current_location();
        let Some(hit) = self.niri.title_bar_under(location) else {
            return false;
        };

        let start_data = PointerGrabStartData {
            focus: None,
            button: button_code,
            location,
        };

        match hit {
            TitleBarHit::Drag => {
                if self.is_title_bar_double_click(window) && !self.belongs_to_another(window) {
                    self.niri.layout.toggle_maximized(window);
                    // The window was handled; its release is ours too.
                    self.niri.suppressed_buttons.insert(button_code);
                    return true;
                }

                // The same grab as a client-side title bar drag (xdg_toplevel.move).
                let start_data = PointerOrTouchStartData::Pointer(start_data);
                if let Some(grab) = MoveGrab::new(self, start_data, window.clone(), true, None) {
                    pointer.set_grab(self, grab, serial, Focus::Clear);
                }
            }
            TitleBarHit::Button(button) => {
                let hover = self.niri.title_bar_hover.clone();
                self.set_title_bar_controls(hover, Some((window.clone(), button)));

                let grab = TitleBarButtonGrab {
                    start_data,
                    window: window.clone(),
                    button,
                };
                pointer.set_grab(self, grab, serial, Focus::Clear);
            }
        }

        true
    }

    /// Whether `window` only has an x. Then it isn't maximized in another way either.
    fn belongs_to_another(&self, window: &Window) -> bool {
        let mut windows = self.niri.layout.windows();
        windows.any(|(_, mapped)| mapped.window == *window && mapped.has_parent())
    }

    /// Records a click on `window`'s title bar and returns whether it completes a double-click.
    fn is_title_bar_double_click(&self, window: &Window) -> bool {
        let Some((_, mapped)) = self
            .niri
            .layout
            .windows()
            .find(|(_, m)| m.window == *window)
        else {
            return false;
        };

        let time = get_monotonic_time();
        let last = mapped.last_title_bar_click().replace(Some(time));
        if last.is_some_and(|last| time.saturating_sub(last) <= DOUBLE_CLICK_TIME) {
            // A third click starts over rather than toggling again.
            mapped.last_title_bar_click().set(None);
            return true;
        }

        false
    }

    /// Runs a title bar button's action on `window`.
    ///
    /// Runs inside the pointer grab, so it must not lock the pointer: `location` is the pointer's.
    fn on_title_bar_button(
        &mut self,
        window: &Window,
        button: TitleBarButton,
        location: Point<f64, Logical>,
    ) {
        match button {
            TitleBarButton::Minimize => {
                self.niri.layout.minimize_window(window);
            }
            TitleBarButton::Maximize => {
                self.niri.layout.toggle_maximized(window);
            }
            TitleBarButton::Close => {
                if let Some((_, mapped)) = self
                    .niri
                    .layout
                    .windows()
                    .find(|(_, m)| m.window == *window)
                {
                    mapped.toplevel().send_close();
                }
            }
        }

        // FIXME: granular.
        self.niri.queue_redraw_all();

        // The window may have moved, or gone, from under the pointer.
        self.update_title_bar_hover_at(location);
    }

    /// Updates which title bar control is under the pointer.
    ///
    /// Called when the pointer moves or windows move under it. Does nothing (no redraw) unless the
    /// hovered control changes.
    pub fn update_title_bar_hover(&mut self) {
        let pointer = self.niri.seat.get_pointer().unwrap();
        let location = pointer.current_location();
        let grabbed = pointer.is_grabbed();
        self.update_title_bar_hover_at(location);
        self.update_overview_hover(location, grabbed);
        if !grabbed {
            self.update_resize_band_hover(location);
        }
    }

    /// Porcelain: in the overview, the window under the pointer has a ring.
    fn update_overview_hover(&mut self, location: Point<f64, Logical>, grabbed: bool) {
        let shown = self.niri.layout.is_overview_open()
            && !grabbed
            && self.niri.pointer_visibility.is_visible();
        let window = shown.then(|| self.niri.window_under(location)).flatten();
        let window = window.map(|mapped| mapped.window.clone());
        if self.niri.layout.hover_in_overview(window.as_ref()) {
            // FIXME: granular.
            self.niri.queue_redraw_all();
        }
    }

    /// Porcelain: updates the resize band under the pointer, and the cursor with it.
    fn update_resize_band_hover(&mut self, location: Point<f64, Logical>) {
        let hover = if self.niri.pointer_visibility.is_visible() {
            self.niri.resize_band_under(location)
        } else {
            None
        };
        if self.niri.resize_band_hover == hover {
            return;
        }

        // Leaving the band: back to the cursor the surface under the pointer last asked for. The
        // band reaches 2 px inside the window, so the pointer can leave it without entering a new
        // surface, and then nothing would ask for a cursor again.
        let image = match &hover {
            Some((_, edges)) => CursorImageStatus::Named(edges.cursor_icon()),
            None if self.niri.pointer_contents.surface.is_some() => {
                self.niri.surface_cursor_image.clone()
            }
            None => CursorImageStatus::default_named(),
        };
        self.niri.resize_band_hover = hover;
        self.niri.cursor_manager.set_cursor_image(image);
        // FIXME: granular.
        self.niri.queue_redraw_all();
    }

    /// Porcelain: handles a left-button press that may be on a window's resize band.
    ///
    /// Returns `true` if it started resizing the window.
    pub(crate) fn on_resize_band_press(&mut self, button_code: u32, serial: Serial) -> bool {
        let pointer = self.niri.seat.get_pointer().unwrap();
        if pointer.is_grabbed() {
            return false;
        }

        let location = pointer.current_location();
        let Some((window, edges)) = self.niri.resize_band_under(location) else {
            return false;
        };

        self.niri.layout.activate_window(&window);
        if !self
            .niri
            .layout
            .interactive_resize_begin(window.clone(), edges)
        {
            return false;
        }

        let start_data = PointerGrabStartData {
            focus: None,
            button: button_code,
            location,
        };
        let grab = ResizeGrab::new(start_data, window);
        pointer.set_grab(self, grab, serial, Focus::Clear);
        self.niri
            .cursor_manager
            .set_cursor_image(CursorImageStatus::Named(edges.cursor_icon()));
        // FIXME: granular.
        self.niri.queue_redraw_all();
        true
    }

    /// Like [`Self::update_title_bar_hover`], with the pointer at `location`.
    fn update_title_bar_hover_at(&mut self, location: Point<f64, Logical>) {
        let hover = if self.niri.pointer_visibility.is_visible() {
            match self.niri.title_bar_under(location) {
                Some(TitleBarHit::Button(button)) => self
                    .niri
                    .window_under(location)
                    .map(|mapped| (mapped.window.clone(), button)),
                _ => None,
            }
        } else {
            None
        };

        let pressed = self.niri.title_bar_pressed.clone();
        self.set_title_bar_controls(hover, pressed);
    }

    /// Stores the hovered and pressed controls and passes them to their windows.
    fn set_title_bar_controls(
        &mut self,
        hover: Option<(Window, TitleBarButton)>,
        pressed: Option<(Window, TitleBarButton)>,
    ) {
        if self.niri.title_bar_hover == hover && self.niri.title_bar_pressed == pressed {
            return;
        }

        let old_hover = std::mem::replace(&mut self.niri.title_bar_hover, hover.clone());
        let old_pressed = std::mem::replace(&mut self.niri.title_bar_pressed, pressed.clone());

        let changed: Vec<Window> = [old_hover, old_pressed, hover.clone(), pressed.clone()]
            .into_iter()
            .flatten()
            .map(|(window, _)| window)
            .collect();

        let button_on = |state: &Option<(Window, TitleBarButton)>, window: &Window| {
            state
                .as_ref()
                .filter(|(w, _)| w == window)
                .map(|(_, button)| *button)
        };

        for (_, mapped) in self.niri.layout.windows() {
            if changed.contains(&mapped.window) {
                mapped.set_title_bar_controls(ControlsState {
                    hovered: button_on(&hover, &mapped.window),
                    pressed: button_on(&pressed, &mapped.window),
                });
            }
        }

        // FIXME: granular.
        self.niri.queue_redraw_all();
    }
}

/// Holds a pressed title bar button until release.
pub struct TitleBarButtonGrab {
    start_data: PointerGrabStartData<State>,
    window: Window,
    button: TitleBarButton,
}

impl PointerGrab<State> for TitleBarButtonGrab {
    fn motion(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        _focus: Option<(<State as SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        // No window gets pointer events while a button is held.
        handle.motion(data, None, event);
    }

    fn relative_motion(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        _focus: Option<(<State as SeatHandler>::PointerFocus, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, None, event);
    }

    fn button(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &ButtonEvent,
    ) {
        if event.state != ButtonState::Released || event.button != self.start_data.button {
            return;
        }

        // Act only if the pointer is still over the same button of the same window.
        let location = handle.current_location();
        let window = self.window.clone();
        let button = self.button;
        let same_window = data
            .niri
            .window_under(location)
            .is_some_and(|mapped| mapped.window == window);
        let same_button = data.niri.title_bar_under(location) == Some(TitleBarHit::Button(button));

        handle.unset_grab(self, data, event.serial, event.time, true);

        if same_window && same_button {
            data.on_title_bar_button(&window, button, location);
        }
    }

    fn axis(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        details: AxisFrame,
    ) {
        handle.axis(data, details);
    }

    fn frame(&mut self, data: &mut State, handle: &mut PointerInnerHandle<'_, State>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeBeginEvent,
    ) {
        handle.gesture_swipe_begin(data, event);
    }

    fn gesture_swipe_update(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeUpdateEvent,
    ) {
        handle.gesture_swipe_update(data, event);
    }

    fn gesture_swipe_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureSwipeEndEvent,
    ) {
        handle.gesture_swipe_end(data, event);
    }

    fn gesture_pinch_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchBeginEvent,
    ) {
        handle.gesture_pinch_begin(data, event);
    }

    fn gesture_pinch_update(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchUpdateEvent,
    ) {
        handle.gesture_pinch_update(data, event);
    }

    fn gesture_pinch_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GesturePinchEndEvent,
    ) {
        handle.gesture_pinch_end(data, event);
    }

    fn gesture_hold_begin(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureHoldBeginEvent,
    ) {
        handle.gesture_hold_begin(data, event);
    }

    fn gesture_hold_end(
        &mut self,
        data: &mut State,
        handle: &mut PointerInnerHandle<'_, State>,
        event: &GestureHoldEndEvent,
    ) {
        handle.gesture_hold_end(data, event);
    }

    fn start_data(&self) -> &PointerGrabStartData<State> {
        &self.start_data
    }

    fn unset(&mut self, data: &mut State) {
        let hover = data.niri.title_bar_hover.clone();
        data.set_title_bar_controls(hover, None);
    }
}
