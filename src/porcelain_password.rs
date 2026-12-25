//! Porcelain: the window that asks for the password.
//!
//! While it's open it is above everything but the lock screen and gets the keyboard, nothing but
//! real keyboards and mice reaches it, no other program gets the keys, it's in no picture of the
//! screen, and most shortcuts rest. See `porcelain/README.md`.
//!
//! niri knows it by its group. The program that waits for questions, [`LISTENER`], is setgid to a
//! group with nobody in it, and the window that it starts inherits that. The kernel notes a
//! client's group when it connects. No other program can have the group, and the kernel keeps
//! others out of a program that has it: no foreign libraries, no access to its memory or its
//! connection. The path of the client's program would prove nothing: a program can connect and
//! turn into ours afterwards, or load itself into ours.

use std::fs;
use std::os::fd::AsRawFd as _;
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::net::UnixStream;
use std::path::Path;

use niri_config::binds::Action;
use smithay::desktop::PopupUngrabStrategy;
use smithay::input::pointer::CursorImageStatus;
use smithay::reexports::wayland_protocols_misc::zwp_virtual_keyboard_v1::server::zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1;
use smithay::reexports::wayland_protocols_misc::zwp_virtual_keyboard_v1::server::zwp_virtual_keyboard_v1::{
    self, ZwpVirtualKeyboardV1,
};
use smithay::reexports::wayland_server::backend::ClientId;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{
    delegate_dispatch, delegate_global_dispatch, Client, DataInit, Dispatch, DisplayHandle,
    Resource as _,
};
use smithay::utils::SERIAL_COUNTER;
use smithay::wayland::seat::WaylandFocus as _;
use smithay::wayland::virtual_keyboard::{
    VirtualKeyboardManagerGlobalData, VirtualKeyboardManagerState, VirtualKeyboardUserData,
};

use crate::layer::MappedLayer;
use crate::niri::{ClientState, Niri, State};
use crate::utils::get_monotonic_time;

/// The program that waits for questions and starts the window.
pub const LISTENER: &str = "/usr/libexec/porcelain-password";

/// Who a client or niri itself is to the kernel.
#[derive(Debug, Clone, PartialEq)]
pub struct Identity {
    pub user: u32,
    /// The groups; a client's is only the one it had in effect when it connected.
    pub groups: Vec<u32>,
}

impl Identity {
    /// niri's own.
    pub fn own() -> Option<Self> {
        // SAFETY: with no room for any, it only counts the groups.
        let count = unsafe { libc::getgroups(0, std::ptr::null_mut()) };
        let mut groups = vec![0; usize::try_from(count).ok()?];
        // SAFETY: the buffer has room for as many groups as we say.
        let count = unsafe { libc::getgroups(count, groups.as_mut_ptr()) };
        groups.truncate(usize::try_from(count).ok()?);
        // SAFETY: these can't fail.
        unsafe {
            groups.extend([libc::getgid(), libc::getegid()]);
            Some(Self {
                user: libc::getuid(),
                groups,
            })
        }
    }

    /// The other end's when it connected, whatever it is by now.
    fn of_peer(socket: &UnixStream) -> Option<Self> {
        let mut peer = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: the kernel writes at most `len` bytes, the size of `peer`.
        let res = unsafe {
            libc::getsockopt(
                socket.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&raw mut peer).cast(),
                &mut len,
            )
        };
        (res == 0 && len as usize == size_of::<libc::ucred>()).then(|| Self {
            user: peer.uid,
            groups: vec![peer.gid],
        })
    }
}

/// Whether the client on this socket is the listener or was started by it. `own` is niri. What
/// can't be found out counts as a no.
pub fn is_from_listener(socket: &UnixStream, listener: &Path, own: Option<&Identity>) -> bool {
    let Some(own) = own else {
        return false;
    };
    let Some(group) = group_of_listener(listener) else {
        return false;
    };
    let Some(peer) = Identity::of_peer(socket) else {
        return false;
    };
    // Last: it's slower, and only the window gets this far.
    peer.user == own.user
        && peer.groups == [group]
        && !own.groups.contains(&group)
        && is_empty_group(group)
}

/// The group that the listener's file gives, if only root can have made it so.
fn group_of_listener(listener: &Path) -> Option<u32> {
    let file = fs::symlink_metadata(listener).ok()?;
    let mode = file.mode();
    // Without the right to run it, the setgid bit means something else.
    let is_setgid = mode & 0o2010 == 0o2010;
    let others_can_write = mode & 0o022 != 0;
    let is_good =
        file.is_file() && file.uid() == 0 && file.gid() != 0 && is_setgid && !others_can_write;
    is_good.then(|| file.gid())
}

/// Whether nobody is a member of the group. One without a name has no members: on an updated
/// computer, the system gives it its name only later. If that can't be found out, it's a no.
fn is_empty_group(group: u32) -> bool {
    let mut buffer = vec![0; 1024];
    loop {
        // SAFETY: all of it is numbers and pointers.
        let mut entry: libc::group = unsafe { std::mem::zeroed() };
        let mut found = std::ptr::null_mut();
        // SAFETY: the buffer is as long as we say, and outlives `entry`, which points into it.
        let res = unsafe {
            libc::getgrgid_r(
                group,
                &mut entry,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut found,
            )
        };
        if res == libc::ERANGE && buffer.len() < 1024 * 1024 {
            buffer.resize(buffer.len() * 2, 0);
            continue;
        }
        if found.is_null() {
            // What it says when there is no such group.
            return matches!(res, 0 | libc::ENOENT | libc::ESRCH);
        }
        // SAFETY: when it's found, the members are a list that ends with a null pointer.
        return unsafe { (*entry.gr_mem).is_null() };
    }
}

/// Whether this surface is of a client that [`is_from_listener`].
pub fn is_password_surface(surface: &WlSurface) -> bool {
    let client = surface.client();
    client.is_some_and(|client| client.get_data::<ClientState>().unwrap().is_password)
}

/// Whether a shortcut works while the password window is open: only what neither opens nor runs
/// anything. The power key is [`Action::Suspend`].
pub fn is_allowed_bind(action: &Action) -> bool {
    matches!(
        action,
        Action::ChangeVt(_)
            | Action::Suspend
            | Action::PowerOffMonitors
            | Action::PowerOnMonitors
            | Action::SwitchLayout(_)
            // Only the message to the shell, see do_action().
            | Action::ShellKey(_, _)
    )
}

/// Whether an action must wait until the password window is closed, whoever asks for it: it would
/// take the keyboard or the mouse, or cover the screen.
pub fn is_in_the_way(action: &Action) -> bool {
    matches!(
        action,
        Action::Quit(false)
            | Action::Screenshot(_, _)
            | Action::ShowHotkeyOverlay
            | Action::DoScreenTransition(_)
            | Action::MruAdvance { .. }
    )
}

impl Niri {
    /// The password window, if it's open and the screen isn't locked. If there are several, the
    /// oldest.
    pub fn password_window(&self) -> Option<&MappedLayer> {
        if self.is_locked() {
            return None;
        }
        self.mapped_layer_surfaces
            .values()
            .filter(|mapped| mapped.password_since().is_some())
            .min_by_key(|mapped| mapped.password_since())
    }

    /// Whether the cursor, and what is being dragged, may cover the password window. Another
    /// program's picture for them can be as big as the screen.
    pub fn is_cursor_above_password_window(&self) -> bool {
        let Some(mapped) = self.password_window() else {
            return true;
        };
        let window = mapped.surface().wl_surface().id();
        let cursor = match self.cursor_manager.cursor_image() {
            CursorImageStatus::Surface(surface) => Some(surface),
            _ => None,
        };
        let dragged = self.dnd_icon.as_ref().map(|icon| &icon.surface);
        let mut pictures = cursor.into_iter().chain(dragged);
        pictures.all(|surface| surface.same_client_as(&window))
    }

    /// Whether a button event of a virtual mouse counts. The password window only takes real
    /// clicks. A button that was down before still comes up; it would be stuck otherwise.
    pub fn takes_virtual_button(&mut self, button: u32, pressed: bool) -> bool {
        let down = &mut self.virtual_buttons_down;
        if !pressed {
            let index = down.iter().position(|other| *other == button);
            return index.map(|index| down.remove(index)).is_some();
        }
        if self.password_window().is_some() {
            return false;
        }
        self.virtual_buttons_down.push(button);
        true
    }
}

impl State {
    /// The password window opened: ends everything that has the keyboard or the mouse.
    pub fn on_password_window_opened(&mut self) {
        // They were typed before it opened.
        self.release_waiting_keys();

        self.niri.exit_confirm_dialog.hide();
        self.niri.hotkey_overlay.hide();
        self.niri.cancel_mru();
        self.do_action(Action::CancelScreenshot, true);

        if let Some(token) = self.niri.bind_repeat_timer.take() {
            self.niri.event_loop.remove(token);
        }

        // Menus, an input method, and drags.
        if let Some(mut grab) = self.niri.popup_grab.take() {
            grab.grab.ungrab(PopupUngrabStrategy::All);
        }
        let pointer = self.niri.seat.get_pointer().unwrap();
        pointer.unset_grab(
            self,
            SERIAL_COUNTER.next_serial(),
            get_monotonic_time().as_millis() as u32,
        );
        if let Some(touch) = self.niri.seat.get_touch() {
            touch.unset_grab(self);
        }
        self.niri.seat.get_keyboard().unwrap().unset_grab(self);

        #[cfg(feature = "dbus")]
        if let Some(monitor) = &self.niri.a11y_keyboard_monitor {
            monitor.forget_held_keys();
        }

        self.niri.queue_redraw_all();
    }
}

// Virtual keyboards send their keys right to the surface that has the keyboard, past niri. So this
// is `delegate_virtual_keyboard_manager!`, but it drops them while the password window is open.
delegate_global_dispatch!(State: [ZwpVirtualKeyboardManagerV1: VirtualKeyboardManagerGlobalData] => VirtualKeyboardManagerState);
delegate_dispatch!(State: [ZwpVirtualKeyboardManagerV1: ()] => VirtualKeyboardManagerState);

impl Dispatch<ZwpVirtualKeyboardV1, VirtualKeyboardUserData<State>> for State {
    fn request(
        state: &mut Self,
        client: &Client,
        keyboard: &ZwpVirtualKeyboardV1,
        request: zwp_virtual_keyboard_v1::Request,
        data: &VirtualKeyboardUserData<State>,
        display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        use zwp_virtual_keyboard_v1::Request;

        if matches!(request, Request::Key { .. } | Request::Modifiers { .. })
            && state.niri.password_window().is_some()
        {
            return;
        }
        <VirtualKeyboardManagerState as Dispatch<_, _, Self>>::request(
            state, client, keyboard, request, data, display, data_init,
        );
    }

    fn destroyed(
        state: &mut Self,
        client: ClientId,
        keyboard: &ZwpVirtualKeyboardV1,
        data: &VirtualKeyboardUserData<State>,
    ) {
        <VirtualKeyboardManagerState as Dispatch<_, _, Self>>::destroyed(
            state, client, keyboard, data,
        );
    }
}
