// sequins-cli/install.rs — Implements the `sequins install` command.
//
// Copies a built .vst3 bundle from ./build/ to ~/Library/Audio/Plug-Ins/VST3/.
// The plugin name is derived from the .sqns source file (quick parse for `plugin {Name}`).
//
// Design decisions:
//   - Requires an existing build — does not trigger a build if missing
//   - Recursive copy (directory bundle)
//   - Removes existing install at destination before copying

use std::fs;
use std::path::{Path, PathBuf};

use crate::build::copy_dir_all;

/// Install a built .vst3 bundle to ~/Library/Audio/Plug-Ins/VST3/.
///
/// Derives the plugin name from the .sqns source file (looks for `plugin {Name}`).
/// Requires `./build/{PluginName}.vst3` to exist — run `sequins build` first.
pub fn run_install(sqns_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // ------------------------------------------------------------------ //
    // Step 1: Derive plugin name from .sqns source                        //
    // ------------------------------------------------------------------ //
    // Quick parse — just need the plugin name without running the full pipeline.
    // Pattern: `plugin {PascalCaseName} {`
    let src = fs::read_to_string(sqns_path).map_err(|e| {
        format!("Cannot read '{}': {e}", sqns_path.display())
    })?;

    let plugin_name = extract_plugin_name(&src).ok_or_else(|| {
        format!(
            "Could not find plugin name in '{}'. Is this a valid .sqns file?",
            sqns_path.display()
        )
    })?;

    let bundle_name = format!("{plugin_name}.vst3");

    // ------------------------------------------------------------------ //
    // Step 2: Locate the built bundle                                      //
    // ------------------------------------------------------------------ //
    let bundle_src = PathBuf::from("build").join(&bundle_name);
    if !bundle_src.exists() {
        return Err(format!(
            "No build found at '{}'. Run `sequins build {}` first.",
            bundle_src.display(),
            sqns_path.display()
        )
        .into());
    }

    // ------------------------------------------------------------------ //
    // Step 3: Copy to ~/Library/Audio/Plug-Ins/VST3/                      //
    // ------------------------------------------------------------------ //
    let home = std::env::var("HOME")
        .map_err(|_| "HOME environment variable not set — cannot locate VST3 directory")?;
    let vst3_dir = PathBuf::from(home)
        .join("Library")
        .join("Audio")
        .join("Plug-Ins")
        .join("VST3");

    fs::create_dir_all(&vst3_dir)?;

    let bundle_dst = vst3_dir.join(&bundle_name);

    // Remove existing install before copying.
    if bundle_dst.exists() {
        fs::remove_dir_all(&bundle_dst)?;
    }

    copy_dir_all(&bundle_src, &bundle_dst)?;

    // Friendly display path uses ~/ instead of the full expanded home.
    println!("✓ Installed {bundle_name} to ~/Library/Audio/Plug-Ins/VST3/");

    Ok(())
}

/// Extract the plugin name from .sqns source text.
///
/// Looks for the pattern `plugin <PascalCaseName>` and returns the name.
/// Returns None if no plugin declaration is found.
fn extract_plugin_name(src: &str) -> Option<String> {
    // Simple token scan: look for the keyword `plugin` followed by an identifier.
    // This avoids running the full lexer/parser pipeline for a quick install lookup.
    for line in src.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("plugin") {
            let name = rest.split_whitespace().next()?.trim_end_matches('{');
            let name = name.trim();
            if !name.is_empty() && name.chars().next()?.is_uppercase() {
                return Some(name.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_plugin_name_from_gain_plugin() {
        let src = "plugin GainPlugin {\n  input stereo\n  output stereo\n  sample_rate\n}";
        assert_eq!(extract_plugin_name(src), Some("GainPlugin".to_string()));
    }

    #[test]
    fn extracts_plugin_name_with_brace_on_same_line() {
        let src = "plugin MyPlugin { input stereo }";
        assert_eq!(extract_plugin_name(src), Some("MyPlugin".to_string()));
    }

    #[test]
    fn returns_none_when_no_plugin_keyword() {
        let src = "// no plugin here\n";
        assert_eq!(extract_plugin_name(src), None);
    }

    #[test]
    fn returns_none_for_lowercase_plugin_name() {
        // lowercase names are type errors, but extract_plugin_name returns None
        // rather than the invalid name — caller will handle the downstream error.
        let src = "plugin gain {\n}";
        assert_eq!(extract_plugin_name(src), None);
    }
}
