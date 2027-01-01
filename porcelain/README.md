# niri for Porcelain OS

This is the Porcelain OS fork of [niri](https://github.com/niri-wm/niri)
(GPL-3.0-or-later). Our work lives on the `porcelain` branch; `main` mirrors
upstream.

## What we change

- Windows open floating and centered, at the size the app picks, by default.
  The new setting `layout { floating-by-default false; }` brings back
  upstream's tiling; the window rule `open-floating false` tiles one app;
  `Mod+V` still toggles a window between floating and tiling. Code:
  `compute_open_floating` in `src/window/mod.rs`, tests in
  `src/tests/porcelain.rs`. Upstream's tests run with tiling (see
  `Fixture::with_config`), so they keep passing unchanged.
- Title bars for apps that use server-side decorations (Qt, Electron,
  Xwayland through xwayland-satellite). Every client sees xdg-decoration, and
  we honor what the app asks for. Apps that draw their own bar (GTK,
  libadwaita) keep it, so a window never shows two. The bar follows the design
  deck: glass (blur plus a thin tint), a centered Red Hat Display title, and
  thin (1px) Feather minus, square and x icons on the right, scaled to look the
  same size (Feather's square is bigger than its x on its own grid) and snapped
  to whole pixels so thin lines stay crisp. The controls sit in a 6px frame:
  24px areas, 6px from the bar's top, bottom and right edge, 4px apart. At rest
  they are quiet (secondary text color); hovering fades in (150ms) a soft
  blurred glow around the icon's strokes, in the accent color (light) or white
  (dark), and darkens the icon. No shapes behind it. A held control's glow
  dims. Maximized windows keep their corners (deck); only fullscreen squares
  them. Dragging by the bar keeps the grab point under the pointer.
  A window that belongs to another one (a dialog, or the window that saves a
  file) only has the x, and a double click on its bar doesn't maximize it:
  its app waits for it, so it must not get lost.
- Windows with this title bar resize from any edge or corner: an invisible
  band reaches 6px outside the edges (2px inside), and the corners take the
  16px radius. Apps that draw their own frame resize themselves. On the band
  the pointer is the resize arrow; off it, the pointer goes back to what the
  app last asked for (a text field keeps its text pointer), even where the
  band lies over the window and the app never sees the pointer leave.
- A floating window's title bar always stays where the mouse can reach it, as
  on macOS: never behind the top bar, never so low it goes behind the dock.
  Let go of a window there and it glides back (the window-movement animation;
  with Reduce motion, at once). Keyboard moves and screen changes keep to the
  same limits; a window taller than the screen hangs from below the top bar.
  Floating positions are fractions of the whole output, not of the working
  area, so windows stay put when the bar or the dock comes or goes. Code:
  `recompute_logical_pos` and `pos_area` in `src/layout/floating.rs`, tests
  in `src/tests/porcelain_reach.rs`.
- Maximize, unmaximize and fullscreen glide in one piece: the window's move
  waits until the app redraws at its new size, then position and size animate
  together, so no edge moves one way and then back. A slow app starts later,
  not in two parts (only one that hangs for a second moves without it).
  Unmaximizing in the middle turns around from where the window is. A
  maximized window takes the working area, so the bar and the dock stay in
  view, less the gap `space.maximized-gap` on every side, in whole pixels of
  the screen (`maximized_area` in `src/layout/scrolling.rs`). When the bar or
  the dock comes or goes, it glides into its new place.
  The part a growing window uncovers is solid from the first frame; only where
  the old and the new picture overlap do they crossfade (`resize.frag`).
  `src/tests/porcelain_jitter.rs` measures every frame; run its ignored test
  with `--nocapture` to print them.
- Dragging an edge moves only that edge. A top edge stops below the top bar.
- Maximized windows are in niri's tiled layout, but stack like any window: a
  focused one is in front of all others except its own dialogs, a window that
  is opened or brought back comes in front of it alone, and it gets the focus
  back when that window closes or is minimized. Several maximized windows lie
  over each other instead of side by side. Code: `update_stacking` in
  `src/layout/workspace.rs` and `stacked_x` in `src/layout/scrolling.rs`,
  tests in `src/tests/porcelain_stacking.rs`.
- Glass doesn't flicker when windows open or close: while a window is drawn
  offscreen for the animation, its blur uses the blurred wallpaper (xray). It keeps the window's top
  corners. Drag moves the window, double-click maximizes, and the buttons act
  on release. Fullscreen hides the bar; maximized windows keep it. Code:
  `src/layout/title_bar.rs` (look and hit areas), `Tile` in
  `src/layout/tile.rs` (sizes) and `src/input/title_bar_grab.rs` (clicks).
- Minimize. A minimized window stays hidden in the floating layout; tiled and
  maximized windows float first. It comes back when activated: Alt+Tab, a dock
  through wlr-foreign-toplevel (which also reports the Minimized state), or the
  app itself. Apps' own minimize buttons work too, because we advertise the
  xdg-shell minimize capability.
- In light mode, windows are clearer glass than the top bar, the dock and menus: a thinner tint, and
  more of what is dark behind them comes through. Text on all of them keeps at least 4.5 to 1
  contrast over anything. Code: `Blur::window` in `niri-config/src/porcelain.rs`; tests:
  `egl_glass_text_is_readable_*` in `src/tests/porcelain_glass.rs`.
- Settings for what the compositor draws itself:
  `porcelain { dark-mode; reduce-transparency; reduce-motion; }`. Light mode
  with glass is the default. Reduce transparency draws the deck's solid color
  with no blur. The IPC request `SetPorcelain` sets them over the config's
  section, through config reloads, until niri exits; Porcelain's settings
  daemon sends it from the user's settings. At startup niri reads them from the
  settings file itself (`src/porcelain.rs`), and the desktop's base color
  follows dark mode, so login never flashes the other mode.
- Mouse, touchpad and keyboard settings: the IPC request `SetInput` lays them
  over the config's `input {}` section, live, through config reloads, until niri
  exits. Each request replaces the one before; what it leaves out has the
  config's value. A bad value is answered with an error and changes nothing.
  Trackpoints and trackballs follow the mouse. A touchpad's `right_click`, for
  pressing it down, is `corner` (bottom right) or `two_fingers`; anything else
  counts as left out. The request `Touchpads` lists the connected touchpads and
  which of the two each can do (neither, if it has buttons of its own). The
  layouts replace the config's
  or the system's (locale1), and the shortcut to switch them any `grp:` option
  there. niri handles Super+Space and Alt+Shift itself, because the keymap
  options for them break other keys (Alt+Shift+Tab, Space with AltGr); Caps
  Lock is a keymap option. Code: `src/porcelain_input.rs`, tests:
  `src/tests/porcelain_input.rs`. Two tests need root and /dev/uinput, because
  they make real devices for libinput:
  `cargo test porcelain_input -- --ignored`.
- Shortcuts with a letter work when no layout has Latin letters (only Greek or
  Russian, for example): the US letter in the same place counts.
- The overview spreads the windows of the desktop out side by side
  (`src/layout/spread.rs`), like Mission Control, instead of making the desktops
  small: each window keeps its shape, none covers another and none grows. The
  wallpaper and the panels stay. Three fingers up open it and down close it,
  following the fingers; sideways goes to the next desktop.
- Alt+Tab shows every window as a small picture on one glass panel in the middle
  (`src/ui/mru/panel.rs`), with its title and its app's tile, which the shell
  draws.
- People see the Super key as "Engine key" (the shortcut overview, also when a
  screen reader reads it). The name is in one place, `SUPER_KEY_NAME` in
  `src/porcelain.rs`. Configs, binds and IPC keep saying `Super`.
- `Mod { ... }` in the binds is Mod pressed and let go of alone; Porcelain's
  opens the search. It acts when the key comes up, not if any other key, a
  mouse button, the wheel, a finger or a pen was used meanwhile, and not while
  the screen is locked, the password window is open or a program has the
  shortcuts for itself (`allow-inhibiting=false` changes the last one). If it
  starts something, keys typed right after it wait until something else has the
  keyboard, half a second at most, so no letter gets lost. At the `debug` log
  level, niri logs how long that took. Code: `src/input/mod_alone.rs`, tests:
  `src/tests/porcelain_mod_alone.rs`.
- Keys for the shell, such as volume and brightness: the bind action
  `shell-key "volume-up" "wpctl" "set-volume" ...` has a name and a command.
  While a shell listens (the IPC request `ShellKeys`, on a connection of its
  own), it gets the name, does what the key is for and shows it. Without one, or
  if it hangs, niri runs the command, like `spawn`. Code:
  `src/ipc/shell_keys.rs`, tests: `src/tests/porcelain_shell_keys.rs`.
- Windows in the IPC also say `is_maximized` and `is_fullscreen`.
- `glass "window"` in a `background-effect` gives a layer surface or a popup
  the glass of windows (`Blur::window`) instead of its usual one; the shell's
  key banners use it. Tests: `src/tests/porcelain_popup_glass.rs`.
- The window that asks for the password is protected while it's open. It's above
  everything but the lock screen, and it has the keyboard. Only real keyboards
  and mice reach it: virtual ones (an on-screen keyboard is one) are ignored,
  and input methods and `org.freedesktop.a11y.KeyboardMonitor` get no keys. It
  isn't in screenshots, recordings or shared screens, whatever the config says.
  Shortcuts rest, except the power key, the consoles, turning the screens on or
  off, the keyboard layout and the shell's keys. A game that holds the mouse has
  to let go of it. Once the window stops asking for the keyboard, it only fades
  out: it stays on top and out of pictures, and the rest is as before. It's the
  same if its program ends.
  niri knows it by its group: `/usr/libexec/porcelain-password`, which starts
  it, must be owned by root, setgid, and of a group with nobody in it. niri
  compares that with the group that the kernel noted when a program connected,
  once per connection. If anything about the file or the group is off, no
  program gets this, and niri logs why when it starts ("the password window
  won't be protected"). Code: `src/porcelain_password.rs`, tests:
  `src/tests/porcelain_password.rs`. Two of them need root:
  `cargo test porcelain_password -- --ignored`.
- Menus and banners (popups of layer surfaces) fade and grow in, and fade out.
  Notifications (`porcelain-notice`) slide in from the right instead of growing.
  At the `debug` log level (the default), niri logs when each one got on the
  screen and how long it stayed: `popup of porcelain-banner on screen ...`.
- Tests for all of the above: `src/tests/porcelain_title_bars.rs`. The test
  client in `src/tests/client.rs` can ask for decorations.
- Defaults: no focus ring (the design deck has no window outline) and no
  hotkey overlay at login. A config can still turn either back on.

- Design values come from Porcelain's design tokens: `porcelain/theme` is
  generated from them and copied in (don't edit it; a test checks it against
  its `MANIFEST`). `src/tests/porcelain_design_values.rs` fails on a color,
  size or timing written into Porcelain's code instead. The RPM installs the
  tokens' niri settings (gaps, glass, window animations, corner radii, the
  shell's layer rules) as `/usr/share/niri/porcelain.kdl`, for a config to
  `include`.

Every change is marked with a `Porcelain:` comment, so upstream merges stay
easy to read. We change defaults before deleting code, and delete code only
where it won't make pulling upstream fixes painful.

## Updating from upstream

Rebase `porcelain` onto the next upstream release tag, run the tests, then
tag a release (below).

## Releases

`.github/workflows/porcelain-rpm.yml` tests every push and builds RPMs for
x86_64 and aarch64 in a Fedora 45 container. Pushing a tag named
`porcelain-<version>-<n>` (for example `porcelain-26.04-1`; `<version>` must
match `porcelain/niri.spec`) publishes a GitHub Release with the RPMs and
`SHA256SUMS`. `porcelain-os/porcelain-os` pins that release in
`build_files/build.sh`.

Build an RPM locally in a Fedora container:

    porcelain/build-rpm.sh

## License

niri and our changes to it are GPL-3.0-or-later ([LICENSE](../LICENSE)). The title bar's
minus, square and x are Feather icons (feathericons.com), © 2013-2023 Cole Bemis, under the MIT
license: see [feather-LICENSE.txt](feather-LICENSE.txt). The package ships that text beside
niri's license.
