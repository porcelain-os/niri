# niri for Porcelain OS

This is the Porcelain OS fork of [niri](https://github.com/niri-wm/niri)
(GPL-3.0-or-later). Our work lives on the `porcelain` branch; `main` mirrors
upstream.

## What we change

- Windows open floating and centered by default (`src/window/mod.rs`,
  `compute_open_floating`). Tile a window with the window rule
  `open-floating false`; `Mod+V` still toggles a window between floating
  and tiling.
- Defaults: no focus ring (the design deck has no window outline) and no
  hotkey overlay at login. A config can still turn either back on.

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
