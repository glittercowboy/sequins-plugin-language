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

/// Pinned nih-plug git revision — known-good commit from our fork.
///
/// Updated intentionally. The generated Cargo.lock in the plugin project
/// provides full reproducibility. Never use a floating "master" ref.
///
/// Fork: glittercowboy/nih-plug (based on upstream 28b149e)
/// Patch: fix VST3/CLAP state restore not notifying host to refresh param UI.
/// Without this, DAWs show stale default values after loading a project.
const NIH_PLUG_REV: &str = "fe4ad2b22e3f8486b456b61d600339041d1449ee";

/// Generate the top-level Cargo.toml for the plugin Cargo workspace.
///
/// Includes:
///   - cdylib crate type (required for VST3 .dylib loading)
///   - xtask workspace member
///   - nih_plug git dependency pinned to a known-good rev
///   - When `au` is true: clap-wrapper dependency with auv2 feature (FMT-02)
pub fn cargo_toml(crate_name: &str, au: bool) -> String {
    cargo_toml_with_features(crate_name, au, false, false)
}

/// Generate the top-level Cargo.toml with optional noise/raw_dsp features.
///
/// - `has_noise`: adds `rand = "0.9"` dependency for SmallRng noise generation
/// - `has_raw_dsp`: adds `assert_process_allocs` feature for RT-safety detection
pub fn cargo_toml_with_features(crate_name: &str, au: bool, has_noise: bool, has_raw_dsp: bool) -> String {
    // The plugin package lives at the workspace root, so it is implicitly included
    // as a workspace member — do NOT list it in [workspace] members. Listing the
    // root package as a member path causes Cargo to look for a subdirectory with
    // that name, which does not exist. Only non-root members (xtask) are listed.
    let au_dep = if au {
        "\nclap-wrapper = { version = \"0.2.1\", features = [\"auv2\"] }"
    } else {
        ""
    };
    let rand_dep = if has_noise {
        "\nrand = \"0.9\""
    } else {
        ""
    };
    let features_section = if has_raw_dsp {
        "\n[features]\nassert_process_allocs = [\"nih_plug/assert_process_allocs\"]\n"
    } else {
        ""
    };
    formatdoc! {r#"
        [workspace]
        members = ["xtask"]
        resolver = "2"

        [package]
        name = "{crate_name}"
        version = "0.1.0"
        edition = "2021"

        [lib]
        crate-type = ["cdylib"]

        [dependencies]
        nih_plug = {{ git = "https://github.com/glittercowboy/nih-plug.git", rev = "{rev}" }}{au_dep}{rand_dep}
        {features_section}
    "#,
        crate_name = crate_name,
        rev = NIH_PLUG_REV,
        au_dep = au_dep,
        rand_dep = rand_dep,
        features_section = features_section,
    }
}

/// Generate bundler.toml mapping the crate name to its VST3 bundle display name.
///
/// nih-plug's bundler reads this file to name the .vst3 bundle correctly.
/// The display name is shown in the DAW plugin list.
///
/// Format: nih_plug_xtask parses bundler.toml as `HashMap<crate_name, PackageConfig>`.
/// The table key MUST be the crate name (e.g., `[gainplugin]`), NOT `[package.metadata.bundler]`.
/// Setting `name` overrides the .vst3 bundle directory name (displayed in the DAW).
pub fn bundler_toml(crate_name: &str, display_name: &str) -> String {
    formatdoc! {r#"
        [{crate_name}]
        name = "{display_name}"
    "#,
        crate_name = crate_name,
        display_name = display_name,
    }
}

/// Generate the .cargo/config.toml for the generated plugin workspace.
///
/// Registers `cargo xtask` as an alias for `cargo run --package xtask --`.
/// Without this, `cargo xtask bundle` fails with "no such command: xtask".
/// This is the standard cargo xtask convention.
pub fn cargo_config_toml() -> String {
    formatdoc! {r#"
        [alias]
        xtask = "run --package xtask --"
    "#}
}

/// Generate the xtask entry point source (xtask/src/main.rs).
///
/// Delegates entirely to nih_plug_xtask::main() which handles
/// the `cargo xtask bundle` subcommand for VST3 bundling.
///
/// nih_plug_xtask::main() returns Result<(), anyhow::Error> — propagate
/// via std::process::exit on error so cargo receives a non-zero exit code.
pub fn xtask_main_rs() -> String {
    formatdoc! {r#"
        fn main() {{
            if let Err(err) = nih_plug_xtask::main() {{
                eprintln!("xtask error: {{err:#}}");
                std::process::exit(1);
            }}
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
        nih_plug_xtask = {{ git = "https://github.com/glittercowboy/nih-plug.git", rev = "{rev}" }}
    "#,
        rev = NIH_PLUG_REV,
    }
}
