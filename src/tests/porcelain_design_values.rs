//! Porcelain: every color, size and timing Porcelain adds to niri comes from the design tokens
//! (`porcelain/theme`, through `niri_config::porcelain::theme`). This test reads the source and
//! fails on a design value written into it.
//!
//! Porcelain's own files are checked whole: a hex color, a color made from numbers, a literal
//! duration or curve, or a size, amount or time constant set to a number. In niri's own files,
//! only the constants Porcelain added (their doc comment starts with "Porcelain:") are checked.
//!
//! A number that isn't design says so with `// not a design value` at the end of its line or on
//! the line above. Tests (`#[cfg(test)]` modules and `src/tests`) are not checked.

use std::path::Path;

const MARKER: &str = "not a design value";

/// Porcelain's own files, checked whole.
const OWN_FILES: &[&str] = &[
    "src/layout/spread.rs",
    "src/layout/title_bar.rs",
    "src/ui/mru/panel.rs",
    "src/input/title_bar_grab.rs",
    "niri-config/src/porcelain.rs",
];

/// niri's files that Porcelain added constants to.
const NIRI_FILES: &[&str] = &[
    "src/layer/mapped.rs",
    "src/layout/monitor.rs",
    "src/layout/opening_window.rs",
    "src/layout/tile.rs",
    "src/niri.rs",
];

fn starts_with_number(text: &str) -> bool {
    let text = text.trim_start().trim_start_matches('-');
    text.starts_with(|c: char| c.is_ascii_digit())
}

/// The line without a trailing `//` comment (one outside a string).
fn code(line: &str) -> &str {
    let mut in_string = false;
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        match bytes[i] {
            b'"' if i == 0 || bytes[i - 1] != b'\\' => in_string = !in_string,
            b'/' if !in_string && bytes.get(i + 1) == Some(&b'/') => return &line[..i],
            _ => {}
        }
    }
    line
}

/// Why a constant's declaration holds a design value, if it does.
fn design_constant(code: &str) -> Option<&'static str> {
    let declaration = code.trim_start();
    let declaration = declaration
        .strip_prefix("pub(crate) ")
        .or_else(|| declaration.strip_prefix("pub "))
        .unwrap_or(declaration);
    let rest = declaration.strip_prefix("const ")?;
    let (name, rest) = rest.split_once(':')?;
    let (ty, value) = rest.split_once('=')?;
    let ty = ty.trim();
    if !starts_with_number(value) {
        return None;
    }
    if ty == "f64" || ty == "f32" {
        Some("a size or amount of its own")
    } else if name.trim().ends_with("_MS") {
        Some("a time of its own")
    } else if ty == "usize" || ty == "u32" || ty == "i32" {
        Some("a count or size of its own")
    } else {
        None
    }
}

/// Why `code` holds a design value, if it does.
fn design_value(code: &str) -> Option<&'static str> {
    let bytes = code.as_bytes();
    for i in 0..bytes.len().saturating_sub(1) {
        if bytes[i] == b'0' && bytes[i + 1] == b'x' {
            let digits = code[i + 2..]
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .count();
            if digits >= 6 {
                return Some("a hex color");
            }
        }
    }
    for call in [
        "new_unpremul(",
        "Color::new(",
        "from_millis(",
        "from_secs(",
        "from_secs_f64(",
        "CubicBezier(",
    ] {
        for (at, _) in code.match_indices(call) {
            if starts_with_number(&code[at + call.len()..]) {
                return Some(if call.contains("Bezier") {
                    "a curve of its own"
                } else if call.starts_with("from") {
                    "a duration of its own"
                } else {
                    "a color of its own"
                });
            }
        }
    }
    if code.contains("px\"") {
        return Some("a font size of its own");
    }
    design_constant(code)
}

/// The lines up to the first `#[cfg(test)]`.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .take_while(|(_, line)| !line.starts_with("#[cfg(test)]"))
}

fn allowed(line: &str, previous: &str) -> bool {
    line.contains(MARKER) || (previous.trim_start().starts_with("//") && previous.contains(MARKER))
}

#[test]
fn porcelain_draws_only_with_design_tokens() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();

    for file in OWN_FILES {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        let mut previous = "";
        for (n, line) in lines(&text) {
            let skip = allowed(line, previous) || line.trim_start().starts_with("//");
            previous = line;
            if skip {
                continue;
            }
            if let Some(why) = design_value(code(line)) {
                found.push(format!("{file}:{}: {why}: {}", n + 1, line.trim()));
            }
        }
    }

    for file in NIRI_FILES {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        // Whether the doc comment above the current line says "Porcelain:".
        let mut porcelain_doc = false;
        let mut previous = "";
        for (n, line) in lines(&text) {
            let trimmed = line.trim_start();
            if trimmed.starts_with("///") {
                porcelain_doc |= trimmed.contains("Porcelain:");
            } else {
                if porcelain_doc && !allowed(line, previous) {
                    if let Some(why) = design_constant(code(line)) {
                        found.push(format!("{file}:{}: {why}: {}", n + 1, line.trim()));
                    }
                }
                porcelain_doc = false;
            }
            // Porcelain's curves anywhere: the glide is a token.
            if !allowed(line, previous) && !trimmed.starts_with("//") {
                if let Some(why @ "a curve of its own") = design_value(code(line)) {
                    found.push(format!("{file}:{}: {why}: {}", n + 1, line.trim()));
                }
            }
            previous = line;
        }
    }

    assert!(
        found.is_empty(),
        "Design values written into Porcelain's code; take them from \
         niri_config::porcelain::theme (the design tokens) instead, or mark a number that \
         isn't design with `// {MARKER}`:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_check_catches_design_values() {
    let constant = Some("a size or amount of its own");
    assert_eq!(design_value("pub const HEIGHT: f64 = 36.;"), constant);
    assert_eq!(
        design_value("const FADE_MS: u32 = 150;"),
        Some("a time of its own")
    );
    assert_eq!(
        design_value("pub const MAX: usize = 9;"),
        Some("a count or size of its own")
    );
    assert_eq!(
        design_value("text: Color::new_unpremul(1., 1., 1., 0.85),"),
        Some("a color of its own")
    );
    assert_eq!(
        design_value("curve: Curve::CubicBezier(0.22, 1., 0.36, 1.),"),
        Some("a curve of its own")
    );
    assert_eq!(
        design_value("Duration::from_millis(250)"),
        Some("a duration of its own")
    );
    assert_eq!(
        design_value("const FONT: &str = \"Red Hat Display 15px\";"),
        Some("a font size of its own")
    );
    assert_eq!(design_value("let c = 0x35577F;"), Some("a hex color"));
    assert_eq!(
        design_value("pub const HEIGHT: f64 = title_bar::HEIGHT;"),
        None
    );
    assert_eq!(
        design_value("Curve::CubicBezier(c.x1, c.y1, c.x2, c.y2)"),
        None
    );
    assert_eq!(design_value("Duration::from_millis(u64::from(ms))"), None);
}

#[test]
fn niri_reads_the_design_tokens_config() {
    let config = niri_config::Config::parse_mem(niri_config::porcelain::theme::NIRI_KDL).unwrap();
    let gap = niri_config::porcelain::theme::space::WINDOW_GAP;
    assert_eq!(config.layout.gaps, gap);
}
