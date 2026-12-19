//! Porcelain: settings for Porcelain OS's own additions to niri.
//!
//! ```kdl
//! porcelain {
//!     dark-mode
//!     reduce-transparency
//! }
//! ```

use crate::utils::{Flag, MergeWith};

/// Porcelain OS appearance settings.
///
/// They style what the compositor draws itself, such as the title bars of windows that use
/// server-side decorations.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Porcelain {
    /// Dark mode instead of the default light mode.
    pub dark_mode: bool,
    /// Draw glass as a solid color, without blur or translucency.
    pub reduce_transparency: bool,
}

#[derive(knuffel::Decode, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PorcelainPart {
    #[knuffel(child)]
    pub dark_mode: Option<Flag>,
    #[knuffel(child)]
    pub reduce_transparency: Option<Flag>,
}

impl MergeWith<PorcelainPart> for Porcelain {
    fn merge_with(&mut self, part: &PorcelainPart) {
        merge!((self, part), dark_mode, reduce_transparency);
    }
}
