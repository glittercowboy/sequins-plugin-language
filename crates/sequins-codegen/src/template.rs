// template.rs — file templates for the generated Cargo project.
//
// Produces the supporting files needed around the main plugin .rs source:
//   - Cargo.toml (workspace with xtask, cdylib, nih_plug git dep)
//   - bundler.toml (maps crate name to VST3 bundle display name)
//   - xtask/src/main.rs (nih-plug xtask entry point)
//   - xtask/Cargo.toml (xtask crate depending on nih_plug_xtask)
//
// nih-plug git revision: pinned to a known-good master commit.
// Update intentionally; track in Cargo.lock for reproducibility.
//
// All templates use indoc::formatdoc! so multi-line strings are left-aligned
// without leading indentation in the output.

use indoc::formatdoc;

/// Pinned nih-plug git revision — known-good master commit.
///
/// Updated intentionally. The generated Cargo.lock in the plugin project
/// provides full reproducibility. Never use a floating "master" ref.
const NIH_PLUG_REV: &str = "7ec69d0";

/// Generate the top-level Cargo.toml for the plugin Cargo workspace.
///
/// Includes:
///   - cdylib crate type (required for VST3 .dylib loading)
///   - xtask workspace member
///   - nih_plug git dependency pinned to a known-good rev
pub fn cargo_toml(crate_name: &str) -> String {
    formatdoc! {r#"
        [workspace]
        members = ["{crate_name}", "xtask"]
        resolver = "2"

        [package]
        name = "{crate_name}"
        version = "0.1.0"
        edition = "2021"

        [lib]
        crate-type = ["cdylib"]

        [dependencies]
        nih_plug = {{ git = "https://github.com/robbert-vdh/nih-plug.git", rev = "{rev}" }}
    "#,
        crate_name = crate_name,
        rev = NIH_PLUG_REV,
    }
}

/// Generate bundler.toml mapping the crate name to its VST3 bundle display name.
///
/// nih-plug's bundler reads this file to name the .vst3 bundle correctly.
/// The display name is shown in the DAW plugin list.
pub fn bundler_toml(crate_name: &str, display_name: &str) -> String {
    formatdoc! {r#"
        [package.metadata.bundler]
        name = "{display_name}"
        plugin_id = "{crate_name}"
    "#,
        display_name = display_name,
        crate_name = crate_name,
    }
}

/// Generate the xtask entry point source (xtask/src/main.rs).
///
/// Delegates entirely to nih_plug_xtask::main() which handles
/// the `cargo xtask bundle` subcommand for VST3 bundling.
pub fn xtask_main_rs() -> String {
    formatdoc! {r#"
        fn main() {{
            nih_plug_xtask::main()
        }}
    "#}
}

/// Generate the xtask crate's own Cargo.toml.
///
/// The `_workspace_root` parameter is reserved for future use when the xtask
/// needs to reference the workspace root path. Currently unused since nih_plug_xtask
/// is fetched directly from the nih-plug git repository.
pub fn xtask_cargo_toml(_workspace_root: &str) -> String {
    formatdoc! {r#"
        [package]
        name = "xtask"
        version = "0.1.0"
        edition = "2021"

        [dependencies]
        nih_plug_xtask = {{ git = "https://github.com/robbert-vdh/nih-plug.git", rev = "{rev}" }}
    "#,
        rev = NIH_PLUG_REV,
    }
}
