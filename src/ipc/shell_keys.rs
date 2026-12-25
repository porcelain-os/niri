//! Porcelain: keys for the shell, such as volume and brightness.
//!
//! The `shell-key` bind action has a name and a command. While a shell listens
//! (`Request::ShellKeys`), it gets the name; it changes the volume itself and shows it. Otherwise
//! niri runs the command, so the keys work without a shell too.

use std::cell::RefCell;
use std::io::{self, Write as _};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::rc::Rc;

use anyhow::Context as _;
use calloop::io::Async;
use futures_util::AsyncReadExt as _;
use niri_ipc::ShellMessage;
use smithay::reexports::rustix::net::sockopt::set_socket_send_buffer_size;

/// The send buffer of a listening shell, in bytes. It holds a few dozen keys: a shell that hangs
/// longer than that doesn't take the keys away.
const SEND_BUFFER_SIZE: usize = 16 * 1024; // not a design value

/// The connections that listen for the shell's keys, the newest last.
#[derive(Debug, Clone, Default)]
pub struct ShellKeys {
    listeners: Rc<RefCell<Vec<Rc<UnixStream>>>>,
}

impl ShellKeys {
    /// Sends a key to the shell that began to listen last. Returns whether one got it.
    ///
    /// It's written right here rather than from the connection's task: if the shell is gone, the
    /// write fails, and the key isn't lost.
    pub fn send(&self, name: &str) -> bool {
        let name = name.to_owned();
        let mut line = serde_json::to_vec(&ShellMessage::ShellKey { name }).unwrap();
        line.push(b'\n');

        let mut listeners = self.listeners.borrow_mut();
        while let Some(socket) = listeners.last() {
            match (&**socket).write(&line) {
                Ok(written) if written == line.len() => return true,
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                    warn!("the shell doesn't read its keys, running the key's command instead");
                    return false;
                }
                // Half a line would garble the next one.
                Ok(_) => {
                    let _ = socket.shutdown(Shutdown::Both);
                }
                Err(err) => debug!("the shell stopped listening for keys: {err:?}"),
            }
            listeners.pop();
        }
        false
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.listeners.borrow().len()
    }

    /// Sends keys to this connection until it closes.
    pub async fn listen(&self, mut stream: Async<'static, UnixStream>) -> anyhow::Result<()> {
        let socket = stream.get_mut().try_clone();
        let socket = Rc::new(socket.context("error cloning the socket")?);
        set_socket_send_buffer_size(&*socket, SEND_BUFFER_SIZE)
            .context("error setting the send buffer size")?;
        self.listeners.borrow_mut().push(socket.clone());

        // Whatever it still sends is ignored, like on the event stream.
        let mut buf = [0; 64]; // not a design value
        while stream.read(&mut buf).await.is_ok_and(|len| len > 0) {}

        let mut listeners = self.listeners.borrow_mut();
        listeners.retain(|listener| !Rc::ptr_eq(listener, &socket));
        Ok(())
    }
}
