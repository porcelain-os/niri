# Porcelain OS build of niri (porcelain-os/niri, branch "porcelain").
# Built by .github/workflows/porcelain-rpm.yml through porcelain/build-rpm.sh.
# Packaging follows Fedora's niri.spec and upstream's niri.spec.rpkg.

# One package, no debuginfo subpackage. We strip debug info in cargo (below)
# but keep symbols, so panic backtraces still name functions. rpm's own strip
# would remove the symbols too, so it's turned off.
%global debug_package %{nil}
%global __strip /bin/true

%{!?porcelain_release: %global porcelain_release 0.dev}
%{!?commit: %global commit unknown}

Name:           niri
# Epoch 1 so Fedora's niri never replaces ours in a dnf transaction.
Epoch:          1
Version:        26.04
Release:        %{porcelain_release}.porcelain%{?dist}
Summary:        Porcelain OS Wayland compositor, based on niri

License:        GPL-3.0-or-later AND Apache-2.0 AND BSD-2-Clause AND BSD-3-Clause AND ISC AND MIT AND MPL-2.0 AND Unicode-3.0 AND Zlib
URL:            https://github.com/porcelain-os/niri
# git archive of the porcelain branch, and its crates from `cargo vendor`.
Source0:        niri-%{version}.tar.gz
Source1:        niri-%{version}-vendor.tar.xz
Source2:        vendor.toml

ExcludeArch:    %{ix86}

BuildRequires:  cargo >= 1.88
BuildRequires:  rust >= 1.88
BuildRequires:  clang
BuildRequires:  gcc
BuildRequires:  systemd-rpm-macros
# Some tests use a surfaceless EGL renderer.
BuildRequires:  mesa-libEGL
BuildRequires:  pkgconfig(cairo-gobject)
BuildRequires:  pkgconfig(dbus-1)
BuildRequires:  pkgconfig(gbm)
BuildRequires:  pkgconfig(libdisplay-info)
BuildRequires:  pkgconfig(libinput)
BuildRequires:  pkgconfig(libpipewire-0.3)
BuildRequires:  pkgconfig(libseat)
BuildRequires:  pkgconfig(libudev)
BuildRequires:  pkgconfig(pango)
BuildRequires:  pkgconfig(systemd)
BuildRequires:  pkgconfig(wayland-server)
BuildRequires:  pkgconfig(xkbcommon)

# Xwayland support
Requires:       xwayland-satellite >= 0.7
# Loaded through dlopen
Requires:       libwayland-server
Requires:       mesa-dri-drivers
Requires:       mesa-libEGL

Provides:       porcelain-compositor = %{epoch}:%{version}-%{release}

%description
The Porcelain OS compositor: niri with floating windows as the default
layout. Windows open floating and centered unless a window rule says
otherwise.

%prep
%autosetup -n niri-%{version} -a1
mkdir -p .cargo
cat %{SOURCE2} >> .cargo/config.toml

%build
# Fedora's build flags force full debuginfo (a ~500 MB binary) and a single
# codegen unit; use niri's release profile instead (thin LTO).
unset RUSTFLAGS
export CARGO_PROFILE_RELEASE_STRIP=debuginfo
export NIRI_BUILD_VERSION_STRING="%{version}-%{porcelain_release} (Porcelain, %{commit})"
cargo build --release --frozen --offline

# What it is made of asks that its licenses come along.
porcelain/licenses.sh vendor niri > crates-LICENSES.txt

target/release/niri completions bash > niri.bash
target/release/niri completions fish > niri.fish
target/release/niri completions zsh > _niri

%install
install -Dpm0755 target/release/niri -t %{buildroot}%{_bindir}
install -Dpm0755 resources/niri-session -t %{buildroot}%{_bindir}
install -Dpm0644 resources/niri.desktop -t %{buildroot}%{_datadir}/wayland-sessions
install -Dpm0644 resources/niri-portals.conf -t %{buildroot}%{_datadir}/xdg-desktop-portal
install -Dpm0644 resources/niri.service -t %{buildroot}%{_userunitdir}
install -Dpm0644 resources/niri-shutdown.target -t %{buildroot}%{_userunitdir}
install -Dpm0644 niri.bash -t %{buildroot}%{bash_completions_dir}
install -Dpm0644 niri.fish -t %{buildroot}%{fish_completions_dir}
install -Dpm0644 _niri -t %{buildroot}%{zsh_completions_dir}
# Porcelain's niri settings from the design tokens (gaps, blur, animations, corner radii),
# for config.kdl to include.
install -Dpm0644 porcelain/theme/niri/porcelain.kdl -t %{buildroot}%{_datadir}/niri

%post
%systemd_user_post niri.service

%preun
%systemd_user_preun niri.service

%postun
%systemd_user_postun niri.service

%files
%license LICENSE porcelain/feather-LICENSE.txt crates-LICENSES.txt
%doc README.md
%{_bindir}/niri
%{_bindir}/niri-session
%dir %{_datadir}/wayland-sessions/
%{_datadir}/wayland-sessions/niri.desktop
%dir %{_datadir}/xdg-desktop-portal/
%{_datadir}/xdg-desktop-portal/niri-portals.conf
%{_userunitdir}/niri.service
%{_userunitdir}/niri-shutdown.target
%dir %{_datadir}/niri/
%{_datadir}/niri/porcelain.kdl
%{bash_completions_dir}/niri.bash
%{fish_completions_dir}/niri.fish
%{zsh_completions_dir}/_niri

%changelog
* Fri Jan 01 2027 Siimonwith2is <219548625+Siimonwith2is@users.noreply.github.com> - 1:26.04-23.porcelain
- Notifications slide in from the right and fade out
- A screenshot says in plainer words that it is saved and copied

* Wed Dec 30 2026 Siimonwith2is <219548625+Siimonwith2is@users.noreply.github.com> - 1:26.04-22.porcelain
- A maximized window takes the room between the top bar and the dock, which stay in view, with a gap
  of 2 px around it

* Wed Dec 30 2026 Siimonwith2is <219548625+Siimonwith2is@users.noreply.github.com> - 1:26.04-21.porcelain
- A new window opens a title bar further down and to the right if another one is already there

* Tue Dec 29 2026 Siimonwith2is <219548625+Siimonwith2is@users.noreply.github.com> - 1:26.04-20.porcelain
- Glass never shows the shadows of what is behind it
- All windows side by side keep room for the top bar and the dock, and the one under the mouse has a ring
- Alt+Tab is clear glass
- Window rules can keep a window unseen
- Title bars follow the user's accent color

* Mon Dec 28 2026 Siimonwith2is <219548625+Siimonwith2is@users.noreply.github.com> - 1:26.04-19.porcelain
- Three fingers up spread the windows of the desktop out side by side
- Alt+Tab shows small pictures of the windows on a glass panel
- The licenses of the crates that niri is made of come along

* Sat Dec 19 2026 Siimonwith2is <219548625+Siimonwith2is@users.noreply.github.com> - 1:26.04-1.porcelain
- Floating windows by default; focus ring off; no hotkey overlay at login
