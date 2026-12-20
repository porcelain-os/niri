// Generated from tokens.toml by tokens-gen. Don't edit it: change tokens.toml.

pub mod font {
    /// The interface font, from the deck. Every piece of text uses it.
    pub const FAMILY: &str = "Red Hat Display";
    /// Window titles in the title bars.
    pub const WINDOW_TITLE: f64 = 15.0;
    /// Interface text: the clock, menu rows, the dock's search field, app names in search results.
    pub const INTERFACE: f64 = 14.0;
    /// Small text: the battery percentage, menu section labels ("Output"), the dock's name labels,
    /// the kind under the best match ("App").
    pub const SMALL: f64 = 12.0;
    /// Section labels in search results ("APPS"), in small capitals.
    pub const CAPTION: f64 = 11.0;
    /// Extra space between the letters of a caption.
    pub const CAPTION_SPACING: f64 = 0.6;
    /// The best match's name in app search.
    pub const LARGE: f64 = 16.0;
}

/// The deck's Color Palette and Glass Material slides. Each color has a light and a dark value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Main text, and icons on the focused window.
    pub text: crate::Color,
    /// Quieter text; title bar text and window controls on windows that aren't focused, and
    /// window controls at rest.
    pub secondary_text: crate::Color,
    /// The accent: the text caret, highlights.
    pub accent: crate::Color,
    /// The color of the soft glow around a hovered icon. Its strength is icon.glow-strength.
    pub glow: crate::Color,
    /// Glass: the white tint laid over the blurred background.
    pub glass_tint: crate::Color,
    /// Glass with Reduce transparency turned on: a solid color instead of the tint.
    pub solid: crate::Color,
    /// Thin separator lines.
    pub line: crate::Color,
    /// The empty part of a slider, a switch that is off, the password field.
    pub track: crate::Color,
    /// A slider's filled part and knob, a switch's knob.
    pub fill: crate::Color,
    /// An icon drawn on a fill (the speaker on the volume slider).
    pub on_fill: crate::Color,
    /// A switch's knob.
    pub knob: crate::Color,
    /// A switch's knob while the switch is on: dark in dark mode, against the light track.
    pub knob_on: crate::Color,
    /// The volume slider knob's soft shadow.
    pub knob_shadow: crate::Color,
    /// A hairline around the volume slider's knob, so a white knob stays visible on white.
    pub knob_edge: crate::Color,
    /// The top of the desktop's background gradient. The wallpaper covers it.
    pub desktop_top: crate::Color,
    /// The bottom of the desktop's background gradient, and niri's base color behind the wallpaper.
    pub desktop_bottom: crate::Color,
    /// Status colors, the same in both modes.
    pub status_red: crate::Color,
    /// Status colors, the same in both modes.
    pub status_yellow: crate::Color,
    /// Status colors, the same in both modes.
    pub status_green: crate::Color,
}

/// The light mode's colors.
pub const LIGHT: Palette = Palette {
    text: crate::Color::hex(0x223149),
    secondary_text: crate::Color::hex(0x516078),
    accent: crate::Color::hex(0x35577F),
    glow: crate::Color::hex(0x35577F).with_alpha(0.6),
    glass_tint: crate::Color::hex(0xFFFFFF).with_alpha(0.55),
    solid: crate::Color::hex(0xF7F9FC),
    line: crate::Color::hex(0x223149).with_alpha(0.1),
    track: crate::Color::hex(0x223149).with_alpha(0.16),
    fill: crate::Color::hex(0xFFFFFF),
    on_fill: crate::Color::hex(0x516078),
    knob: crate::Color::hex(0xFFFFFF),
    knob_on: crate::Color::hex(0xFFFFFF),
    knob_shadow: crate::Color::hex(0x000000).with_alpha(0.18),
    knob_edge: crate::Color::hex(0x000000).with_alpha(0.08),
    desktop_top: crate::Color::hex(0xFBFCFD),
    desktop_bottom: crate::Color::hex(0xEEF2F8),
    status_red: crate::Color::hex(0xED6666),
    status_yellow: crate::Color::hex(0xEDC266),
    status_green: crate::Color::hex(0x66C78F),
};

/// The dark mode's colors.
pub const DARK: Palette = Palette {
    text: crate::Color::hex(0xFFFFFF),
    secondary_text: crate::Color::hex(0xFFFFFF).with_alpha(0.85),
    accent: crate::Color::hex(0xFFFFFF).with_alpha(0.9),
    glow: crate::Color::hex(0xFFFFFF).with_alpha(0.9),
    glass_tint: crate::Color::hex(0xFFFFFF).with_alpha(0.08),
    solid: crate::Color::hex(0x2E2F34),
    line: crate::Color::hex(0xFFFFFF).with_alpha(0.1),
    track: crate::Color::hex(0xFFFFFF).with_alpha(0.18),
    fill: crate::Color::hex(0xFFFFFF).with_alpha(0.9),
    on_fill: crate::Color::hex(0x2E2F34),
    knob: crate::Color::hex(0xFFFFFF),
    knob_on: crate::Color::hex(0x1C1D22),
    knob_shadow: crate::Color::hex(0x000000).with_alpha(0.18),
    knob_edge: crate::Color::hex(0x000000).with_alpha(0.08),
    desktop_top: crate::Color::hex(0x1C1D22),
    desktop_bottom: crate::Color::hex(0x08080A),
    status_red: crate::Color::hex(0xED6666),
    status_yellow: crate::Color::hex(0xEDC266),
    status_green: crate::Color::hex(0x66C78F),
};

pub(crate) const fn mix_palettes(a: &Palette, b: &Palette, t: f32) -> Palette {
    Palette {
        text: a.text.mix(b.text, t),
        secondary_text: a.secondary_text.mix(b.secondary_text, t),
        accent: a.accent.mix(b.accent, t),
        glow: a.glow.mix(b.glow, t),
        glass_tint: a.glass_tint.mix(b.glass_tint, t),
        solid: a.solid.mix(b.solid, t),
        line: a.line.mix(b.line, t),
        track: a.track.mix(b.track, t),
        fill: a.fill.mix(b.fill, t),
        on_fill: a.on_fill.mix(b.on_fill, t),
        knob: a.knob.mix(b.knob, t),
        knob_on: a.knob_on.mix(b.knob_on, t),
        knob_shadow: a.knob_shadow.mix(b.knob_shadow, t),
        knob_edge: a.knob_edge.mix(b.knob_edge, t),
        desktop_top: a.desktop_top.mix(b.desktop_top, t),
        desktop_bottom: a.desktop_bottom.mix(b.desktop_bottom, t),
        status_red: a.status_red.mix(b.status_red, t),
        status_yellow: a.status_yellow.mix(b.status_yellow, t),
        status_green: a.status_green.mix(b.status_green, t),
    }
}

pub mod glass {
    //! The one material for windows, the top bar, the dock and menus (the deck's Glass Material
    //! slide): the background behind it is blurred, made more colorful, grained, then tinted with
    //! color.glass-tint.

    /// How far the blur spreads: 3 passes at offset 3 is niri's match for the deck's 30px blur.
    pub const BLUR_PASSES: usize = 3;
    /// How far the blur spreads: 3 passes at offset 3 is niri's match for the deck's 30px blur.
    pub const BLUR_OFFSET: usize = 3;
    /// How much more colorful the blurred background gets: 1.8 times.
    pub const SATURATION: f64 = 1.8;
    /// Fine grain over the blur, so the glass doesn't band.
    pub const NOISE: f64 = 0.02;
}

pub mod radius {
    //! Corner radii, from the deck. Maximized windows keep their corners.

    /// Windows, the dock, the widget panel.
    pub const WINDOW: f64 = 16.0;
    /// Menus, popups and widget cards.
    pub const MENU: f64 = 12.0;
    /// Buttons, the search field, the password field.
    pub const BUTTON: f64 = 8.0;
    /// Near-square tiles.
    pub const TILE: f64 = 5.0;
}

pub mod space {
    /// Spacing sits on this grid: gaps and padding are multiples of it.
    pub const GRID: f64 = 6.0;
    /// Space between windows placed side by side.
    pub const WINDOW_GAP: f64 = 16.0;
}

pub mod icon {
    //! Feather icons (feathericons.com), for window controls and every system icon.

    /// Line width: very thin, snapped to whole pixels so it stays crisp. Never bold.
    pub const STROKE: f64 = 1.0;
    /// How far the hover glow spreads around an icon's lines.
    pub const GLOW_RADIUS: f64 = 6.0;
    /// How strong the hover glow is.
    pub const GLOW_STRENGTH: f64 = 0.35;
    /// A pressed control's glow dims to this.
    pub const PRESSED_GLOW: f64 = 0.5;
}

pub mod motion {
    //! The deck's Motion slides. Every animation can be interrupted: reversing halfway never jumps.
    //! niri's own window animations are the motion.window-open to motion.overview-open-close
    //! sections below: each has a time and one of the curves.

    use crate::{Animation, Curve};

    /// "Calm glide": the curve for almost everything. Starts quickly, ends gently, never overshoots.
    pub const GLIDE: Curve = Curve::new(0.22, 1.0, 0.36, 1.0);
    /// A small settle: passes its end by 2% and comes back. For a window opening and a switch's knob.
    pub const SETTLE: Curve = Curve::new(0.3, 1.25, 0.6, 1.0);
    /// Even speed, for Reduce motion's fades.
    pub const LINEAR: Curve = Curve::new(0.0, 0.0, 1.0, 1.0);
    /// The hover glow fades in.
    pub const HOVER_IN_MS: u32 = 150;
    /// The hover glow fades out.
    pub const HOVER_OUT_MS: u32 = 220;
    /// A window's title changes color when it gains or loses focus.
    pub const FOCUS_FADE_MS: u32 = 150;
    /// Switching between light and dark mode crossfades.
    pub const DARK_MODE_FADE_MS: u32 = 250;
    /// Turning Reduce transparency on or off crossfades.
    pub const SOLID_FADE_MS: u32 = 150;
    /// With Reduce motion, slides, scales, settles and stretches become a plain fade this long.
    pub const REDUCED_FADE_MS: u32 = 120;
    /// The top bar and the dock slide away for a maximized window, and back.
    pub const SLIDE_AWAY_MS: u32 = 220;
    /// After the mouse leaves a top bar or dock that slid back, it slides away again after this.
    pub const LEAVE_DELAY_MS: u32 = 500;
    /// A menu or popup opens: it fades in while growing from popup-from-scale.
    pub const POPUP_OPEN_MS: u32 = 140;
    /// A menu or popup opens: it fades in while growing from popup-from-scale.
    pub const POPUP_CLOSE_MS: u32 = 100;
    /// A menu or popup opens: it fades in while growing from popup-from-scale.
    pub const POPUP_FROM_SCALE: f64 = 0.96;
    /// A new window grows from this size while it opens.
    pub const WINDOW_OPEN_FROM_SCALE: f64 = 0.94;
    /// Minimizing shrinks a window to this size while it fades out.
    pub const MINIMIZE_MS: u32 = 260;
    /// Minimizing shrinks a window to this size while it fades out.
    pub const MINIMIZE_TO_SCALE: f64 = 0.2;
    /// A window opens: it settles a little past its size.
    pub const WINDOW_OPEN: Animation = Animation {
        ms: 220,
        curve: SETTLE,
    };
    /// A window closes.
    pub const WINDOW_CLOSE: Animation = Animation {
        ms: 160,
        curve: GLIDE,
    };
    /// Maximize and unmaximize: the frame glides, the contents are not stretched.
    pub const WINDOW_RESIZE: Animation = Animation {
        ms: 240,
        curve: GLIDE,
    };
    /// Windows moving to make room.
    pub const WINDOW_MOVEMENT: Animation = Animation {
        ms: 240,
        curve: GLIDE,
    };
    /// The view scrolling sideways between windows.
    pub const HORIZONTAL_VIEW_MOVEMENT: Animation = Animation {
        ms: 240,
        curve: GLIDE,
    };
    /// Workspaces sit side by side and slide horizontally.
    pub const WORKSPACE_SWITCH: Animation = Animation {
        ms: 300,
        curve: GLIDE,
    };
    /// The Overview zooms out and in.
    pub const OVERVIEW_OPEN_CLOSE: Animation = Animation {
        ms: 280,
        curve: GLIDE,
    };
}

pub mod window {
    //! Every window can be resized by dragging any edge or corner, in an invisible band around it.

    /// How far the band reaches outside the window's edge.
    pub const RESIZE_BAND_OUTSIDE: f64 = 6.0;
    /// How far it reaches inside the edge.
    pub const RESIZE_BAND_INSIDE: f64 = 2.0;
    /// How far a corner's band reaches along each side.
    pub const RESIZE_BAND_CORNER: f64 = 16.0;
    /// How many workspaces there can be.
    pub const MAX_WORKSPACES: usize = 9;
}

pub mod title_bar {
    //! The window title bars, drawn by niri. Title centered, controls (minimize, maximize, close)
    //! on the right. Sizes measured from the deck's Prototype Desktop.

    /// Height of the title bar.
    pub const HEIGHT: f64 = 36.0;
    /// The box each window control's icon is drawn in.
    pub const ICON_BOX: f64 = 28.0;
    /// Each control's Feather shape, scaled so minus, square and x look the same size.
    pub const GLYPH: f64 = 10.0;
    /// Width of each control's clickable area: 24px and the 4px gap to the next.
    pub const BUTTON_WIDTH: f64 = 28.0;
    /// From the rightmost control's clickable area to the window's edge (6px minus half the gap).
    pub const RIGHT_PADDING: f64 = 4.0;
    /// Smallest space between the title and the controls.
    pub const TITLE_GAP: f64 = 12.0;
}

pub mod bar {
    //! The top bar. Sizes measured from the deck's Prototype Desktop, on the 6px grid.

    /// Height of the top bar.
    pub const HEIGHT: f64 = 30.0;
    /// Space between the screen's edges and the outermost items.
    pub const EDGE_PADDING: f64 = 18.0;
    /// Space between the date and the time.
    pub const CLOCK_GAP: f64 = 12.0;
    /// Space between the battery icon and its percentage.
    pub const PERCENT_GAP: f64 = 6.0;
    /// Status icons.
    pub const ICON_SIZE: f64 = 16.0;
    /// Space between status icons.
    pub const ICON_GAP: f64 = 12.0;
}

pub mod workspaces {
    //! The workspace dots on the left of the top bar. Only desktops in use get a dot. They move like
    //! liquid: the active one is a pill, and hovering after the last dot grows a faint pill (a bud)
    //! that makes a new desktop.

    /// The active workspace's pill.
    pub const PILL_WIDTH: f64 = 24.0;
    /// The other workspaces' dots, and the space between them.
    pub const DOT_SIZE: f64 = 8.0;
    /// The other workspaces' dots, and the space between them.
    pub const DOT_GAP: f64 = 6.0;
    /// The other workspaces' dots are the text color at this opacity.
    pub const INACTIVE_DOT: f64 = 0.4;
    /// How far the liquid reaches between dots: they bridge when closer than half of it, so dots at
    /// rest (dot-gap apart) stay apart.
    pub const REACH: f64 = 5.0;
    /// Where the active pill joins a dot, how much more its color counts.
    pub const ACTIVE_WEIGHT: usize = 60;
    /// The new-desktop bud: its width and opacity.
    pub const BUD_WIDTH: f64 = 16.0;
    /// The new-desktop bud: its width and opacity.
    pub const BUD_OPACITY: f64 = 0.28;
    /// Dots glide to new places, and the active pill's front end moves; its back end follows a
    /// moment later.
    pub const MOVE_MS: u32 = 240;
    /// Dots glide to new places, and the active pill's front end moves; its back end follows a
    /// moment later.
    pub const TRAIL_MS: u32 = 320;
    /// Dots glide to new places, and the active pill's front end moves; its back end follows a
    /// moment later.
    pub const TRAIL_DELAY_MS: u32 = 70;
    /// A dot grows in or melts away.
    pub const GROW_MS: u32 = 240;
    /// A dot grows in or melts away.
    pub const MELT_MS: u32 = 220;
    /// The bud grows in and out. It waits for the mouse to rest for bud-intent first, and stays for
    /// bud-grace after the mouse leaves.
    pub const BUD_IN_MS: u32 = 260;
    /// The bud grows in and out. It waits for the mouse to rest for bud-intent first, and stays for
    /// bud-grace after the mouse leaves.
    pub const BUD_OUT_MS: u32 = 220;
    /// The bud grows in and out. It waits for the mouse to rest for bud-intent first, and stays for
    /// bud-grace after the mouse leaves.
    pub const BUD_INTENT_MS: u32 = 120;
    /// The bud grows in and out. It waits for the mouse to rest for bud-intent first, and stays for
    /// bud-grace after the mouse leaves.
    pub const BUD_GRACE_MS: u32 = 300;
}

pub mod menu {
    //! The top bar's menus (network, sound, battery, notifications): glass with radius.menu corners.
    //! Their layout follows the approved mockup, on the 6px grid.

    /// Width of a menu.
    pub const WIDTH: f64 = 288.0;
    /// Space between the top bar and a menu.
    pub const GAP: f64 = 6.0;
    /// Space above the first row and below the last.
    pub const PADDING: f64 = 6.0;
    /// Where row contents start and end, from the menu's sides.
    pub const INSET: f64 = 18.0;
    /// A row.
    pub const ROW_HEIGHT: f64 = 36.0;
    /// A section label row ("Output").
    pub const LABEL_ROW_HEIGHT: f64 = 24.0;
    /// A separator row, and how much less its line is inset than the rows.
    pub const SEPARATOR_HEIGHT: f64 = 13.0;
    /// A separator row, and how much less its line is inset than the rows.
    pub const SEPARATOR_INSET: f64 = 12.0;
    /// An empty menu's message ("No notifications").
    pub const EMPTY_ROW_HEIGHT: f64 = 66.0;
    /// Space between a row's icon and its text.
    pub const ROW_ICON_GAP: f64 = 12.0;
    /// The Wi-Fi switch, and how far in its knob sits.
    pub const SWITCH_WIDTH: f64 = 30.0;
    /// The Wi-Fi switch, and how far in its knob sits.
    pub const SWITCH_HEIGHT: f64 = 18.0;
    /// The Wi-Fi switch, and how far in its knob sits.
    pub const SWITCH_KNOB_INSET: f64 = 2.0;
    /// The switch slides both ways in this time; its knob stretches this much while pressed.
    pub const SWITCH_TIME_MS: u32 = 220;
    /// The switch slides both ways in this time; its knob stretches this much while pressed.
    pub const SWITCH_STRETCH: f64 = 4.0;
    /// The volume slider (Apple-style: a capsule that fills, its knob as tall as the capsule).
    pub const SLIDER_HEIGHT: f64 = 24.0;
    /// The slider knob's shadow: how far it spreads, how far down it sits, and how far past the
    /// knob it can reach.
    pub const KNOB_SHADOW_BLUR: f64 = 2.0;
    /// The slider knob's shadow: how far it spreads, how far down it sits, and how far past the
    /// knob it can reach.
    pub const KNOB_SHADOW_OFFSET: f64 = 1.0;
    /// The slider knob's shadow: how far it spreads, how far down it sits, and how far past the
    /// knob it can reach.
    pub const KNOB_SHADOW_REACH: f64 = 4.0;
    /// The width of the knob's hairline edge.
    pub const KNOB_EDGE_WIDTH: f64 = 0.5;
    /// A click or scroll on the volume eases the slider in this time.
    pub const SLIDER_EASE_MS: u32 = 120;
    /// New rows fade in; the menu's height eases.
    pub const ROW_FADE_MS: u32 = 150;
    /// New rows fade in; the menu's height eases.
    pub const RESIZE_MS: u32 = 200;
    /// The password field and its row.
    pub const FIELD_HEIGHT: f64 = 30.0;
    /// The password field and its row.
    pub const FIELD_ROW_HEIGHT: f64 = 42.0;
    /// At most this many Wi-Fi networks are listed.
    pub const MAX_NETWORKS: usize = 8;
}

pub mod dock {
    //! The compact dock: centered, as wide as what it holds. The logo, the search field, a thin line,
    //! then floating app icons (no boxes) with a running dot.

    /// Height of the dock, and its distance from the screen's bottom edge.
    pub const HEIGHT: f64 = 60.0;
    /// Height of the dock, and its distance from the screen's bottom edge.
    pub const MARGIN: f64 = 12.0;
    /// Left and right of the logo and the last icon.
    pub const PADDING: f64 = 6.0;
    /// Each icon's square (its click area).
    pub const TILE: f64 = 48.0;
    /// Tiles grow in and narrow away as apps open and close.
    pub const TILE_GROW_MS: u32 = 220;
    /// The search field, and its width while you type in it.
    pub const SEARCH_WIDTH: f64 = 216.0;
    /// The search field, and its width while you type in it.
    pub const SEARCH_WIDTH_FOCUSED: f64 = 264.0;
    /// The search field, and its width while you type in it.
    pub const SEARCH_RESIZE_MS: u32 = 200;
    /// The search field, and its width while you type in it.
    pub const SEARCH_HEIGHT: f64 = 36.0;
    /// The magnifier: its distance from the field's left edge, its size, and the gap after it.
    pub const SEARCH_INSET: f64 = 12.0;
    /// The magnifier: its distance from the field's left edge, its size, and the gap after it.
    pub const SEARCH_ICON: f64 = 14.0;
    /// The magnifier: its distance from the field's left edge, its size, and the gap after it.
    pub const SEARCH_ICON_GAP: f64 = 8.0;
    /// The text caret's height (it is 1px wide, in the accent color). It blinks on and off this
    /// long, and stays solid after this many changes without typing.
    pub const CARET_HEIGHT: f64 = 16.0;
    /// The text caret's height (it is 1px wide, in the accent color). It blinks on and off this
    /// long, and stays solid after this many changes without typing.
    pub const CARET_BLINK_MS: u32 = 500;
    /// The text caret's height (it is 1px wide, in the accent color). It blinks on and off this
    /// long, and stays solid after this many changes without typing.
    pub const CARET_BLINKS: usize = 20;
    /// Space on each side of the search field and the separator line.
    pub const GAP: f64 = 6.0;
    /// The thin line between the search field and the apps.
    pub const SEPARATOR_HEIGHT: f64 = 28.0;
    /// Feather icons in the tiles, apps' own colored icons, the logo.
    pub const TILE_ICON: f64 = 24.0;
    /// Feather icons in the tiles, apps' own colored icons, the logo.
    pub const APP_ICON: f64 = 32.0;
    /// Feather icons in the tiles, apps' own colored icons, the logo.
    pub const LOGO: f64 = 28.0;
    /// The running dot under an icon, and its distance from the dock's bottom edge.
    pub const RUNNING_DOT: f64 = 4.0;
    /// The running dot under an icon, and its distance from the dock's bottom edge.
    pub const RUNNING_DOT_BOTTOM: f64 = 3.0;
    /// The name label over a hovered icon: height, side padding, space above the dock, and how long
    /// the mouse rests before it shows.
    pub const LABEL_HEIGHT: f64 = 24.0;
    /// The name label over a hovered icon: height, side padding, space above the dock, and how long
    /// the mouse rests before it shows.
    pub const LABEL_PADDING: f64 = 12.0;
    /// The name label over a hovered icon: height, side padding, space above the dock, and how long
    /// the mouse rests before it shows.
    pub const LABEL_GAP: f64 = 12.0;
    /// The name label over a hovered icon: height, side padding, space above the dock, and how long
    /// the mouse rests before it shows.
    pub const LABEL_DELAY_MS: u32 = 400;
}

pub mod search {
    //! The app search panel above the dock: glass with radius.menu corners. Best match first.

    /// Width of the panel, space above and below the rows, and where row contents start.
    pub const WIDTH: f64 = 380.0;
    /// Width of the panel, space above and below the rows, and where row contents start.
    pub const PADDING: f64 = 6.0;
    /// Width of the panel, space above and below the rows, and where row contents start.
    pub const INSET: f64 = 18.0;
    /// A section label ("APPS"): space above and below it, and its height.
    pub const LABEL_TOP: f64 = 10.0;
    /// A section label ("APPS"): space above and below it, and its height.
    pub const LABEL_BOTTOM: f64 = 6.0;
    /// A section label ("APPS"): space above and below it, and its height.
    pub const LABEL_HEIGHT: f64 = 14.0;
    /// A result row: its height, its icon, and the space between icon and name.
    pub const ROW_HEIGHT: f64 = 36.0;
    /// A result row: its height, its icon, and the space between icon and name.
    pub const ROW_ICON: f64 = 16.0;
    /// A result row: its height, its icon, and the space between icon and name.
    pub const ROW_GAP: f64 = 12.0;
    /// The best match's row and icon.
    pub const BEST_HEIGHT: f64 = 60.0;
    /// The best match's row and icon.
    pub const BEST_ICON: f64 = 24.0;
    /// Space around the "No apps match" message.
    pub const EMPTY_PADDING: f64 = 14.0;
    /// The panel is at most a label and this many rows tall; longer lists scroll.
    pub const MAX_ROWS: usize = 8;
    /// New rows fade in; the panel's height eases.
    pub const ROW_FADE_MS: u32 = 150;
    /// New rows fade in; the panel's height eases.
    pub const RESIZE_MS: u32 = 200;
}

