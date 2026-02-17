// template.rs — file templates for the generated Cargo project.
//
// Produces the supporting files needed around the main plugin .rs source:
//   - Cargo.toml (workspace with xtask, cdylib, nih_plug git dep)
//   - bundler.toml (maps crate name to VST3 bundle display name)
//   - xtask/src/main.rs (nih-plug xtask entry point)
//   - xtask/Cargo.toml (xtask crate depending on nih_plug_xtask)
//
// All templates use indoc::formatdoc! so multi-line strings are left-aligned
// without leading indentation in the output.

/// Generate the top-level Cargo.toml for the plugin Cargo workspace.
///
/// Includes:
///   - cdylib crate type (required for VST3 .dylib loading)
///   - xtask workspace member
///   - nih_plug git dependency pinned to a known-good rev
pub fn cargo_toml(_crate_name: &str) -> String {
    todo!()
}

/// Generate bundler.toml mapping the crate name to its VST3 bundle display name.
///
/// nih-plug's bundler reads this file to name the .vst3 bundle correctly.
/// The display name is shown in the DAW plugin list.
pub fn bundler_toml(_crate_name: &str, _display_name: &str) -> String {
    todo!()
}

/// Generate the xtask entry point source (xtask/src/main.rs).
///
/// Delegates entirely to nih_plug_xtask::main() which handles
/// the `cargo xtask bundle` subcommand.
pub fn xtask_main_rs() -> String {
    todo!()
}

/// Generate the xtask crate's own Cargo.toml.
///
/// Depends on nih_plug_xtask from the same nih-plug git repo.
pub fn xtask_cargo_toml(_workspace_root: &str) -> String {
    todo!()
}
