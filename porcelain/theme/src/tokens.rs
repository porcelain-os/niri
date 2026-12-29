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
    /// Names, headings and buttons: the font's Medium. (The font's own file wrongly says it is heavier.
    /// Porcelain corrects that when it reads the font.)
    pub const STRONG_WEIGHT: usize = 500;
}

/// The deck's Color Palette and Glass Material slides. Each color has a light and a dark value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Main text, and icons on the focused window.
    pub text: crate::Color,
    /// Quieter text on windows; title bar text and window controls on windows that aren't focused, and
    /// window controls at rest. (The top bar, the dock and their menus: color.bar-secondary-text.)
    pub secondary_text: crate::Color,
    /// Quiet text in a groove or on a chosen row, which are a little darker than the window.
    pub groove_text: crate::Color,
    /// The accent: words you can press, the text caret, highlights. In light mode it is the quiet green-blue that thick
    /// glass has along its edge.
    pub accent: crate::Color,
    /// The color of the soft glow around a hovered icon. Its strength is icon.glow-strength.
    pub glow: crate::Color,
    /// The top bar, the dock, their menus and the control center keep these until they are made of the
    /// kit's parts: quiet text, the accent, the glow and separator lines.
    pub bar_secondary_text: crate::Color,
    /// The top bar, the dock, their menus and the control center keep these until they are made of the
    /// kit's parts: quiet text, the accent, the glow and separator lines.
    pub bar_accent: crate::Color,
    /// The top bar, the dock, their menus and the control center keep these until they are made of the
    /// kit's parts: quiet text, the accent, the glow and separator lines.
    pub bar_glow: crate::Color,
    /// The top bar, the dock, their menus and the control center keep these until they are made of the
    /// kit's parts: quiet text, the accent, the glow and separator lines.
    pub bar_line: crate::Color,
    /// Glass: the white tint laid over the blurred background, for the top bar, the dock and menus.
    /// Windows have their own, color.window-tint.
    pub glass_tint: crate::Color,
    /// Glass with Reduce transparency turned on: a solid color instead of the tint.
    pub solid: crate::Color,
    /// Clear glass, for the control center's floating pieces: a thinner tint, so more of the
    /// background's color comes through.
    pub clear_tint: crate::Color,
    /// The light along the edge of windows and clear glass, as if lit from the top left: bright at the
    /// top left corner, almost gone along the middle, a little brighter again at the bottom right.
    /// Light mode has none: white outlines look odd there, and the shadow is enough.
    pub edge_start: crate::Color,
    /// The light along the edge of windows and clear glass, as if lit from the top left: bright at the
    /// top left corner, almost gone along the middle, a little brighter again at the bottom right.
    /// Light mode has none: white outlines look odd there, and the shadow is enough.
    pub edge_middle: crate::Color,
    /// The light along the edge of windows and clear glass, as if lit from the top left: bright at the
    /// top left corner, almost gone along the middle, a little brighter again at the bottom right.
    /// Light mode has none: white outlines look odd there, and the shadow is enough.
    pub edge_end: crate::Color,
    /// The soft shadow around a window, right at its edge. It fades out over window.shadow-reach.
    pub window_shadow: crate::Color,
    /// Thin separator lines.
    pub line: crate::Color,
    /// A switch that is off, the password field.
    pub track: crate::Color,
    /// A thin slider's line, where it isn't filled.
    pub thin_track: crate::Color,
    /// A thin slider's filled part.
    pub thin_fill: crate::Color,
    /// A thin slider's glass knob.
    pub glass_knob: crate::Color,
    /// The round button behind a control center icon that is off. On, it is the accent.
    pub well: crate::Color,
    /// An icon drawn on the accent (a control center button that is on).
    pub on_accent: crate::Color,
    /// A switch's knob.
    pub knob: crate::Color,
    /// A switch's knob while the switch is on: dark in dark mode, against the light track.
    pub knob_on: crate::Color,
    /// A slider knob's soft shadow.
    pub knob_shadow: crate::Color,
    /// The top of the desktop's background gradient. The wallpaper covers it.
    pub desktop_top: crate::Color,
    /// The bottom of the desktop's background gradient, and niri's base color behind the wallpaper.
    pub desktop_bottom: crate::Color,
    /// The chosen one of a row of choices in Settings (100%, 125%...), on color.track.
    pub segment_on: crate::Color,
    /// The dock in Settings' small pictures of light and dark mode.
    pub preview_dock: crate::Color,
    /// A window's own tint, title bar included: thinner than color.glass-tint in light mode, so that the
    /// slabs lying on it show.
    pub window_tint: crate::Color,
    /// Menus, dialogs and notifications: see-through glass that floats over words. The rest of what
    /// makes it is in menu-glass.
    pub menu_tint: crate::Color,
    /// The line around menus and dialogs, and their soft shadow.
    pub menu_edge: crate::Color,
    /// The line around menus and dialogs, and their soft shadow.
    pub menu_shadow: crate::Color,
    /// Quiet text on a menu or dialog: a little darker in light mode, so it can be read over anything.
    pub menu_secondary_text: crate::Color,
    /// A card: glass on glass, and the line around it.
    pub card_start: crate::Color,
    /// A card: glass on glass, and the line around it.
    pub card_end: crate::Color,
    /// A card: glass on glass, and the line around it.
    pub card_edge: crate::Color,
    /// A slab: anything you press. Its face, the line around it, and its face while it's pressed.
    pub slab_start: crate::Color,
    /// A slab: anything you press. Its face, the line around it, and its face while it's pressed.
    pub slab_end: crate::Color,
    /// A slab: anything you press. Its face, the line around it, and its face while it's pressed.
    pub slab_edge: crate::Color,
    /// A slab: anything you press. Its face, the line around it, and its face while it's pressed.
    pub slab_pressed: crate::Color,
    /// The main thing you press: the same slab, tinted. Its words, too.
    pub main_start: crate::Color,
    /// The main thing you press: the same slab, tinted. Its words, too.
    pub main_end: crate::Color,
    /// The main thing you press: the same slab, tinted. Its words, too.
    pub main_edge: crate::Color,
    /// The main thing you press: the same slab, tinted. Its words, too.
    pub main_pressed: crate::Color,
    /// The main thing you press: the same slab, tinted. Its words, too.
    pub main_text: crate::Color,
    /// The light on a slab's edge: at the top left, near the middle, at the bottom right. Dark mode has
    /// none.
    pub rim_start: crate::Color,
    /// The light on a slab's edge: at the top left, near the middle, at the bottom right. Dark mode has
    /// none.
    pub rim_middle: crate::Color,
    /// The light on a slab's edge: at the top left, near the middle, at the bottom right. Dark mode has
    /// none.
    pub rim_end: crate::Color,
    /// The same on the main button...
    pub main_rim_start: crate::Color,
    /// The same on the main button...
    pub main_rim_middle: crate::Color,
    /// The same on the main button...
    pub main_rim_end: crate::Color,
    /// ...and on menus and dialogs, which have it in dark mode too.
    pub menu_rim_start: crate::Color,
    /// ...and on menus and dialogs, which have it in dark mode too.
    pub menu_rim_middle: crate::Color,
    /// ...and on menus and dialogs, which have it in dark mode too.
    pub menu_rim_end: crate::Color,
    /// An app's tile in the dock and in search: clear glass, lighter than the dock in light mode and darker than
    /// the dock in dark mode. From the top left to the bottom right. With Reduce transparency the same tint lies over
    /// color.solid.
    pub app_tile_start: crate::Color,
    /// An app's tile in the dock and in search: clear glass, lighter than the dock in light mode and darker than
    /// the dock in dark mode. From the top left to the bottom right. With Reduce transparency the same tint lies over
    /// color.solid.
    pub app_tile_end: crate::Color,
    /// The line around it, and the light on its edge: at the top left, near the middle (glass.rim-middle), at the
    /// bottom right.
    pub app_tile_edge: crate::Color,
    /// The line around it, and the light on its edge: at the top left, near the middle (glass.rim-middle), at the
    /// bottom right.
    pub app_tile_rim_start: crate::Color,
    /// The line around it, and the light on its edge: at the top left, near the middle (glass.rim-middle), at the
    /// bottom right.
    pub app_tile_rim_middle: crate::Color,
    /// The line around it, and the light on its edge: at the top left, near the middle (glass.rim-middle), at the
    /// bottom right.
    pub app_tile_rim_end: crate::Color,
    /// The opposite tile, for an icon that can't be seen on the usual one: dark glass under a pale icon in light mode,
    /// pale glass under a black one in dark mode. The light on its edge is the main button's (color.main-rim-*).
    pub app_tile_opposite_start: crate::Color,
    /// The opposite tile, for an icon that can't be seen on the usual one: dark glass under a pale icon in light mode,
    /// pale glass under a black one in dark mode. The light on its edge is the main button's (color.main-rim-*).
    pub app_tile_opposite_end: crate::Color,
    /// The soft glow around a hovered tile.
    pub app_tile_glow: crate::Color,
    /// A filter that is on (a chip), and the round button that opens into more.
    pub chip: crate::Color,
    /// A filter that is on (a chip), and the round button that opens into more.
    pub bud: crate::Color,
    /// The slab behind the chosen one of a few.
    pub segment_start: crate::Color,
    /// The slab behind the chosen one of a few.
    pub segment_end: crate::Color,
    /// What is on or filled: a tick box, a slider's line, a chosen day, a graph. And what sits on it.
    pub ink: crate::Color,
    /// What is on or filled: a tick box, a slider's line, a chosen day, a graph. And what sits on it.
    pub ink_text: crate::Color,
    /// A switch that is on; its knob when it's on and off; the line around the knob.
    pub switch_on: crate::Color,
    /// A switch that is on; its knob when it's on and off; the line around the knob.
    pub switch_knob_on: crate::Color,
    /// A switch that is on; its knob when it's on and off; the line around the knob.
    pub switch_knob_off: crate::Color,
    /// A switch that is on; its knob when it's on and off; the line around the knob.
    pub switch_knob_edge: crate::Color,
    /// The clear piece you hold on a slider, and the line around it.
    pub thumb: crate::Color,
    /// The clear piece you hold on a slider, and the line around it.
    pub thumb_edge: crate::Color,
    /// A groove: it holds something (a switch that is off, a row of choices, an empty line).
    pub groove: crate::Color,
    /// A groove: it holds something (a switch that is off, a row of choices, an empty line).
    pub groove_edge: crate::Color,
    /// A text field.
    pub field: crate::Color,
    /// A text field.
    pub field_edge: crate::Color,
    /// A chosen row in a list.
    pub chosen: crate::Color,
    /// Selected text and files.
    pub selection: crate::Color,
    /// The ring around what holds the keyboard.
    pub ring: crate::Color,
    /// A scroll bar.
    pub scroll_thumb: crate::Color,
    /// Red words, like "Delete forever": easier to read than status-red.
    pub red_words: crate::Color,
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
    secondary_text: crate::Color::hex(0x3D4E5C),
    groove_text: crate::Color::hex(0x354451),
    accent: crate::Color::hex(0x30525F),
    glow: crate::Color::hex(0x38606F),
    bar_secondary_text: crate::Color::hex(0x516078),
    bar_accent: crate::Color::hex(0x35577F),
    bar_glow: crate::Color::hex(0x35577F).with_alpha(0.6),
    bar_line: crate::Color::hex(0x223149).with_alpha(0.1),
    glass_tint: crate::Color::hex(0xFFFFFF).with_alpha(0.55),
    solid: crate::Color::hex(0xF7F9FC),
    clear_tint: crate::Color::hex(0xFFFFFF).with_alpha(0.28),
    edge_start: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    edge_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    edge_end: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    window_shadow: crate::Color::hex(0x000000).with_alpha(0.16),
    line: crate::Color::hex(0x203848).with_alpha(0.11),
    track: crate::Color::hex(0x223149).with_alpha(0.16),
    thin_track: crate::Color::hex(0x223149).with_alpha(0.18),
    thin_fill: crate::Color::hex(0x223149),
    glass_knob: crate::Color::hex(0xFFFFFF).with_alpha(0.75),
    well: crate::Color::hex(0x223149).with_alpha(0.09),
    on_accent: crate::Color::hex(0xFFFFFF),
    knob: crate::Color::hex(0xFFFFFF),
    knob_on: crate::Color::hex(0xFFFFFF),
    knob_shadow: crate::Color::hex(0x000000).with_alpha(0.18),
    desktop_top: crate::Color::hex(0xFBFCFD),
    desktop_bottom: crate::Color::hex(0xEEF2F8),
    segment_on: crate::Color::hex(0xFFFFFF),
    preview_dock: crate::Color::hex(0xFFFFFF).with_alpha(0.7),
    window_tint: crate::Color::hex(0xF7FAFC).with_alpha(0.44),
    menu_tint: crate::Color::hex(0xF5F9FB).with_alpha(0.55),
    menu_edge: crate::Color::hex(0x203848).with_alpha(0.13),
    menu_shadow: crate::Color::hex(0x1E3042).with_alpha(0.17),
    menu_secondary_text: crate::Color::hex(0x3D4E5C),
    card_start: crate::Color::hex(0xFFFFFF).with_alpha(0.28),
    card_end: crate::Color::hex(0xFFFFFF).with_alpha(0.09),
    card_edge: crate::Color::hex(0x203848).with_alpha(0.06),
    slab_start: crate::Color::hex(0xFFFFFF).with_alpha(0.36),
    slab_end: crate::Color::hex(0xD4E1E9).with_alpha(0.18),
    slab_edge: crate::Color::hex(0x203848).with_alpha(0.15),
    slab_pressed: crate::Color::hex(0xFFFFFF).with_alpha(0.12),
    main_start: crate::Color::hex(0x4E8296).with_alpha(0.2),
    main_end: crate::Color::hex(0x4E8296).with_alpha(0.34),
    main_edge: crate::Color::hex(0x1C5266).with_alpha(0.3),
    main_pressed: crate::Color::hex(0x4E8296).with_alpha(0.4),
    main_text: crate::Color::hex(0x173C4A),
    rim_start: crate::Color::hex(0xFFFFFF).with_alpha(0.95),
    rim_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.3),
    rim_end: crate::Color::hex(0xFFFFFF).with_alpha(0.1),
    main_rim_start: crate::Color::hex(0xFFFFFF).with_alpha(0.7),
    main_rim_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.12),
    main_rim_end: crate::Color::hex(0xFFFFFF).with_alpha(0.05),
    menu_rim_start: crate::Color::hex(0xFFFFFF).with_alpha(0.95),
    menu_rim_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.3),
    menu_rim_end: crate::Color::hex(0xFFFFFF).with_alpha(0.1),
    app_tile_start: crate::Color::hex(0xFFFFFF).with_alpha(0.68),
    app_tile_end: crate::Color::hex(0xFFFFFF).with_alpha(0.5),
    app_tile_edge: crate::Color::hex(0x203848).with_alpha(0.15),
    app_tile_rim_start: crate::Color::hex(0xFFFFFF).with_alpha(0.95),
    app_tile_rim_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.3),
    app_tile_rim_end: crate::Color::hex(0xFFFFFF).with_alpha(0.1),
    app_tile_opposite_start: crate::Color::hex(0x366274).with_alpha(0.78),
    app_tile_opposite_end: crate::Color::hex(0x30525F).with_alpha(0.88),
    app_tile_glow: crate::Color::hex(0x38606F).with_alpha(0.42),
    chip: crate::Color::hex(0x4E8296).with_alpha(0.27),
    bud: crate::Color::hex(0x4E8296).with_alpha(0.27),
    segment_start: crate::Color::hex(0xFFFFFF).with_alpha(0.36),
    segment_end: crate::Color::hex(0xD4E1E9).with_alpha(0.18),
    ink: crate::Color::hex(0x366274).with_alpha(0.9),
    ink_text: crate::Color::hex(0xFFFFFF),
    switch_on: crate::Color::hex(0x366274).with_alpha(0.9),
    switch_knob_on: crate::Color::hex(0xFFFFFF).with_alpha(0.92),
    switch_knob_off: crate::Color::hex(0xFFFFFF).with_alpha(0.92),
    switch_knob_edge: crate::Color::hex(0x203848).with_alpha(0.12),
    thumb: crate::Color::hex(0xFFFFFF).with_alpha(0.55),
    thumb_edge: crate::Color::hex(0x203848).with_alpha(0.18),
    groove: crate::Color::hex(0x1E3C4A).with_alpha(0.09),
    groove_edge: crate::Color::hex(0x203848).with_alpha(0.04),
    field: crate::Color::hex(0xFFFFFF).with_alpha(0.42),
    field_edge: crate::Color::hex(0x203848).with_alpha(0.13),
    chosen: crate::Color::hex(0x223A46).with_alpha(0.09),
    selection: crate::Color::hex(0x386E82).with_alpha(0.18),
    ring: crate::Color::hex(0x386E82).with_alpha(0.36),
    scroll_thumb: crate::Color::hex(0x203848).with_alpha(0.26),
    red_words: crate::Color::hex(0x97353E),
    status_red: crate::Color::hex(0xED6666),
    status_yellow: crate::Color::hex(0xEDC266),
    status_green: crate::Color::hex(0x66C78F),
};

/// The dark mode's colors.
pub const DARK: Palette = Palette {
    text: crate::Color::hex(0xFFFFFF),
    secondary_text: crate::Color::hex(0xFFFFFF).with_alpha(0.85),
    groove_text: crate::Color::hex(0xFFFFFF).with_alpha(0.85),
    accent: crate::Color::hex(0xFFFFFF).with_alpha(0.9),
    glow: crate::Color::hex(0xFFFFFF).with_alpha(0.9),
    bar_secondary_text: crate::Color::hex(0xFFFFFF).with_alpha(0.85),
    bar_accent: crate::Color::hex(0xFFFFFF).with_alpha(0.9),
    bar_glow: crate::Color::hex(0xFFFFFF).with_alpha(0.9),
    bar_line: crate::Color::hex(0xFFFFFF).with_alpha(0.1),
    glass_tint: crate::Color::hex(0xFFFFFF).with_alpha(0.08),
    solid: crate::Color::hex(0x2E2F34),
    clear_tint: crate::Color::hex(0xFFFFFF).with_alpha(0.07),
    edge_start: crate::Color::hex(0xFFFFFF).with_alpha(0.42),
    edge_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.04),
    edge_end: crate::Color::hex(0xFFFFFF).with_alpha(0.2),
    window_shadow: crate::Color::hex(0x000000).with_alpha(0.42),
    line: crate::Color::hex(0xFFFFFF).with_alpha(0.1),
    track: crate::Color::hex(0xFFFFFF).with_alpha(0.18),
    thin_track: crate::Color::hex(0xFFFFFF).with_alpha(0.2),
    thin_fill: crate::Color::hex(0xFFFFFF).with_alpha(0.9),
    glass_knob: crate::Color::hex(0xFFFFFF).with_alpha(0.55),
    well: crate::Color::hex(0xFFFFFF).with_alpha(0.1),
    on_accent: crate::Color::hex(0x1C1D22),
    knob: crate::Color::hex(0xFFFFFF),
    knob_on: crate::Color::hex(0x1C1D22),
    knob_shadow: crate::Color::hex(0x000000).with_alpha(0.18),
    desktop_top: crate::Color::hex(0x1C1D22),
    desktop_bottom: crate::Color::hex(0x08080A),
    segment_on: crate::Color::hex(0xFFFFFF).with_alpha(0.18),
    preview_dock: crate::Color::hex(0xFFFFFF).with_alpha(0.15),
    window_tint: crate::Color::hex(0xFFFFFF).with_alpha(0.08),
    menu_tint: crate::Color::hex(0xFFFFFF).with_alpha(0.07),
    menu_edge: crate::Color::hex(0x000000).with_alpha(0.28),
    menu_shadow: crate::Color::hex(0x000000).with_alpha(0.4),
    menu_secondary_text: crate::Color::hex(0xFFFFFF).with_alpha(0.85),
    card_start: crate::Color::hex(0xFFFFFF).with_alpha(0.07),
    card_end: crate::Color::hex(0xFFFFFF).with_alpha(0.07),
    card_edge: crate::Color::hex(0xFFFFFF).with_alpha(0.035),
    slab_start: crate::Color::hex(0xFFFFFF).with_alpha(0.08),
    slab_end: crate::Color::hex(0xFFFFFF).with_alpha(0.08),
    slab_edge: crate::Color::hex(0xFFFFFF).with_alpha(0.07),
    slab_pressed: crate::Color::hex(0xFFFFFF).with_alpha(0.03),
    main_start: crate::Color::hex(0xFFFFFF).with_alpha(0.26),
    main_end: crate::Color::hex(0xFFFFFF).with_alpha(0.26),
    main_edge: crate::Color::hex(0xFFFFFF).with_alpha(0.08),
    main_pressed: crate::Color::hex(0xFFFFFF).with_alpha(0.16),
    main_text: crate::Color::hex(0xFFFFFF),
    rim_start: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    rim_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    rim_end: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    main_rim_start: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    main_rim_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    main_rim_end: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    menu_rim_start: crate::Color::hex(0xFFFFFF).with_alpha(0.3),
    menu_rim_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.07),
    menu_rim_end: crate::Color::hex(0xFFFFFF).with_alpha(0.04),
    app_tile_start: crate::Color::hex(0x000000).with_alpha(0.22),
    app_tile_end: crate::Color::hex(0x000000).with_alpha(0.22),
    app_tile_edge: crate::Color::hex(0xFFFFFF).with_alpha(0.0),
    app_tile_rim_start: crate::Color::hex(0xFFFFFF).with_alpha(0.3),
    app_tile_rim_middle: crate::Color::hex(0xFFFFFF).with_alpha(0.05),
    app_tile_rim_end: crate::Color::hex(0xFFFFFF).with_alpha(0.12),
    app_tile_opposite_start: crate::Color::hex(0xFFFFFF).with_alpha(0.82),
    app_tile_opposite_end: crate::Color::hex(0xE2EAF0).with_alpha(0.74),
    app_tile_glow: crate::Color::hex(0xFFFFFF).with_alpha(0.27),
    chip: crate::Color::hex(0xFFFFFF).with_alpha(0.17),
    bud: crate::Color::hex(0xFFFFFF).with_alpha(0.26),
    segment_start: crate::Color::hex(0xFFFFFF).with_alpha(0.17),
    segment_end: crate::Color::hex(0xFFFFFF).with_alpha(0.17),
    ink: crate::Color::hex(0xFFFFFF).with_alpha(0.62),
    ink_text: crate::Color::hex(0x1C1D22),
    switch_on: crate::Color::hex(0xFFFFFF).with_alpha(0.36),
    switch_knob_on: crate::Color::hex(0xFFFFFF),
    switch_knob_off: crate::Color::hex(0xFFFFFF).with_alpha(0.6),
    switch_knob_edge: crate::Color::hex(0x000000).with_alpha(0.14),
    thumb: crate::Color::hex(0xFFFFFF).with_alpha(0.32),
    thumb_edge: crate::Color::hex(0x000000).with_alpha(0.16),
    groove: crate::Color::hex(0xFFFFFF).with_alpha(0.1),
    groove_edge: crate::Color::hex(0xFFFFFF).with_alpha(0.04),
    field: crate::Color::hex(0x000000).with_alpha(0.14),
    field_edge: crate::Color::hex(0xFFFFFF).with_alpha(0.11),
    chosen: crate::Color::hex(0xFFFFFF).with_alpha(0.13),
    selection: crate::Color::hex(0xFFFFFF).with_alpha(0.2),
    ring: crate::Color::hex(0xFFFFFF).with_alpha(0.3),
    scroll_thumb: crate::Color::hex(0xFFFFFF).with_alpha(0.3),
    red_words: crate::Color::hex(0xFFC4C4),
    status_red: crate::Color::hex(0xED6666),
    status_yellow: crate::Color::hex(0xEDC266),
    status_green: crate::Color::hex(0x66C78F),
};

pub(crate) const fn mix_palettes(a: &Palette, b: &Palette, t: f32) -> Palette {
    Palette {
        text: a.text.mix(b.text, t),
        secondary_text: a.secondary_text.mix(b.secondary_text, t),
        groove_text: a.groove_text.mix(b.groove_text, t),
        accent: a.accent.mix(b.accent, t),
        glow: a.glow.mix(b.glow, t),
        bar_secondary_text: a.bar_secondary_text.mix(b.bar_secondary_text, t),
        bar_accent: a.bar_accent.mix(b.bar_accent, t),
        bar_glow: a.bar_glow.mix(b.bar_glow, t),
        bar_line: a.bar_line.mix(b.bar_line, t),
        glass_tint: a.glass_tint.mix(b.glass_tint, t),
        solid: a.solid.mix(b.solid, t),
        clear_tint: a.clear_tint.mix(b.clear_tint, t),
        edge_start: a.edge_start.mix(b.edge_start, t),
        edge_middle: a.edge_middle.mix(b.edge_middle, t),
        edge_end: a.edge_end.mix(b.edge_end, t),
        window_shadow: a.window_shadow.mix(b.window_shadow, t),
        line: a.line.mix(b.line, t),
        track: a.track.mix(b.track, t),
        thin_track: a.thin_track.mix(b.thin_track, t),
        thin_fill: a.thin_fill.mix(b.thin_fill, t),
        glass_knob: a.glass_knob.mix(b.glass_knob, t),
        well: a.well.mix(b.well, t),
        on_accent: a.on_accent.mix(b.on_accent, t),
        knob: a.knob.mix(b.knob, t),
        knob_on: a.knob_on.mix(b.knob_on, t),
        knob_shadow: a.knob_shadow.mix(b.knob_shadow, t),
        desktop_top: a.desktop_top.mix(b.desktop_top, t),
        desktop_bottom: a.desktop_bottom.mix(b.desktop_bottom, t),
        segment_on: a.segment_on.mix(b.segment_on, t),
        preview_dock: a.preview_dock.mix(b.preview_dock, t),
        window_tint: a.window_tint.mix(b.window_tint, t),
        menu_tint: a.menu_tint.mix(b.menu_tint, t),
        menu_edge: a.menu_edge.mix(b.menu_edge, t),
        menu_shadow: a.menu_shadow.mix(b.menu_shadow, t),
        menu_secondary_text: a.menu_secondary_text.mix(b.menu_secondary_text, t),
        card_start: a.card_start.mix(b.card_start, t),
        card_end: a.card_end.mix(b.card_end, t),
        card_edge: a.card_edge.mix(b.card_edge, t),
        slab_start: a.slab_start.mix(b.slab_start, t),
        slab_end: a.slab_end.mix(b.slab_end, t),
        slab_edge: a.slab_edge.mix(b.slab_edge, t),
        slab_pressed: a.slab_pressed.mix(b.slab_pressed, t),
        main_start: a.main_start.mix(b.main_start, t),
        main_end: a.main_end.mix(b.main_end, t),
        main_edge: a.main_edge.mix(b.main_edge, t),
        main_pressed: a.main_pressed.mix(b.main_pressed, t),
        main_text: a.main_text.mix(b.main_text, t),
        rim_start: a.rim_start.mix(b.rim_start, t),
        rim_middle: a.rim_middle.mix(b.rim_middle, t),
        rim_end: a.rim_end.mix(b.rim_end, t),
        main_rim_start: a.main_rim_start.mix(b.main_rim_start, t),
        main_rim_middle: a.main_rim_middle.mix(b.main_rim_middle, t),
        main_rim_end: a.main_rim_end.mix(b.main_rim_end, t),
        menu_rim_start: a.menu_rim_start.mix(b.menu_rim_start, t),
        menu_rim_middle: a.menu_rim_middle.mix(b.menu_rim_middle, t),
        menu_rim_end: a.menu_rim_end.mix(b.menu_rim_end, t),
        app_tile_start: a.app_tile_start.mix(b.app_tile_start, t),
        app_tile_end: a.app_tile_end.mix(b.app_tile_end, t),
        app_tile_edge: a.app_tile_edge.mix(b.app_tile_edge, t),
        app_tile_rim_start: a.app_tile_rim_start.mix(b.app_tile_rim_start, t),
        app_tile_rim_middle: a.app_tile_rim_middle.mix(b.app_tile_rim_middle, t),
        app_tile_rim_end: a.app_tile_rim_end.mix(b.app_tile_rim_end, t),
        app_tile_opposite_start: a.app_tile_opposite_start.mix(b.app_tile_opposite_start, t),
        app_tile_opposite_end: a.app_tile_opposite_end.mix(b.app_tile_opposite_end, t),
        app_tile_glow: a.app_tile_glow.mix(b.app_tile_glow, t),
        chip: a.chip.mix(b.chip, t),
        bud: a.bud.mix(b.bud, t),
        segment_start: a.segment_start.mix(b.segment_start, t),
        segment_end: a.segment_end.mix(b.segment_end, t),
        ink: a.ink.mix(b.ink, t),
        ink_text: a.ink_text.mix(b.ink_text, t),
        switch_on: a.switch_on.mix(b.switch_on, t),
        switch_knob_on: a.switch_knob_on.mix(b.switch_knob_on, t),
        switch_knob_off: a.switch_knob_off.mix(b.switch_knob_off, t),
        switch_knob_edge: a.switch_knob_edge.mix(b.switch_knob_edge, t),
        thumb: a.thumb.mix(b.thumb, t),
        thumb_edge: a.thumb_edge.mix(b.thumb_edge, t),
        groove: a.groove.mix(b.groove, t),
        groove_edge: a.groove_edge.mix(b.groove_edge, t),
        field: a.field.mix(b.field, t),
        field_edge: a.field_edge.mix(b.field_edge, t),
        chosen: a.chosen.mix(b.chosen, t),
        selection: a.selection.mix(b.selection, t),
        ring: a.ring.mix(b.ring, t),
        scroll_thumb: a.scroll_thumb.mix(b.scroll_thumb, t),
        red_words: a.red_words.mix(b.red_words, t),
        status_red: a.status_red.mix(b.status_red, t),
        status_yellow: a.status_yellow.mix(b.status_yellow, t),
        status_green: a.status_green.mix(b.status_green, t),
    }
}

impl Palette {
    /// The palette with every color changed by `to`.
    pub fn map(self, to: impl Fn(crate::Color) -> crate::Color) -> Self {
        Self {
            text: to(self.text),
            secondary_text: to(self.secondary_text),
            groove_text: to(self.groove_text),
            accent: to(self.accent),
            glow: to(self.glow),
            bar_secondary_text: to(self.bar_secondary_text),
            bar_accent: to(self.bar_accent),
            bar_glow: to(self.bar_glow),
            bar_line: to(self.bar_line),
            glass_tint: to(self.glass_tint),
            solid: to(self.solid),
            clear_tint: to(self.clear_tint),
            edge_start: to(self.edge_start),
            edge_middle: to(self.edge_middle),
            edge_end: to(self.edge_end),
            window_shadow: to(self.window_shadow),
            line: to(self.line),
            track: to(self.track),
            thin_track: to(self.thin_track),
            thin_fill: to(self.thin_fill),
            glass_knob: to(self.glass_knob),
            well: to(self.well),
            on_accent: to(self.on_accent),
            knob: to(self.knob),
            knob_on: to(self.knob_on),
            knob_shadow: to(self.knob_shadow),
            desktop_top: to(self.desktop_top),
            desktop_bottom: to(self.desktop_bottom),
            segment_on: to(self.segment_on),
            preview_dock: to(self.preview_dock),
            window_tint: to(self.window_tint),
            menu_tint: to(self.menu_tint),
            menu_edge: to(self.menu_edge),
            menu_shadow: to(self.menu_shadow),
            menu_secondary_text: to(self.menu_secondary_text),
            card_start: to(self.card_start),
            card_end: to(self.card_end),
            card_edge: to(self.card_edge),
            slab_start: to(self.slab_start),
            slab_end: to(self.slab_end),
            slab_edge: to(self.slab_edge),
            slab_pressed: to(self.slab_pressed),
            main_start: to(self.main_start),
            main_end: to(self.main_end),
            main_edge: to(self.main_edge),
            main_pressed: to(self.main_pressed),
            main_text: to(self.main_text),
            rim_start: to(self.rim_start),
            rim_middle: to(self.rim_middle),
            rim_end: to(self.rim_end),
            main_rim_start: to(self.main_rim_start),
            main_rim_middle: to(self.main_rim_middle),
            main_rim_end: to(self.main_rim_end),
            menu_rim_start: to(self.menu_rim_start),
            menu_rim_middle: to(self.menu_rim_middle),
            menu_rim_end: to(self.menu_rim_end),
            app_tile_start: to(self.app_tile_start),
            app_tile_end: to(self.app_tile_end),
            app_tile_edge: to(self.app_tile_edge),
            app_tile_rim_start: to(self.app_tile_rim_start),
            app_tile_rim_middle: to(self.app_tile_rim_middle),
            app_tile_rim_end: to(self.app_tile_rim_end),
            app_tile_opposite_start: to(self.app_tile_opposite_start),
            app_tile_opposite_end: to(self.app_tile_opposite_end),
            app_tile_glow: to(self.app_tile_glow),
            chip: to(self.chip),
            bud: to(self.bud),
            segment_start: to(self.segment_start),
            segment_end: to(self.segment_end),
            ink: to(self.ink),
            ink_text: to(self.ink_text),
            switch_on: to(self.switch_on),
            switch_knob_on: to(self.switch_knob_on),
            switch_knob_off: to(self.switch_knob_off),
            switch_knob_edge: to(self.switch_knob_edge),
            thumb: to(self.thumb),
            thumb_edge: to(self.thumb_edge),
            groove: to(self.groove),
            groove_edge: to(self.groove_edge),
            field: to(self.field),
            field_edge: to(self.field_edge),
            chosen: to(self.chosen),
            selection: to(self.selection),
            ring: to(self.ring),
            scroll_thumb: to(self.scroll_thumb),
            red_words: to(self.red_words),
            status_red: to(self.status_red),
            status_yellow: to(self.status_yellow),
            status_green: to(self.status_green),
        }
    }

    /// The colors with their names in tokens.css, which start with `--color-` there.
    pub fn named(&self) -> [(&'static str, crate::Color); 89] {
        [
            ("text", self.text),
            ("secondary-text", self.secondary_text),
            ("groove-text", self.groove_text),
            ("accent", self.accent),
            ("glow", self.glow),
            ("bar-secondary-text", self.bar_secondary_text),
            ("bar-accent", self.bar_accent),
            ("bar-glow", self.bar_glow),
            ("bar-line", self.bar_line),
            ("glass-tint", self.glass_tint),
            ("solid", self.solid),
            ("clear-tint", self.clear_tint),
            ("edge-start", self.edge_start),
            ("edge-middle", self.edge_middle),
            ("edge-end", self.edge_end),
            ("window-shadow", self.window_shadow),
            ("line", self.line),
            ("track", self.track),
            ("thin-track", self.thin_track),
            ("thin-fill", self.thin_fill),
            ("glass-knob", self.glass_knob),
            ("well", self.well),
            ("on-accent", self.on_accent),
            ("knob", self.knob),
            ("knob-on", self.knob_on),
            ("knob-shadow", self.knob_shadow),
            ("desktop-top", self.desktop_top),
            ("desktop-bottom", self.desktop_bottom),
            ("segment-on", self.segment_on),
            ("preview-dock", self.preview_dock),
            ("window-tint", self.window_tint),
            ("menu-tint", self.menu_tint),
            ("menu-edge", self.menu_edge),
            ("menu-shadow", self.menu_shadow),
            ("menu-secondary-text", self.menu_secondary_text),
            ("card-start", self.card_start),
            ("card-end", self.card_end),
            ("card-edge", self.card_edge),
            ("slab-start", self.slab_start),
            ("slab-end", self.slab_end),
            ("slab-edge", self.slab_edge),
            ("slab-pressed", self.slab_pressed),
            ("main-start", self.main_start),
            ("main-end", self.main_end),
            ("main-edge", self.main_edge),
            ("main-pressed", self.main_pressed),
            ("main-text", self.main_text),
            ("rim-start", self.rim_start),
            ("rim-middle", self.rim_middle),
            ("rim-end", self.rim_end),
            ("main-rim-start", self.main_rim_start),
            ("main-rim-middle", self.main_rim_middle),
            ("main-rim-end", self.main_rim_end),
            ("menu-rim-start", self.menu_rim_start),
            ("menu-rim-middle", self.menu_rim_middle),
            ("menu-rim-end", self.menu_rim_end),
            ("app-tile-start", self.app_tile_start),
            ("app-tile-end", self.app_tile_end),
            ("app-tile-edge", self.app_tile_edge),
            ("app-tile-rim-start", self.app_tile_rim_start),
            ("app-tile-rim-middle", self.app_tile_rim_middle),
            ("app-tile-rim-end", self.app_tile_rim_end),
            ("app-tile-opposite-start", self.app_tile_opposite_start),
            ("app-tile-opposite-end", self.app_tile_opposite_end),
            ("app-tile-glow", self.app_tile_glow),
            ("chip", self.chip),
            ("bud", self.bud),
            ("segment-start", self.segment_start),
            ("segment-end", self.segment_end),
            ("ink", self.ink),
            ("ink-text", self.ink_text),
            ("switch-on", self.switch_on),
            ("switch-knob-on", self.switch_knob_on),
            ("switch-knob-off", self.switch_knob_off),
            ("switch-knob-edge", self.switch_knob_edge),
            ("thumb", self.thumb),
            ("thumb-edge", self.thumb_edge),
            ("groove", self.groove),
            ("groove-edge", self.groove_edge),
            ("field", self.field),
            ("field-edge", self.field_edge),
            ("chosen", self.chosen),
            ("selection", self.selection),
            ("ring", self.ring),
            ("scroll-thumb", self.scroll_thumb),
            ("red-words", self.red_words),
            ("status-red", self.status_red),
            ("status-yellow", self.status_yellow),
            ("status-green", self.status_green),
        ]
    }
}

/// A palette as `$to`, the struct `Shades` that Slint made of tokens.slint, for `Colors.light`
/// and `Colors.night`. `$color` turns a [`Color`](crate::Color) into Slint's.
#[macro_export]
macro_rules! shades {
    ($to:path, $palette:expr, $color:expr) => {{
        let (palette, color) = ($palette, $color);
        type To = $to;
        To {
            text: color(palette.text),
            secondary_text: color(palette.secondary_text),
            groove_text: color(palette.groove_text),
            accent: color(palette.accent),
            glow: color(palette.glow),
            bar_secondary_text: color(palette.bar_secondary_text),
            bar_accent: color(palette.bar_accent),
            bar_glow: color(palette.bar_glow),
            bar_line: color(palette.bar_line),
            glass_tint: color(palette.glass_tint),
            solid: color(palette.solid),
            clear_tint: color(palette.clear_tint),
            edge_start: color(palette.edge_start),
            edge_middle: color(palette.edge_middle),
            edge_end: color(palette.edge_end),
            window_shadow: color(palette.window_shadow),
            line: color(palette.line),
            track: color(palette.track),
            thin_track: color(palette.thin_track),
            thin_fill: color(palette.thin_fill),
            glass_knob: color(palette.glass_knob),
            well: color(palette.well),
            on_accent: color(palette.on_accent),
            knob: color(palette.knob),
            knob_on: color(palette.knob_on),
            desktop_top: color(palette.desktop_top),
            desktop_bottom: color(palette.desktop_bottom),
            segment_on: color(palette.segment_on),
            preview_dock: color(palette.preview_dock),
            window_tint: color(palette.window_tint),
            menu_tint: color(palette.menu_tint),
            menu_edge: color(palette.menu_edge),
            menu_shadow: color(palette.menu_shadow),
            menu_secondary_text: color(palette.menu_secondary_text),
            card_start: color(palette.card_start),
            card_end: color(palette.card_end),
            card_edge: color(palette.card_edge),
            slab_start: color(palette.slab_start),
            slab_end: color(palette.slab_end),
            slab_edge: color(palette.slab_edge),
            slab_pressed: color(palette.slab_pressed),
            main_start: color(palette.main_start),
            main_end: color(palette.main_end),
            main_edge: color(palette.main_edge),
            main_pressed: color(palette.main_pressed),
            main_text: color(palette.main_text),
            rim_start: color(palette.rim_start),
            rim_middle: color(palette.rim_middle),
            rim_end: color(palette.rim_end),
            main_rim_start: color(palette.main_rim_start),
            main_rim_middle: color(palette.main_rim_middle),
            main_rim_end: color(palette.main_rim_end),
            menu_rim_start: color(palette.menu_rim_start),
            menu_rim_middle: color(palette.menu_rim_middle),
            menu_rim_end: color(palette.menu_rim_end),
            app_tile_start: color(palette.app_tile_start),
            app_tile_end: color(palette.app_tile_end),
            app_tile_edge: color(palette.app_tile_edge),
            app_tile_rim_start: color(palette.app_tile_rim_start),
            app_tile_rim_middle: color(palette.app_tile_rim_middle),
            app_tile_rim_end: color(palette.app_tile_rim_end),
            app_tile_opposite_start: color(palette.app_tile_opposite_start),
            app_tile_opposite_end: color(palette.app_tile_opposite_end),
            app_tile_glow: color(palette.app_tile_glow),
            chip: color(palette.chip),
            bud: color(palette.bud),
            segment_start: color(palette.segment_start),
            segment_end: color(palette.segment_end),
            ink: color(palette.ink),
            ink_text: color(palette.ink_text),
            switch_on: color(palette.switch_on),
            switch_knob_on: color(palette.switch_knob_on),
            switch_knob_off: color(palette.switch_knob_off),
            switch_knob_edge: color(palette.switch_knob_edge),
            thumb: color(palette.thumb),
            thumb_edge: color(palette.thumb_edge),
            groove: color(palette.groove),
            groove_edge: color(palette.groove_edge),
            field: color(palette.field),
            field_edge: color(palette.field_edge),
            chosen: color(palette.chosen),
            selection: color(palette.selection),
            ring: color(palette.ring),
            scroll_thumb: color(palette.scroll_thumb),
            red_words: color(palette.red_words),
        }
    }};
}

pub mod glass {
    //! The one material for windows, the top bar, the dock and menus (the deck's Glass Material
    //! slide): the background behind it is blurred, made more colorful, grained, then tinted with
    //! color.glass-tint, or color.window-tint for windows.

    /// How far the blur spreads: 3 passes at offset 3 is niri's match for the deck's 30px blur.
    pub const BLUR_PASSES: usize = 3;
    /// How far the blur spreads: 3 passes at offset 3 is niri's match for the deck's 30px blur.
    pub const BLUR_OFFSET: usize = 3;
    /// How much more colorful the blurred background gets: 1.8 times. Glass over glass adds no more
    /// color, so stacked windows never turn neon.
    pub const SATURATION: f64 = 1.8;
    /// Text stays readable over anything: in dark mode the blurred background's brightness is held
    /// back from this amount on...
    pub const DARK_HOLD_FROM: f64 = 0.18;
    /// ...and never passes this one, however bright the background is (before the tint).
    pub const DARK_HOLD_MAX: f64 = 0.3;
    /// The same in light mode, for how dark the blurred background may get: the top bar, the dock and
    /// menus.
    pub const LIGHT_HOLD_FROM: f64 = 0.2;
    /// The same in light mode, for how dark the blurred background may get: the top bar, the dock and
    /// menus.
    pub const LIGHT_HOLD_MAX: f64 = 0.3;
    /// Clear glass has less tint, so in light mode it holds back more.
    pub const CLEAR_LIGHT_HOLD_FROM: f64 = 0.12;
    /// Clear glass has less tint, so in light mode it holds back more.
    pub const CLEAR_LIGHT_HOLD_MAX: f64 = 0.18;
    /// Windows hold back less, so that you see more of what is behind them. That is why quiet text on
    /// windows is darker than on the top bar.
    pub const WINDOW_LIGHT_HOLD_FROM: f64 = 0.27;
    /// Windows hold back less, so that you see more of what is behind them. That is why quiet text on
    /// windows is darker than on the top bar.
    pub const WINDOW_LIGHT_HOLD_MAX: f64 = 0.4;
    /// Fine grain over the blur, so the glass doesn't band.
    pub const NOISE: f64 = 0.02;
    /// In light mode, windows, the top bar and the dock are clearer glass: a much smaller blur, less
    /// color and more grain. Menus and the control center keep the blur above, so that words behind
    /// them don't show through.
    pub const LIGHT_BLUR_OFFSET: usize = 1;
    /// In light mode, windows, the top bar and the dock are clearer glass: a much smaller blur, less
    /// color and more grain. Menus and the control center keep the blur above, so that words behind
    /// them don't show through.
    pub const LIGHT_SATURATION: f64 = 1.5;
    /// In light mode, windows, the top bar and the dock are clearer glass: a much smaller blur, less
    /// color and more grain. Menus and the control center keep the blur above, so that words behind
    /// them don't show through.
    pub const LIGHT_NOISE: f64 = 0.08;
    /// The light along the edge of windows and clear glass: how wide it is, the angle it runs at
    /// (150 degrees is from the top left down to the bottom right), and how far in from both ends the
    /// faint middle starts.
    pub const EDGE_WIDTH: f64 = 1.0;
    /// The light along the edge of windows and clear glass: how wide it is, the angle it runs at
    /// (150 degrees is from the top left down to the bottom right), and how far in from both ends the
    /// faint middle starts.
    pub const EDGE_ANGLE: usize = 150;
    /// The light along the edge of windows and clear glass: how wide it is, the angle it runs at
    /// (150 degrees is from the top left down to the bottom right), and how far in from both ends the
    /// faint middle starts.
    pub const EDGE_MIDDLE: f64 = 0.38;
    /// The light on a slab's edge (color.rim-*): how far in its middle color sits.
    pub const RIM_MIDDLE: f64 = 0.45;
    /// The faint line around a slab lies just outside it in light mode, and just inside it in dark mode.
    pub const LIGHT_EDGE_OUTSIDE: f64 = 1.0;
    /// The faint line around a slab lies just outside it in light mode, and just inside it in dark mode.
    pub const DARK_EDGE_OUTSIDE: f64 = 0.0;
}

pub mod window_glass {
    /// The glass of a window as the design kit's pictures draw it, chosen by eye there. On the desktop
    /// niri draws the real one, with the values in glass.
    pub const LIGHT_BLUR: f64 = 5.0;
    /// The glass of a window as the design kit's pictures draw it, chosen by eye there. On the desktop
    /// niri draws the real one, with the values in glass.
    pub const LIGHT_SATURATION: f64 = 1.5;
    /// The glass of a window as the design kit's pictures draw it, chosen by eye there. On the desktop
    /// niri draws the real one, with the values in glass.
    pub const LIGHT_NOISE: f64 = 0.08;
    /// The glass of a window as the design kit's pictures draw it, chosen by eye there. On the desktop
    /// niri draws the real one, with the values in glass.
    pub const DARK_BLUR: f64 = 30.0;
    /// The glass of a window as the design kit's pictures draw it, chosen by eye there. On the desktop
    /// niri draws the real one, with the values in glass.
    pub const DARK_SATURATION: f64 = 1.8;
    /// The glass of a window as the design kit's pictures draw it, chosen by eye there. On the desktop
    /// niri draws the real one, with the values in glass.
    pub const DARK_NOISE: f64 = 0.02;
}

pub mod menu_glass {
    /// The glass of menus, dialogs and notifications. It is as clear as a window, but it evens out the
    /// brightness behind it, so its words can be read over pure black, pure white and strong colors.
    /// In this order: blur, color, contrast, brightness, then color.menu-tint.
    pub const BLUR: f64 = 22.0;
    /// The glass of menus, dialogs and notifications. It is as clear as a window, but it evens out the
    /// brightness behind it, so its words can be read over pure black, pure white and strong colors.
    /// In this order: blur, color, contrast, brightness, then color.menu-tint.
    pub const LIGHT_SATURATION: f64 = 2.6;
    /// The glass of menus, dialogs and notifications. It is as clear as a window, but it evens out the
    /// brightness behind it, so its words can be read over pure black, pure white and strong colors.
    /// In this order: blur, color, contrast, brightness, then color.menu-tint.
    pub const LIGHT_CONTRAST: f64 = 0.35;
    /// The glass of menus, dialogs and notifications. It is as clear as a window, but it evens out the
    /// brightness behind it, so its words can be read over pure black, pure white and strong colors.
    /// In this order: blur, color, contrast, brightness, then color.menu-tint.
    pub const LIGHT_BRIGHTNESS: f64 = 1.45;
    /// The glass of menus, dialogs and notifications. It is as clear as a window, but it evens out the
    /// brightness behind it, so its words can be read over pure black, pure white and strong colors.
    /// In this order: blur, color, contrast, brightness, then color.menu-tint.
    pub const DARK_SATURATION: f64 = 1.9;
    /// The glass of menus, dialogs and notifications. It is as clear as a window, but it evens out the
    /// brightness behind it, so its words can be read over pure black, pure white and strong colors.
    /// In this order: blur, color, contrast, brightness, then color.menu-tint.
    pub const DARK_CONTRAST: f64 = 0.55;
    /// The glass of menus, dialogs and notifications. It is as clear as a window, but it evens out the
    /// brightness behind it, so its words can be read over pure black, pure white and strong colors.
    /// In this order: blur, color, contrast, brightness, then color.menu-tint.
    pub const DARK_BRIGHTNESS: f64 = 0.46;
    /// The soft shadow under it: how far it spreads, and how far down it sits.
    pub const SHADOW_BLUR: f64 = 36.0;
    /// The soft shadow under it: how far it spreads, and how far down it sits.
    pub const SHADOW_DROP: f64 = 12.0;
}

pub mod radius {
    //! Corner radii, from the deck. Maximized windows keep their corners.

    /// Windows, the dock, the widget panel, the control center's pieces.
    pub const WINDOW: f64 = 16.0;
    /// Menus, popups and widget cards.
    pub const MENU: f64 = 12.0;
    /// Buttons, the search field, the password field.
    pub const BUTTON: f64 = 8.0;
    /// The elements of the design kit: buttons, fields, choices and tabs are fully round at the ends;
    /// rows and files; cards, menus and notifications; dialogs.
    pub const CONTROL: f64 = 99.0;
    /// The elements of the design kit: buttons, fields, choices and tabs are fully round at the ends;
    /// rows and files; cards, menus and notifications; dialogs.
    pub const ROW: f64 = 11.0;
    /// The elements of the design kit: buttons, fields, choices and tabs are fully round at the ends;
    /// rows and files; cards, menus and notifications; dialogs.
    pub const CARD: f64 = 16.0;
    /// The elements of the design kit: buttons, fields, choices and tabs are fully round at the ends;
    /// rows and files; cards, menus and notifications; dialogs.
    pub const DIALOG: f64 = 22.0;
    /// A key on the keyboard ("Ctrl").
    pub const KEY: f64 = 8.0;
    /// Near-square tiles and tick boxes.
    pub const TILE: f64 = 6.0;
}

pub mod space {
    /// Spacing sits on this grid: gaps and padding are multiples of it.
    pub const GRID: f64 = 6.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const HAIR: f64 = 2.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const TIGHT: f64 = 3.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const NEAR: f64 = 5.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const SMALL: f64 = 6.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const SNUG: f64 = 9.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const MEDIUM: f64 = 12.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const ROOMY: f64 = 15.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const LARGE: f64 = 18.0;
    /// The steps the design kit uses inside and between its elements: whole and half steps of the grid,
    /// and two smaller ones for things that belong together.
    pub const HUGE: f64 = 24.0;
    /// Space between windows placed side by side.
    pub const WINDOW_GAP: f64 = 16.0;
}

pub mod icon {
    //! Feather icons (feathericons.com), for window controls and every system icon.

    /// Line width: very thin, snapped to whole pixels so it stays crisp. Never bold.
    pub const STROKE: f64 = 1.0;
    /// How far the hover glow spreads around an icon's lines.
    pub const GLOW_RADIUS: f64 = 6.0;
    /// In the design kit's own drawing of it: how much wider than the lines it starts, and how far out
    /// it can still be seen.
    pub const GLOW_SPREAD: f64 = 1.0;
    /// In the design kit's own drawing of it: how much wider than the lines it starts, and how far out
    /// it can still be seen.
    pub const GLOW_REACH: f64 = 12.0;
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
    /// The soft shadow around windows (color.window-shadow): how far it reaches, and how far down it
    /// sits.
    pub const SHADOW_REACH: f64 = 34.0;
    /// The soft shadow around windows (color.window-shadow): how far it reaches, and how far down it
    /// sits.
    pub const SHADOW_DROP: f64 = 8.0;
    /// Shadows of windows stacked right on top of each other don't add up to a black rim: a window's
    /// shadow fades out as a window above comes to cover it, over this distance.
    pub const SHADOW_MERGE: f64 = 24.0;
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
    /// The Feather icon sizes that give that shape, for windows that draw their own controls.
    pub const MINUS_SIZE: f64 = 15.0;
    /// The Feather icon sizes that give that shape, for windows that draw their own controls.
    pub const SQUARE_SIZE: f64 = 13.0;
    /// The Feather icon sizes that give that shape, for windows that draw their own controls.
    pub const X_SIZE: f64 = 17.0;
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

pub mod slider {
    //! The thin slider, for the volume and the screen's brightness: a thin line that fills up to a
    //! small glass knob.

    /// The line. Its ends are round.
    pub const TRACK_HEIGHT: f64 = 4.0;
    /// How tall the area is that can be clicked and dragged.
    pub const HIT_HEIGHT: f64 = 24.0;
    /// The glass knob: a small pill with clear glass's edge light.
    pub const KNOB_WIDTH: f64 = 24.0;
    /// The glass knob: a small pill with clear glass's edge light.
    pub const KNOB_HEIGHT: f64 = 18.0;
    /// The knob's soft shadow: how far it spreads, how far down it sits, and how far past the knob it
    /// can reach.
    pub const KNOB_SHADOW_BLUR: f64 = 2.0;
    /// The knob's soft shadow: how far it spreads, how far down it sits, and how far past the knob it
    /// can reach.
    pub const KNOB_SHADOW_OFFSET: f64 = 1.0;
    /// The knob's soft shadow: how far it spreads, how far down it sits, and how far past the knob it
    /// can reach.
    pub const KNOB_SHADOW_REACH: f64 = 4.0;
    /// A click or scroll eases the slider in this time; dragging follows the mouse exactly.
    pub const EASE_MS: u32 = 120;
}

pub mod control_center {
    //! The control center: separate pieces of clear glass floating under the top bar, with nothing
    //! behind or around them. It opens from its own icon, left of the bell, with motion.popup-open.

    /// Width of the whole control center; the two tiles share it.
    pub const WIDTH: f64 = 288.0;
    /// Space between the pieces.
    pub const GAP: f64 = 12.0;
    /// The Wi-Fi and Dark mode tiles.
    pub const TILE_HEIGHT: f64 = 60.0;
    /// The Wi-Fi and Dark mode tiles.
    pub const TILE_PADDING: f64 = 12.0;
    /// The round button in a tile, and the space between it and the text.
    pub const BUTTON_SIZE: f64 = 36.0;
    /// The round button in a tile, and the space between it and the text.
    pub const BUTTON_GAP: f64 = 8.0;
    /// How far apart a tile's name and its status are, from the middle of one to the other.
    pub const LINE_SPACING: f64 = 17.0;
    /// A button changes color when it's turned on or off.
    pub const BUTTON_FADE_MS: u32 = 220;
    /// The brightness and sound pieces.
    pub const SLIDER_HEIGHT: f64 = 48.0;
    /// The battery and Settings piece.
    pub const FOOTER_HEIGHT: f64 = 36.0;
    /// Space at the left and right end of the slider and footer pieces, and between what's in them.
    pub const INSET: f64 = 18.0;
    /// Space at the left and right end of the slider and footer pieces, and between what's in them.
    pub const ITEM_GAP: f64 = 12.0;
    /// Room for a slider's percentage, right-aligned.
    pub const PERCENT_WIDTH: f64 = 28.0;
}

pub mod dock {
    //! The compact dock: centered, as wide as what it holds. The logo, the search field, a thin line,
    //! then the apps on small tiles of glass (`app-tile`) with a running dot.

    /// Height of the dock, and its distance from the screen's bottom edge.
    pub const HEIGHT: f64 = 60.0;
    /// Height of the dock, and its distance from the screen's bottom edge.
    pub const MARGIN: f64 = 12.0;
    /// Left and right of the logo and the last icon.
    pub const PADDING: f64 = 6.0;
    /// The room each app takes (its click area). The glass tile in it is smaller: `app-tile.size`.
    pub const TILE: f64 = 52.0;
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
    pub const RUNNING_DOT: f64 = 3.0;
    /// The running dot under an icon, and its distance from the dock's bottom edge.
    pub const RUNNING_DOT_BOTTOM: f64 = 2.0;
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
    /// The menus of the logo and of an app (a click on the logo, a right click on an app): as in [menu], but this wide.
    pub const MENU_WIDTH: f64 = 204.0;
}

pub mod app_tile {
    //! An app's icon: a small tile of clear glass with a symbol on it. The same for every app, in the dock and in search.

    /// In the dock, and for the best match in search: the tile, its corners, the symbol of our own apps (Feather's or
    /// Lucide's original), and another app's own icon.
    pub const SIZE: f64 = 44.0;
    /// In the dock, and for the best match in search: the tile, its corners, the symbol of our own apps (Feather's or
    /// Lucide's original), and another app's own icon.
    pub const RADIUS: f64 = 12.0;
    /// In the dock, and for the best match in search: the tile, its corners, the symbol of our own apps (Feather's or
    /// Lucide's original), and another app's own icon.
    pub const SYMBOL: f64 = 22.0;
    /// In the dock, and for the best match in search: the tile, its corners, the symbol of our own apps (Feather's or
    /// Lucide's original), and another app's own icon.
    pub const OTHER_ICON: f64 = 32.0;
    /// The same in a row of search results.
    pub const SMALL_SIZE: f64 = 24.0;
    /// The same in a row of search results.
    pub const SMALL_RADIUS: f64 = 7.0;
    /// The same in a row of search results.
    pub const SMALL_SYMBOL: f64 = 14.0;
    /// The same in a row of search results.
    pub const SMALL_OTHER_ICON: f64 = 16.0;
    /// An icon that covers this much of its square, without the empty edge around it, becomes the tile itself: it is as
    /// big as the tile, and its corners are cut. A round icon covers less than 80%.
    pub const FILLS_FROM: f64 = 0.9;
    /// When another app's icon gets the opposite tile: it has less color than this (0% is grey, 100% is the strongest
    /// color), and it is brighter than the second in light mode or darker than the third in dark mode. Past those two it
    /// shows better on the opposite tile. The first is high enough for navy and cream, which vanish too.
    pub const COLORLESS: f64 = 0.25;
    /// When another app's icon gets the opposite tile: it has less color than this (0% is grey, 100% is the strongest
    /// color), and it is brighter than the second in light mode or darker than the third in dark mode. Past those two it
    /// shows better on the opposite tile. The first is high enough for navy and cream, which vanish too.
    pub const PALE_FROM: f64 = 0.4;
    /// When another app's icon gets the opposite tile: it has less color than this (0% is grey, 100% is the strongest
    /// color), and it is brighter than the second in light mode or darker than the third in dark mode. Past those two it
    /// shows better on the opposite tile. The first is high enough for navy and cream, which vanish too.
    pub const DARK_TO: f64 = 0.17;
    /// The glow around a hovered tile: how far it spreads, and how much wider than the tile it starts.
    pub const GLOW_RADIUS: f64 = 9.0;
    /// The glow around a hovered tile: how far it spreads, and how much wider than the tile it starts.
    pub const GLOW_SPREAD: f64 = 1.5;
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

pub mod settings {
    //! The Settings window: glass, with the pages listed on the left and the chosen page on the right.
    //! Pages are made of cards (glass on glass, with radius.menu corners) holding rows. The rows of the
    //! page list and of the drop-down lists are as tall as a menu's (menu.row-height), and the switches
    //! are the menus' (menu.switch-*).

    /// The window's size when it opens, without its title bar.
    pub const WIDTH: f64 = 720.0;
    /// The window's size when it opens, without its title bar.
    pub const HEIGHT: f64 = 444.0;
    /// The page list on the left: its width, the space around it and above its first row, the space
    /// between rows, and where a row's icon starts. The chosen page's row is filled with color.line.
    pub const SIDEBAR_WIDTH: f64 = 198.0;
    /// The page list on the left: its width, the space around it and above its first row, the space
    /// between rows, and where a row's icon starts. The chosen page's row is filled with color.line.
    pub const SIDEBAR_PADDING: f64 = 12.0;
    /// The page list on the left: its width, the space around it and above its first row, the space
    /// between rows, and where a row's icon starts. The chosen page's row is filled with color.line.
    pub const SIDEBAR_TOP: f64 = 6.0;
    /// The page list on the left: its width, the space around it and above its first row, the space
    /// between rows, and where a row's icon starts. The chosen page's row is filled with color.line.
    pub const SIDEBAR_GAP: f64 = 3.0;
    /// The page list on the left: its width, the space around it and above its first row, the space
    /// between rows, and where a row's icon starts. The chosen page's row is filled with color.line.
    pub const SIDEBAR_INSET: f64 = 12.0;
    /// Space around the page, and above it.
    pub const PAGE_PADDING: f64 = 24.0;
    /// Space around the page, and above it.
    pub const PAGE_TOP: f64 = 12.0;
    /// Space between a page's parts.
    pub const SECTION_GAP: f64 = 18.0;
    /// A heading above a card ("Built-in display"), and the space between it and the card.
    pub const HEADING_HEIGHT: f64 = 24.0;
    /// A heading above a card ("Built-in display"), and the space between it and the card.
    pub const HEADING_GAP: f64 = 6.0;
    /// Where a card's rows start and end, from its sides.
    pub const CARD_INSET: f64 = 18.0;
    /// A row in a card; one with a line of explanation under its name; one that only shows a fact.
    pub const ROW_HEIGHT: f64 = 48.0;
    /// A row in a card; one with a line of explanation under its name; one that only shows a fact.
    pub const TALL_ROW_HEIGHT: f64 = 60.0;
    /// A row in a card; one with a line of explanation under its name; one that only shows a fact.
    pub const FACT_ROW_HEIGHT: f64 = 42.0;
    /// Space between things in a row.
    pub const ITEM_GAP: f64 = 12.0;
    /// Space between a row's name and its explanation.
    pub const LINE_GAP: f64 = 3.0;
    /// Small icons: arrows, ticks, the x that removes an app, the handle that drags one.
    pub const SMALL_ICON: f64 = 14.0;
    /// Space between a small icon and the text it belongs to.
    pub const SMALL_ICON_GAP: f64 = 6.0;
    /// The pictures of light and dark mode: their height, and the space between them.
    pub const PREVIEW_HEIGHT: f64 = 126.0;
    /// The pictures of light and dark mode: their height, and the space between them.
    pub const PREVIEW_GAP: f64 = 18.0;
    /// The ring around the chosen picture (color.accent) sits this far outside it.
    pub const PREVIEW_RING: f64 = 3.0;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_BAR: f64 = 6.0;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_WINDOW_TOP: f64 = 24.0;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_WINDOW_WIDTH: f64 = 0.52;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_WINDOW_HEIGHT: f64 = 66.0;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_WINDOW_RADIUS: f64 = 6.0;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_DOCK_WIDTH: f64 = 72.0;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_DOCK_HEIGHT: f64 = 9.0;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_DOCK_BOTTOM: f64 = 6.0;
    /// In the pictures: the top bar, a window (its place, size, corners) and the dock.
    pub const PREVIEW_DOCK_RADIUS: f64 = 3.0;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_LINE_INSET: f64 = 9.0;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_LINE_TOP: f64 = 18.0;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_LINE_STEP: f64 = 9.0;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_LINE_HEIGHT: f64 = 3.0;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_LINE_FIRST: f64 = 48.0;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_LINE_SECOND: f64 = 72.0;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_LINE_THIRD: f64 = 60.0;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_HEADING_STRENGTH: f64 = 0.5;
    /// The lines standing for text in the pictures' window: where they start, how thick and long they
    /// are, and how strong next to color.text. The first is a heading.
    pub const PREVIEW_TEXT_STRENGTH: f64 = 0.25;
    /// A row of choices (100%, 125%...): its height, each choice's width, and how far in the chosen
    /// one sits.
    pub const SEGMENT_HEIGHT: f64 = 30.0;
    /// A row of choices (100%, 125%...): its height, each choice's width, and how far in the chosen
    /// one sits.
    pub const SEGMENT_WIDTH: f64 = 51.0;
    /// A row of choices (100%, 125%...): its height, each choice's width, and how far in the chosen
    /// one sits.
    pub const SEGMENT_INSET: f64 = 2.0;
    /// A drop-down list: solid (color.solid), with radius.menu corners. Its width, the space above the
    /// first row and below the last, and where rows start and end.
    pub const DROPDOWN_WIDTH: f64 = 216.0;
    /// A drop-down list: solid (color.solid), with radius.menu corners. Its width, the space above the
    /// first row and below the last, and where rows start and end.
    pub const DROPDOWN_PADDING: f64 = 6.0;
    /// A drop-down list: solid (color.solid), with radius.menu corners. Its width, the space above the
    /// first row and below the last, and where rows start and end.
    pub const DROPDOWN_INSET: f64 = 12.0;
    /// It is at most this many rows tall; longer lists scroll.
    pub const DROPDOWN_MAX_ROWS: usize = 6;
    /// The logo on the About page, and the space between it and the lines under it.
    pub const LOGO: f64 = 72.0;
    /// The logo on the About page, and the space between it and the lines under it.
    pub const LOGO_GAP: f64 = 6.0;
}

pub mod control {
    //! What the elements of the design kit share.

    /// How strong something is that can't be used now.
    pub const DISABLED: f64 = 0.4;
    /// The ring around what holds the keyboard.
    pub const RING_WIDTH: f64 = 3.0;
    /// Things that slide to a new place: the chosen one of a few, a tick box filling.
    pub const SLIDE_MS: u32 = 220;
    /// Something pressed gets this small, this fast.
    pub const PRESS_SCALE: f64 = 0.97;
    /// Something pressed gets this small, this fast.
    pub const PRESS_TIME_MS: u32 = 60;
    /// Words in tabs, chips, choices and days.
    pub const TEXT: f64 = 13.0;
    /// A number typed as a code.
    pub const CODE_TEXT: f64 = 19.0;
    /// Very small words: a count on a row, the days of the week.
    pub const TINY_TEXT: f64 = 11.0;
    /// The height of one line of small words.
    pub const TEXT_HEIGHT: f64 = 18.0;
}

pub mod button {
    /// Buttons.
    pub const HEIGHT: f64 = 30.0;
    /// Buttons.
    pub const PADDING: f64 = 16.0;
    /// The space next to an icon or an arrow in a button is this much smaller.
    pub const ICON_SIDE: f64 = 4.0;
    /// The space next to an icon or an arrow in a button is this much smaller.
    pub const ARROW_SIDE: f64 = 6.0;
    /// An icon in a button, the arrow of one that opens a menu, and the space next to them.
    pub const ICON: f64 = 14.0;
    /// An icon in a button, the arrow of one that opens a menu, and the space next to them.
    pub const ARROW: f64 = 12.0;
    /// An icon in a button, the arrow of one that opens a menu, and the space next to them.
    pub const GAP: f64 = 7.0;
    /// An icon on its own that can be pressed.
    pub const ICON_BUTTON: f64 = 30.0;
    /// One part of a few joined buttons, and the number between two.
    pub const JOINED_WIDTH: f64 = 36.0;
    /// One part of a few joined buttons, and the number between two.
    pub const NUMBER_WIDTH: f64 = 42.0;
    /// The round button, and the space between the ones it opens into.
    pub const ROUND: f64 = 36.0;
    /// The round button, and the space between the ones it opens into.
    pub const ROUND_GAP: f64 = 10.0;
    /// After the work a button started is done, its tick stays this long.
    pub const DONE_TIME_MS: u32 = 900;
    /// A button in two parts: how far in the arrow of the second part sits.
    pub const SPLIT_SIDE: f64 = 8.0;
    /// A bigger icon on its own, like Play.
    pub const LARGE_ICON: f64 = 20.0;
    /// The round button's icons come in after its drops: when the first starts, and each next one.
    pub const OPEN_WAIT_MS: u32 = 60;
    /// The round button's icons come in after its drops: when the first starts, and each next one.
    pub const OPEN_STEP_MS: u32 = 50;
}

pub mod switch {
    /// The switch. Its knob is a drop: the front leaves first and the back follows.
    pub const WIDTH: f64 = 42.0;
    /// The switch. Its knob is a drop: the front leaves first and the back follows.
    pub const HEIGHT: f64 = 24.0;
    /// The switch. Its knob is a drop: the front leaves first and the back follows.
    pub const KNOB_WIDTH: f64 = 24.0;
    /// The switch. Its knob is a drop: the front leaves first and the back follows.
    pub const KNOB_INSET: f64 = 3.0;
    /// Pressed, the knob stretches this much toward where it will go.
    pub const STRETCH: f64 = 4.0;
}

pub mod check {
    /// Tick boxes and round choices.
    pub const SIZE: f64 = 18.0;
    /// Tick boxes and round choices.
    pub const ICON: f64 = 12.0;
    /// The dot in a round choice.
    pub const DOT: f64 = 8.0;
    /// The space between the box and its words, and the height of both.
    pub const GAP: f64 = 9.0;
    /// The space between the box and its words, and the height of both.
    pub const HEIGHT: f64 = 30.0;
}

pub mod choice {
    /// Choosing by picture or by color. A picture, the line around the chosen one, and a color.
    pub const PICTURE_WIDTH: f64 = 102.0;
    /// Choosing by picture or by color. A picture, the line around the chosen one, and a color.
    pub const PICTURE_HEIGHT: f64 = 66.0;
    /// Choosing by picture or by color. A picture, the line around the chosen one, and a color.
    pub const LINE: f64 = 2.0;
    /// Choosing by picture or by color. A picture, the line around the chosen one, and a color.
    pub const COLOR: f64 = 20.0;
}

pub mod swatch {
    use crate::{Color};

    /// The colors that Settings offers for the accent. Porcelain's own green-blue is the first, and any other one can
    /// be mixed next to them.
    pub const PORCELAIN: Color = Color::hex(0x30525F);
    /// The colors that Settings offers for the accent. Porcelain's own green-blue is the first, and any other one can
    /// be mixed next to them.
    pub const ROSE: Color = Color::hex(0xA3485E);
    /// The colors that Settings offers for the accent. Porcelain's own green-blue is the first, and any other one can
    /// be mixed next to them.
    pub const AMBER: Color = Color::hex(0x96652B);
    /// The colors that Settings offers for the accent. Porcelain's own green-blue is the first, and any other one can
    /// be mixed next to them.
    pub const SAGE: Color = Color::hex(0x527A4B);
    /// The colors that Settings offers for the accent. Porcelain's own green-blue is the first, and any other one can
    /// be mixed next to them.
    pub const VIOLET: Color = Color::hex(0x6C5599);
    /// The colors that Settings offers for the accent. Porcelain's own green-blue is the first, and any other one can
    /// be mixed next to them.
    pub const GRAPHITE: Color = Color::hex(0x575C66);
    /// The strips to mix a color with: how thick they are.
    pub const STRIP: f64 = 12.0;
}

pub mod unfinished {
    use crate::{Color};

    /// Settings that don't work yet. Ugly on purpose, so that nobody forgets them: this must be gone before anyone
    /// else uses Porcelain.
    pub const COLOR: Color = Color::hex(0xFF0000);
    /// Settings that don't work yet. Ugly on purpose, so that nobody forgets them: this must be gone before anyone
    /// else uses Porcelain.
    pub const LINE: f64 = 6.0;
    /// Settings that don't work yet. Ugly on purpose, so that nobody forgets them: this must be gone before anyone
    /// else uses Porcelain.
    pub const ROW_LINE: f64 = 2.0;
    /// Settings that don't work yet. Ugly on purpose, so that nobody forgets them: this must be gone before anyone
    /// else uses Porcelain.
    pub const HEIGHT: f64 = 240.0;
}

pub mod pages {
    /// The dots for pages: the height of their row, and where the first one starts.
    pub const HEIGHT: f64 = 24.0;
    /// The dots for pages: the height of their row, and where the first one starts.
    pub const START: f64 = 4.0;
}

pub mod field {
    /// Text fields: the space at both ends, and the shortest one.
    pub const PADDING: f64 = 10.0;
    /// Text fields: the space at both ends, and the shortest one.
    pub const NARROWEST: f64 = 90.0;
    /// A field for longer text.
    pub const AREA_HEIGHT: f64 = 84.0;
    /// A field with labels in it, and the least room left to type the next one.
    pub const TAGS_NARROWEST: f64 = 180.0;
    /// A field with labels in it, and the least room left to type the next one.
    pub const TAGS_TYPING: f64 = 60.0;
}

pub mod line {
    //! The kit's slider, and lines that fill up.

    /// The slider's height, its line, and the clear piece you hold.
    pub const HEIGHT: f64 = 30.0;
    /// The slider's height, its line, and the clear piece you hold.
    pub const THICKNESS: f64 = 4.0;
    /// The slider's height, its line, and the clear piece you hold.
    pub const THUMB_WIDTH: f64 = 26.0;
    /// The slider's height, its line, and the clear piece you hold.
    pub const THUMB_HEIGHT: f64 = 16.0;
    /// Held, the piece grows to this.
    pub const THUMB_HELD: f64 = 1.12;
    /// The dots under a slider with stops, and how far under the middle they sit.
    pub const STOP: f64 = 3.0;
    /// The dots under a slider with stops, and how far under the middle they sit.
    pub const STOP_DROP: f64 = 11.0;
    /// A key press moves it this far.
    pub const STEP: f64 = 0.05;
    /// The shortest slider, and the shortest line that fills.
    pub const SHORTEST: f64 = 90.0;
    /// The shortest slider, and the shortest line that fills.
    pub const LOADING_SHORTEST: f64 = 60.0;
    /// A line that fills glides to its new length.
    pub const FILL_TIME_MS: u32 = 300;
}

pub mod list {
    /// Rows in lists and menus.
    pub const ROW_HEIGHT: f64 = 33.0;
    /// A row in a list of files when "Compact" is on.
    pub const ROW_COMPACT: f64 = 27.0;
    /// Between a name and the words under it.
    pub const UNDER_GAP: f64 = 3.0;
    /// A count at the end of a row.
    pub const BADGE: f64 = 18.0;
    /// A key on the keyboard ("Ctrl").
    pub const KEY: f64 = 24.0;
    /// The space on both sides of its name.
    pub const KEY_PADDING: f64 = 7.0;
    /// The part of a folder's row that opens it.
    pub const TREE_ARROW: f64 = 20.0;
    /// A person without a picture.
    pub const AVATAR: f64 = 30.0;
    /// A table's first column is this many times as wide as the others.
    pub const TABLE_FIRST: usize = 2;
    /// The narrowest menu.
    pub const MENU_NARROWEST: f64 = 180.0;
    /// Resting on a row opens its inner menu after this long, or closes the one that is open.
    pub const INNER_OPEN_MS: u32 = 120;
    /// Resting on a row opens its inner menu after this long, or closes the one that is open.
    pub const INNER_SWITCH_MS: u32 = 220;
}

pub mod scroll {
    /// The scroll bar: its width, its distance from the edge, its shortest length, and how long it
    /// stays after the last scroll.
    pub const WIDTH: f64 = 6.0;
    /// The scroll bar: its width, its distance from the edge, its shortest length, and how long it
    /// stays after the last scroll.
    pub const INSET: f64 = 3.0;
    /// The scroll bar: its width, its distance from the edge, its shortest length, and how long it
    /// stays after the last scroll.
    pub const SHORTEST: f64 = 24.0;
    /// The scroll bar: its width, its distance from the edge, its shortest length, and how long it
    /// stays after the last scroll.
    pub const STAY_MS: u32 = 900;
}

pub mod dialog {
    /// Dialogs.
    pub const WIDTH: f64 = 348.0;
    /// Dialogs.
    pub const PADDING: f64 = 24.0;
    /// Space between their words, and above the buttons.
    pub const GAP: f64 = 9.0;
    /// Space between their words, and above the buttons.
    pub const BUTTONS_GAP: f64 = 12.0;
}

pub mod notice {
    /// Notifications (a card at the top right), the small message with Undo, and the banner that shows what
    /// a key changed: volume, microphone, brightness or keyboard language.
    pub const WIDTH: f64 = 324.0;
    /// How long a notification and a small message stay.
    pub const STAY_MS: u32 = 6000;
    /// How long a notification and a small message stay.
    pub const TOAST_STAY_MS: u32 = 5000;
    /// How long a notification and a small message stay.
    pub const TOAST_HEIGHT: f64 = 39.0;
    /// How long a notification and a small message stay.
    pub const TOAST_BOTTOM: f64 = 36.0;
    /// How long a notification and a small message stay.
    pub const TOAST_PADDING: f64 = 14.0;
    /// The banner of a key: one pill of the windows' glass, round at the ends (radius.control), at the
    /// bottom in the middle of the screen. It is this wide with a level; a language makes it as wide as it
    /// needs, and the microphone is a circle.
    pub const VOLUME_WIDTH: f64 = 216.0;
    /// The banner of a key: one pill of the windows' glass, round at the ends (radius.control), at the
    /// bottom in the middle of the screen. It is this wide with a level; a language makes it as wide as it
    /// needs, and the microphone is a circle.
    pub const VOLUME_HEIGHT: f64 = 42.0;
    /// From the screen's bottom edge: above the dock, and in the same place while the dock is hidden.
    pub const VOLUME_BOTTOM: f64 = 96.0;
    /// Over a window that fills the whole screen, where the dock can't come: below a video's subtitles.
    pub const VOLUME_BOTTOM_FULL_SCREEN: f64 = 24.0;
    /// How long it stays after the last press.
    pub const VOLUME_STAY_MS: u32 = 1200;
    /// A language's name is cut off after this.
    pub const LANGUAGE_WIDEST: f64 = 180.0;
}

pub mod chip {
    /// A filter that can be on or off, and a label in a text field.
    pub const HEIGHT: f64 = 27.0;
    /// A filter that can be on or off, and a label in a text field.
    pub const TAG_HEIGHT: f64 = 22.0;
}

pub mod calendar {
    /// The calendar.
    pub const WIDTH: f64 = 238.0;
    /// The calendar.
    pub const DAY_HEIGHT: f64 = 33.0;
    /// The calendar.
    pub const DAY_CIRCLE: f64 = 30.0;
    /// The calendar.
    pub const NAMES_HEIGHT: f64 = 27.0;
    /// The field that opens it, and the hours and minutes in a time field.
    pub const FIELD_WIDTH: f64 = 180.0;
    /// The field that opens it, and the hours and minutes in a time field.
    pub const TIME_WIDTH: f64 = 26.0;
    /// The field that opens it, and the hours and minutes in a time field.
    pub const TIME_HEIGHT: f64 = 21.0;
}

pub mod code {
    /// The boxes for a code of a few numbers.
    pub const WIDTH: f64 = 33.0;
    /// The boxes for a code of a few numbers.
    pub const HEIGHT: f64 = 42.0;
}

pub mod tab {
    /// Tabs: the widest and the narrowest, and the round button that closes one.
    pub const WIDTH: f64 = 156.0;
    /// Tabs: the widest and the narrowest, and the round button that closes one.
    pub const NARROWEST: f64 = 60.0;
    /// Tabs: the widest and the narrowest, and the round button that closes one.
    pub const CLOSE: f64 = 20.0;
    /// The shortest row of tabs.
    pub const ROW_NARROWEST: f64 = 240.0;
}

pub mod steps {
    /// One page after another, like setting up a new computer: the height, and how far a page slides.
    pub const HEIGHT: f64 = 210.0;
    /// One page after another, like setting up a new computer: the height, and how far a page slides.
    pub const SLIDE: f64 = 48.0;
}

pub mod split {
    /// Two sides with a line to drag: how wide the left one starts, and how far it goes.
    pub const USUAL: f64 = 180.0;
    /// Two sides with a line to drag: how wide the left one starts, and how far it goes.
    pub const NARROWEST: f64 = 120.0;
    /// Two sides with a line to drag: how wide the left one starts, and how far it goes.
    pub const WIDEST: f64 = 320.0;
}

pub mod file {
    //! Files in a window.

    /// A file in a grid, its picture, a photo in a row of photos. There is room for a name of two lines, also
    /// when it only needs one, so all rows line up.
    pub const WIDTH: f64 = 96.0;
    /// A file in a grid, its picture, a photo in a row of photos. There is room for a name of two lines, also
    /// when it only needs one, so all rows line up.
    pub const HEIGHT: f64 = 102.0;
    /// A file in a grid, its picture, a photo in a row of photos. There is room for a name of two lines, also
    /// when it only needs one, so all rows line up.
    pub const NAME_HEIGHT: f64 = 32.0;
    /// A file in a grid, its picture, a photo in a row of photos. There is room for a name of two lines, also
    /// when it only needs one, so all rows line up.
    pub const PICTURE: f64 = 36.0;
    /// A file in a grid, its picture, a photo in a row of photos. There is room for a name of two lines, also
    /// when it only needs one, so all rows line up.
    pub const PHOTO: f64 = 66.0;
    /// "Icon size" changes the picture in the grid, from the first to the second in steps of `space.small`. The
    /// usual is `picture`.
    pub const ICON_SMALLEST: f64 = 24.0;
    /// "Icon size" changes the picture in the grid, from the first to the second in steps of `space.small`. The
    /// usual is `picture`.
    pub const ICON_LARGEST: f64 = 96.0;
    /// The small picture of a photo in the grid.
    pub const THUMB_WIDTH: f64 = 54.0;
    /// The small picture of a photo in the grid.
    pub const THUMB_HEIGHT: f64 = 42.0;
    /// Folders next to each other: how wide a new column is. Its line can be dragged as far as `split` says.
    pub const COLUMN_WIDTH: f64 = 192.0;
    /// In a list, what stands after the name: the day it changed, its size, what kind of file it is.
    pub const DATE_WIDTH: f64 = 126.0;
    /// In a list, what stands after the name: the day it changed, its size, what kind of file it is.
    pub const SIZE_WIDTH: f64 = 66.0;
    /// In a list, what stands after the name: the day it changed, its size, what kind of file it is.
    pub const KIND_WIDTH: f64 = 96.0;
    /// What is known about the chosen one, on the right: how wide the panel is, how big the icon of something
    /// without a picture, and a picture's height: this much of its width, and never more than the second.
    pub const PREVIEW_WIDTH: f64 = 240.0;
    /// What is known about the chosen one, on the right: how wide the panel is, how big the icon of something
    /// without a picture, and a picture's height: this much of its width, and never more than the second.
    pub const PREVIEW_ICON: f64 = 72.0;
    /// What is known about the chosen one, on the right: how wide the panel is, how big the icon of something
    /// without a picture, and a picture's height: this much of its width, and never more than the second.
    pub const PREVIEW_PICTURE: f64 = 0.72;
    /// What is known about the chosen one, on the right: how wide the panel is, how big the icon of something
    /// without a picture, and a picture's height: this much of its width, and never more than the second.
    pub const PREVIEW_PICTURE_TALLEST: f64 = 234.0;
    /// A bar of buttons above the files.
    pub const TOOLBAR_HEIGHT: f64 = 42.0;
    /// The drop area.
    pub const DROP_HEIGHT: f64 = 120.0;
}

pub mod spread {
    /// All windows at once, side by side. A window is never larger than this much of itself, so that even one alone
    /// shows that this isn't the usual desktop.
    pub const LARGEST: f64 = 0.9;
    /// The ring around the window under the mouse, in color.accent, and the space between it and the window. It fades
    /// in and out like a hovered icon's glow.
    pub const RING_WIDTH: f64 = 3.0;
    /// The ring around the window under the mouse, in color.accent, and the space between it and the window. It fades
    /// in and out like a hovered icon's glow.
    pub const RING_GAP: f64 = 3.0;
}

pub mod switcher {
    //! Alt+Tab: every open window as a small picture on one glass panel (radius.card) in the middle of the screen. The
    //! chosen one lies on color.selection.

    /// One window: its width, its corners, and the space around what is in it. Its app's tile (app-tile.small-size) and
    /// title stand above its picture.
    pub const ITEM_WIDTH: f64 = 228.0;
    /// One window: its width, its corners, and the space around what is in it. Its app's tile (app-tile.small-size) and
    /// title stand above its picture.
    pub const ITEM_RADIUS: f64 = 12.0;
    /// One window: its width, its corners, and the space around what is in it. Its app's tile (app-tile.small-size) and
    /// title stand above its picture.
    pub const ITEM_PADDING: f64 = 9.0;
    /// One window: its width, its corners, and the space around what is in it. Its app's tile (app-tile.small-size) and
    /// title stand above its picture.
    pub const TITLE: f64 = 13.0;
    /// Its picture: the height, and the corners.
    pub const PICTURE_HEIGHT: f64 = 132.0;
    /// Its picture: the height, and the corners.
    pub const PICTURE_RADIUS: f64 = 9.0;
}

pub mod login {
    //! The login screen: the wallpaper turned into soft color, the time at the top, and a glass card in the middle with who
    //! logs in and the password field.

    /// The time: its size and weight. The day below it, and the space between them. Both stand halfway between the top of the
    /// screen and the card.
    pub const CLOCK: f64 = 84.0;
    /// The time: its size and weight. The day below it, and the space between them. Both stand halfway between the top of the
    /// screen and the card.
    pub const CLOCK_WEIGHT: usize = 400;
    /// The time: its size and weight. The day below it, and the space between them. Both stand halfway between the top of the
    /// screen and the card.
    pub const CLOCK_GAP: f64 = 10.0;
    /// The time: its size and weight. The day below it, and the space between them. Both stand halfway between the top of the
    /// screen and the card.
    pub const DAY: f64 = 22.0;
    /// The card. It has the proportions of a bank card, 1.586 to 1.
    pub const CARD_WIDTH: f64 = 476.0;
    /// The card. It has the proportions of a bank card, 1.586 to 1.
    pub const CARD_HEIGHT: f64 = 300.0;
    /// The space between its edges and the password field.
    pub const CARD_PADDING: f64 = 30.0;
    /// The person: the round picture, the icon in it, their distance from the card's top left corner, the space to the name,
    /// and the name.
    pub const FACE: f64 = 75.0;
    /// The person: the round picture, the icon in it, their distance from the card's top left corner, the space to the name,
    /// and the name.
    pub const FACE_ICON: f64 = 33.0;
    /// The person: the round picture, the icon in it, their distance from the card's top left corner, the space to the name,
    /// and the name.
    pub const FACE_INSET: f64 = 33.0;
    /// The person: the round picture, the icon in it, their distance from the card's top left corner, the space to the name,
    /// and the name.
    pub const FACE_GAP: f64 = 16.0;
    /// The person: the round picture, the icon in it, their distance from the card's top left corner, the space to the name,
    /// and the name.
    pub const NAME: f64 = 32.0;
    /// The password field: its height, the space before what is typed and its size, the round button and its arrow.
    pub const FIELD_HEIGHT: f64 = 57.0;
    /// The password field: its height, the space before what is typed and its size, the round button and its arrow.
    pub const FIELD_INSET: f64 = 22.0;
    /// The password field: its height, the space before what is typed and its size, the round button and its arrow.
    pub const GO: f64 = 45.0;
    /// The password field: its height, the space before what is typed and its size, the round button and its arrow.
    pub const GO_ICON: f64 = 16.0;
    /// The password field: its height, the space before what is typed and its size, the round button and its arrow.
    pub const FIELD_TEXT: f64 = 18.0;
    /// What the system has to say ("Caps Lock is on"), just above the field.
    pub const SAY: f64 = 14.0;
    /// What the system has to say ("Caps Lock is on"), just above the field.
    pub const SAY_GAP: f64 = 9.0;
    /// The large faint logo on the card: its size, how far it runs out at the right and at the top, and how strong it is.
    pub const MARK: f64 = 400.0;
    /// The large faint logo on the card: its size, how far it runs out at the right and at the top, and how strong it is.
    pub const MARK_RIGHT: f64 = 86.0;
    /// The large faint logo on the card: its size, how far it runs out at the right and at the top, and how strong it is.
    pub const MARK_TOP: f64 = 50.0;
    /// The large faint logo on the card: its size, how far it runs out at the right and at the top, and how strong it is.
    pub const MARK_LIGHT_STRENGTH: f64 = 0.13;
    /// The large faint logo on the card: its size, how far it runs out at the right and at the top, and how strong it is.
    pub const MARK_DARK_STRENGTH: f64 = 0.1;
    /// The other people, below the card: the space to the card, the round picture and its icon, the name.
    pub const OTHERS_GAP: f64 = 24.0;
    /// The other people, below the card: the space to the card, the round picture and its icon, the name.
    pub const OTHERS_FACE: f64 = 42.0;
    /// The other people, below the card: the space to the card, the round picture and its icon, the name.
    pub const OTHERS_ICON: f64 = 20.0;
    /// The other people, below the card: the space to the card, the round picture and its icon, the name.
    pub const OTHERS_NAME: f64 = 18.0;
    /// Language, sleep, restart and turn off, in the bottom right corner: their distance from the edges, the size of the words
    /// and of the icons.
    pub const CORNER_RIGHT: f64 = 36.0;
    /// Language, sleep, restart and turn off, in the bottom right corner: their distance from the edges, the size of the words
    /// and of the icons.
    pub const CORNER_BOTTOM: f64 = 30.0;
    /// Language, sleep, restart and turn off, in the bottom right corner: their distance from the edges, the size of the words
    /// and of the icons.
    pub const CORNER_TEXT: f64 = 16.0;
    /// Language, sleep, restart and turn off, in the bottom right corner: their distance from the edges, the size of the words
    /// and of the icons.
    pub const CORNER_ICON: f64 = 20.0;
    /// The soft wallpaper: how far it is blurred, its color, and in dark mode its brightness.
    pub const WALLPAPER_BLUR: f64 = 72.0;
    /// The soft wallpaper: how far it is blurred, its color, and in dark mode its brightness.
    pub const WALLPAPER_LIGHT_SATURATION: f64 = 1.3;
    /// The soft wallpaper: how far it is blurred, its color, and in dark mode its brightness.
    pub const WALLPAPER_DARK_SATURATION: f64 = 1.4;
    /// The soft wallpaper: how far it is blurred, its color, and in dark mode its brightness.
    pub const WALLPAPER_DARK_BRIGHTNESS: f64 = 0.62;
    /// People choose their own wallpaper. It is held back to this grey, so that words can be read on it: never darker in light
    /// mode, never brighter in dark mode.
    pub const WALLPAPER_LIGHT_DARKEST: f64 = 0.6;
    /// People choose their own wallpaper. It is held back to this grey, so that words can be read on it: never darker in light
    /// mode, never brighter in dark mode.
    pub const WALLPAPER_DARK_BRIGHTEST: f64 = 0.36;
    /// It fades in over the start-up dots. Then the card fades away and the wallpaper gets sharp, as the desktop has it.
    pub const FADE_IN_TIME_MS: u32 = 300;
    /// It fades in over the start-up dots. Then the card fades away and the wallpaper gets sharp, as the desktop has it.
    pub const FADE_OUT_TIME_MS: u32 = 400;
}

pub mod desk {
    //! Files and folders on the desktop: columns from the top left, under the windows.

    /// One file: its width and height, and the space between two. The space above the first and left of it.
    pub const ITEM_WIDTH: f64 = 96.0;
    /// One file: its width and height, and the space between two. The space above the first and left of it.
    pub const ITEM_HEIGHT: f64 = 102.0;
    /// One file: its width and height, and the space between two. The space above the first and left of it.
    pub const GAP: f64 = 6.0;
    /// One file: its width and height, and the space between two. The space above the first and left of it.
    pub const TOP: f64 = 42.0;
    /// One file: its width and height, and the space between two. The space above the first and left of it.
    pub const LEFT: f64 = 12.0;
    /// The space the dock needs below them.
    pub const BOTTOM: f64 = 84.0;
    /// Its icon in three sizes, and the space around and below the icon. The one in the middle is the usual one; a
    /// larger icon makes the whole thing that much larger.
    pub const ICON_SMALL: f64 = 24.0;
    /// Its icon in three sizes, and the space around and below the icon. The one in the middle is the usual one; a
    /// larger icon makes the whole thing that much larger.
    pub const ICON: f64 = 36.0;
    /// Its icon in three sizes, and the space around and below the icon. The one in the middle is the usual one; a
    /// larger icon makes the whole thing that much larger.
    pub const ICON_LARGE: f64 = 60.0;
    /// Its icon in three sizes, and the space around and below the icon. The one in the middle is the usual one; a
    /// larger icon makes the whole thing that much larger.
    pub const PADDING: f64 = 12.0;
    /// Its icon in three sizes, and the space around and below the icon. The one in the middle is the usual one; a
    /// larger icon makes the whole thing that much larger.
    pub const ICON_GAP: f64 = 9.0;
    /// Its name: up to two lines this high. A soft halo keeps the words readable on any wallpaper.
    pub const NAME: f64 = 12.0;
    /// Its name: up to two lines this high. A soft halo keeps the words readable on any wallpaper.
    pub const LINE: f64 = 16.0;
    /// Its name: up to two lines this high. A soft halo keeps the words readable on any wallpaper.
    pub const HALO_RADIUS: f64 = 6.0;
    /// How strong the halo is, and the box drawn with the mouse: its corners, its face and its line.
    pub const HALO_STRENGTH: f64 = 0.85;
    /// How strong the halo is, and the box drawn with the mouse: its corners, its face and its line.
    pub const BOX_RADIUS: f64 = 6.0;
    /// How strong the halo is, and the box drawn with the mouse: its corners, its face and its line.
    pub const BOX_STRENGTH: f64 = 0.4;
    /// How strong the halo is, and the box drawn with the mouse: its corners, its face and its line.
    pub const BOX_LINE_STRENGTH: f64 = 0.45;
}

pub mod loading {
    //! Everything that waits. It only runs while it can be seen.

    /// The dots next to words: their width and height.
    pub const DOTS_WIDTH: f64 = 30.0;
    /// The dots next to words: their width and height.
    pub const DOTS_HEIGHT: f64 = 12.0;
    /// The big one, and a whole window's.
    pub const SIZE: f64 = 48.0;
    /// The big one, and a whole window's.
    pub const WINDOW_SIZE: f64 = 84.0;
    /// The line with drops coming in.
    pub const INCOMING_HEIGHT: f64 = 14.0;
    /// The drops pull together into one with a tick.
    pub const DONE_TIME_MS: u32 = 460;
    /// The grey shapes standing for words: how thick they are, and how fast they breathe.
    pub const PLACEHOLDER: f64 = 8.0;
    /// The grey shapes standing for words: how thick they are, and how fast they breathe.
    pub const BREATH_MS: u32 = 520;
}

pub mod graph {
    //! Graphs.

    /// A line over time, and how thick it is.
    pub const HEIGHT: f64 = 96.0;
    /// A line over time, and how thick it is.
    pub const STROKE: f64 = 2.0;
    /// The shortest one, the dot under the mouse with its middle, and the dots next to names.
    pub const NARROWEST: f64 = 120.0;
    /// The shortest one, the dot under the mouse with its middle, and the dots next to names.
    pub const DOT: f64 = 12.0;
    /// The shortest one, the dot under the mouse with its middle, and the dots next to names.
    pub const DOT_MIDDLE: f64 = 8.0;
    /// The shortest one, the dot under the mouse with its middle, and the dots next to names.
    pub const KEY: f64 = 8.0;
    /// The color under the line.
    pub const UNDER: f64 = 0.1;
    /// How full: the ring and its thickness.
    pub const RING: f64 = 78.0;
    /// How full: the ring and its thickness.
    pub const RING_STROKE: f64 = 5.0;
    /// Bars next to each other.
    pub const BAR_WIDTH: f64 = 18.0;
    /// Bars next to each other.
    pub const BAR_RADIUS: f64 = 4.0;
    /// What fills a disk.
    pub const PARTS_HEIGHT: f64 = 12.0;
}

