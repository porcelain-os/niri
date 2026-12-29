//! Porcelain: the user's saved appearance, and the name of the Super key.

use std::path::Path;
use std::{env, fs, io};

/// What the Super key is called wherever a person sees it. Configs, binds and IPC say `Super`.
pub const SUPER_KEY_NAME: &str = "Engine key";

/// The appearance in `~/.config/porcelain/settings.json`, which Porcelain's settings daemon sends
/// through IPC (`Request::SetPorcelain`) once it runs. Read here so the first frame already has
/// it. `None` if there is no file, or it can't be read.
pub fn saved_appearance() -> Option<niri_config::Porcelain> {
    let config = env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(Into::into)
        .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".config")))?;
    let path = config.join("porcelain/settings.json");
    match fs::read_to_string(&path) {
        Ok(text) => match parse(&text) {
            Ok(porcelain) => Some(porcelain),
            Err(err) => {
                warn!("error parsing {path:?}: {err:?}");
                None
            }
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => {
            warn!("error reading {path:?}: {err:?}");
            None
        }
    }
}

fn parse(text: &str) -> serde_json::Result<niri_config::Porcelain> {
    /// The part of the file niri needs.
    #[derive(serde::Deserialize)]
    struct Settings {
        #[serde(default)]
        appearance: niri_ipc::Porcelain,
    }
    Ok(appearance(
        serde_json::from_str::<Settings>(text)?.appearance,
    ))
}

/// The appearance as the settings and IPC have it. An accent that isn't a color is none.
pub fn appearance(settings: niri_ipc::Porcelain) -> niri_config::Porcelain {
    let accent = settings.accent.as_deref();
    niri_config::Porcelain {
        dark_mode: settings.dark_mode,
        reduce_transparency: settings.reduce_transparency,
        reduce_motion: settings.reduce_motion,
        accent: accent.and_then(niri_config::porcelain::theme::Accent::parse),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_appearance_from_the_settings_file() {
        let text = r#"{ "_about": "x", "appearance": { "dark_mode": true }, "displays": {} }"#;
        let porcelain = parse(text).unwrap();
        assert!(porcelain.dark_mode);
        assert!(!porcelain.reduce_transparency && !porcelain.reduce_motion);
        assert_eq!(porcelain.accent, None);
        let accent = |accent: &str| {
            let text = format!(r#"{{ "appearance": {{ "accent": "{accent}" }} }}"#);
            parse(&text)
                .unwrap()
                .accent
                .map(|accent| accent.to_string())
        };
        assert_eq!(accent("#C8323C").as_deref(), Some("#C8323C"));
        assert_eq!(accent("red"), None);
        assert_eq!(parse("{}").unwrap(), niri_config::Porcelain::default());
        assert!(parse("{ \"appearance\"").is_err());
    }
}
