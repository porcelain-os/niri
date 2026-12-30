use fixture::Fixture;

mod client;
mod fixture;
mod server;

mod animations;
mod floating;
mod fullscreen;
mod layer_shell;
mod porcelain;
// Porcelain: the design values come from the design tokens.
mod porcelain_design_values;
mod porcelain_input;
mod porcelain_jitter;
mod porcelain_mod_alone;
mod porcelain_password;
mod porcelain_reach;
mod porcelain_shell_keys;
mod porcelain_spread;
mod porcelain_stacking;
// Porcelain: compositor-drawn title bars.
mod porcelain_title_bars;
// Porcelain: glass.
mod porcelain_glass;
mod porcelain_new_windows;
mod porcelain_popup_glass;
mod remove_output;
mod transactions;
mod window_opening;
