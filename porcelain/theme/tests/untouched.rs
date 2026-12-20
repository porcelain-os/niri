//! This crate is generated from Porcelain's design tokens and copied into the repositories that
//! build with it. Its files must stay exactly as generated: change a value in the design
//! repository's `tokens.toml` and sync, never here. `MANIFEST` holds each file's fingerprint.

use std::path::Path;

/// FNV-1a, 64 bits: enough to notice an edit.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
fn generated_files_are_untouched() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(dir.join("MANIFEST")).expect("MANIFEST is missing");
    let mut edited = Vec::new();
    for line in manifest
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let (expected, path) = line
            .split_once("  ")
            .expect("MANIFEST lines are `hash  path`");
        let bytes = std::fs::read(dir.join(path)).unwrap_or_default();
        if format!("{:016x}", fingerprint(&bytes)) != expected {
            edited.push(path);
        }
    }
    assert!(
        edited.is_empty(),
        "edited by hand: {}. These files are generated from Porcelain's design tokens: change \
         tokens.toml in the design repository and sync instead.",
        edited.join(", ")
    );
}
