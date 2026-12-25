//! Porcelain: what the shell gets from niri through IPC: its keys (`Request::ShellKeys`), and
//! whether a window is fullscreen.

use std::fs;
use std::io::{ErrorKind, Read as _, Write as _};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use niri_config::Config;
use niri_ipc::{Event, ShellMessage};

use super::porcelain_input::key_event;
use super::*;
use crate::ipc::server::IpcServer;
use crate::utils::id::IdCounter;

// From linux/input-event-codes.h.
const KEY_VOLUMEUP: u32 = 115;

/// A program that talks to niri through the IPC socket.
struct Program {
    socket: UnixStream,
    received: Vec<u8>,
}

impl Drop for Program {
    /// Closing the socket isn't enough: while another test starts a command, the new process has a
    /// copy of it for a moment, and the connection stays open.
    fn drop(&mut self) {
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}

struct Scene {
    f: Fixture,
    socket_path: PathBuf,
    /// The bind's command writes a line here.
    log: PathBuf,
}

/// niri with an IPC socket, and a bind for the volume key.
fn scene() -> Scene {
    static NEXT: IdCounter = IdCounter::new();
    let name = format!("test-shell-{}-{}", std::process::id(), NEXT.next());
    let log = std::env::temp_dir().join(format!("niri-{name}.log"));
    fs::write(&log, "").unwrap();
    let mut config = Config::parse_mem(&format!(
        r#"
        input {{ keyboard {{ repeat-delay 100; repeat-rate 50; }}; }}
        binds {{
            XF86AudioRaiseVolume allow-when-locked=true {{
                shell-key "volume-up" "sh" "-c" "echo \"$0\" >> {}" "a b"
            }}
        }}
        "#,
        log.display()
    ))
    .unwrap();
    // A floating window stops floating when it's fullscreen; then more than one thing changes.
    config.layout.floating_by_default = false;
    let mut f = Fixture::with_porcelain_config(config);
    f.add_output(1, (1920, 1080));
    let server = IpcServer::start(&f.niri().event_loop, Some(name.as_ref())).unwrap();
    let socket_path = server.socket_path.clone().unwrap();
    f.niri().ipc_server = Some(server);
    f.niri_state().ipc_keyboard_layouts_changed();
    Scene {
        f,
        socket_path,
        log,
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.log);
    }
}

impl Scene {
    fn connect(&self) -> Program {
        let socket = UnixStream::connect(&self.socket_path).unwrap();
        socket.set_nonblocking(true).unwrap();
        Program {
            socket,
            received: Vec::new(),
        }
    }

    /// A shell that listens for its keys.
    fn listen(&mut self) -> Program {
        let mut shell = self.connect();
        shell.socket.write_all(b"\"ShellKeys\"\n").unwrap();
        assert_eq!(self.line(&mut shell), r#"{"Ok":"Handled"}"#);
        // It listens once niri is done with the reply.
        self.f.dispatch();
        shell
    }

    /// The next line that niri sends.
    fn line(&mut self, program: &mut Program) -> String {
        let start = Instant::now();
        loop {
            if let Some(end) = program.received.iter().position(|b| *b == b'\n') {
                let rest = program.received.split_off(end + 1);
                let mut line = std::mem::replace(&mut program.received, rest);
                line.pop();
                return String::from_utf8(line).unwrap();
            }
            assert!(start.elapsed() < Duration::from_secs(10), "nothing came");
            // Not only when something came in: a held key repeats on its own.
            self.f.state.server.dispatch();
            self.f.dispatch();
            let mut buf = [0; 4096];
            match program.socket.read(&mut buf) {
                Ok(0) => panic!("niri closed the connection"),
                Ok(n) => program.received.extend_from_slice(&buf[..n]),
                Err(err) => assert_eq!(err.kind(), ErrorKind::WouldBlock),
            }
        }
    }

    /// What the next event about the window says.
    fn fullscreen_and_maximized(&mut self, program: &mut Program) -> (bool, bool) {
        loop {
            let line = self.line(program);
            let window = match serde_json::from_str(&line) {
                Ok(Event::WindowsChanged { windows }) => windows[0].clone(),
                Ok(Event::WindowOpenedOrChanged { window }) => window,
                _ => continue,
            };
            return (window.is_fullscreen, window.is_maximized);
        }
    }

    fn key(&mut self, pressed: bool) {
        let event = key_event(KEY_VOLUMEUP, pressed);
        self.f.niri_state().process_input_event(event);
    }

    fn press(&mut self) {
        self.key(true);
        self.key(false);
    }

    /// Waits until the bind's command ran this many times in all.
    fn commands_ran(&mut self, times: usize) {
        let start = Instant::now();
        let ran = || fs::read_to_string(&self.log).unwrap();
        while ran().lines().count() < times {
            assert!(start.elapsed() < Duration::from_secs(10), "no command ran");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Without `sh`, so an argument with a space stays one.
        assert_eq!(ran(), "a b\n".repeat(times));
    }

    /// Checks that the shell gets the next key, and that the bind's command doesn't run.
    fn shell_gets_key(&mut self, shell: &mut Program) {
        let ran = fs::read_to_string(&self.log).unwrap();
        self.press();
        assert_eq!(self.line(shell), r#"{"ShellKey":{"name":"volume-up"}}"#);
        // Far longer than a command takes to start.
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(fs::read_to_string(&self.log).unwrap(), ran);
    }
}

#[test]
fn shell_keys_go_to_the_shell_or_run_the_command() {
    let mut s = scene();
    s.press();
    s.commands_ran(1);

    let mut shell = s.listen();
    s.shell_gets_key(&mut shell);

    // The first key after the shell is gone isn't lost, although niri had no time to notice.
    drop(shell);
    s.press();
    s.commands_ran(2);

    // Started again.
    let mut shell = s.listen();
    s.shell_gets_key(&mut shell);
}

#[test]
fn shell_keys_go_to_the_newest_shell() {
    let mut s = scene();
    let mut old = s.listen();
    let mut new = s.listen();
    s.shell_gets_key(&mut new);

    drop(new);
    s.shell_gets_key(&mut old);

    // An old one that leaves changes nothing.
    let mut new = s.listen();
    drop(old);
    s.f.dispatch();
    s.shell_gets_key(&mut new);
}

#[test]
fn shell_keys_forget_a_closed_connection() {
    let mut s = scene();
    let shell = s.listen();
    let keys = s.f.niri().ipc_server.as_ref().unwrap().shell_keys.clone();
    assert_eq!(keys.len(), 1);
    drop(shell);
    for _ in 0..3 {
        s.f.dispatch();
    }
    assert_eq!(keys.len(), 0);
}

#[test]
fn shell_keys_run_the_command_if_the_shell_hangs() {
    let mut s = scene();
    let mut shell = s.listen();
    let keys = s.f.niri().ipc_server.as_ref().unwrap().shell_keys.clone();
    let queued = (0..1000).take_while(|_| keys.send("volume-up")).count();
    assert!((10..100).contains(&queued), "{queued} keys queued");

    s.press();
    s.commands_ran(1);

    // It gets the ones in the queue whole once it goes on, and keys after that.
    for _ in 0..queued {
        assert_eq!(s.line(&mut shell), r#"{"ShellKey":{"name":"volume-up"}}"#);
    }
    s.shell_gets_key(&mut shell);
}

#[test]
fn shell_keys_repeat_while_held() {
    let mut s = scene();
    let mut shell = s.listen();
    s.key(true);
    for _ in 0..4 {
        s.line(&mut shell);
    }
    s.key(false);
}

#[test]
fn shell_keys_are_not_events() {
    let mut s = scene();
    let mut program = s.connect();
    program.socket.write_all(b"\"EventStream\"\n").unwrap();
    assert_eq!(s.line(&mut program), r#"{"Ok":"Handled"}"#);
    let mut shell = s.listen();
    s.shell_gets_key(&mut shell);
    s.f.dispatch();
    let mut rest = String::new();
    let _ = program.socket.read_to_string(&mut rest);
    let all = String::from_utf8(program.received.clone()).unwrap() + &rest;
    assert!(all.contains("WindowsChanged"), "{all}");
    assert!(!all.contains("volume-up"), "{all}");
}

#[test]
fn shell_key_binds() {
    let parse = |bind: &str| Config::parse_mem(&format!("binds {{ {bind}; }}"));
    // The command is optional, the name isn't.
    assert!(parse(r#"XF86AudioMute { shell-key "mute"; }"#).is_ok());
    assert!(parse(r#"XF86AudioMute { shell-key; }"#).is_err());

    let message = ShellMessage::ShellKey {
        name: "mute".to_owned(),
    };
    let json = r#"{"ShellKey":{"name":"mute"}}"#;
    assert_eq!(serde_json::to_string(&message).unwrap(), json);
    assert_eq!(serde_json::from_str::<ShellMessage>(json).unwrap(), message);
}

#[test]
fn windows_say_that_they_are_fullscreen() {
    let mut s = scene();
    let id = s.f.add_client();
    let window = s.f.client(id).create_window();
    let surface = window.surface.clone();
    window.commit();
    s.f.roundtrip(id);
    let window = s.f.client(id).window(&surface);
    window.attach_new_buffer();
    window.set_size(800, 600);
    window.ack_last_and_commit();
    s.f.double_roundtrip(id);

    let mut program = s.connect();
    program.socket.write_all(b"\"EventStream\"\n").unwrap();
    assert_eq!(s.fullscreen_and_maximized(&mut program), (false, false));
    // Each of these events comes although nothing else about the window changed.
    s.f.client(id).window(&surface).set_fullscreen(None);
    s.f.double_roundtrip(id);
    assert_eq!(s.fullscreen_and_maximized(&mut program), (true, false));
    s.f.client(id).window(&surface).unset_fullscreen();
    s.f.double_roundtrip(id);
    assert_eq!(s.fullscreen_and_maximized(&mut program), (false, false));
}

/// While the password window is open, the shell still hears of its keys, but nothing starts.
#[test]
fn no_command_runs_while_the_password_window_is_open() {
    let mut s = scene();
    porcelain_password::open(&mut s.f);
    s.key(true);
    s.key(false);
    // Longer than a command takes, and than a held key needs to repeat.
    std::thread::sleep(Duration::from_millis(300));
    s.f.state.server.dispatch();
    assert_eq!(fs::read_to_string(&s.log).unwrap(), "");

    let mut shell = s.listen();
    s.key(true);
    assert!(s.line(&mut shell).contains("volume-up"));
    s.key(false);
}
