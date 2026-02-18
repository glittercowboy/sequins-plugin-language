// sequins-cli/build.rs — Implements the `sequins build` command.
//
// Pipeline:
//   1. Read .sqns source file
//   2. Parse + type-check (sequins_types::check)
//   3. If errors: render diagnostics to stderr, exit
//   4. Lower to SFG IR (sequins_ir::lower)
//   5. Write generated Cargo project (sequins_codegen::write_project)
//   6. rustfmt the generated lib.rs (format before cargo sees it)
//   7. cargo xtask bundle --release (builds .vst3)
//   8. Copy bundle to ./build/{PluginName}.vst3
//   9. Ad-hoc codesign the .vst3 directory
//  10. Print success: `✓ Built {PluginName}.vst3 ({elapsed:.1}s)`

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use sequins_diagnostics::render_text;
use sequins_types::check;

/// Build a .sqns plugin source file into a .vst3 bundle.
///
/// # Arguments
/// - `sqns_path` — path to the .sqns source file
/// - `verbose`   — emit stage-by-stage progress lines to stderr
/// - `debug`     — inherit cargo stdout/stderr instead of capturing
/// - `au`        — also build an AUv2 .component bundle (macOS only, FMT-02)
///
/// On success: prints `✓ Built {PluginName}.vst3 ({elapsed:.1}s)` to stdout.
/// On failure: prints Sequins-level error to stderr and returns Err.
pub fn run_build(
    sqns_path: &Path,
    verbose: bool,
    debug: bool,
    au: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();

    // ------------------------------------------------------------------ //
    // Step 1: Read source file                                            //
    // ------------------------------------------------------------------ //
    let filename = sqns_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.sqns");

    if verbose {
        eprintln!("[sequins] Reading {filename}");
    }

    let src = fs::read_to_string(sqns_path).map_err(|e| {
        format!("Cannot read '{}': {e}", sqns_path.display())
    })?;

    // ------------------------------------------------------------------ //
    // Step 2: Parse + type-check                                          //
    // ------------------------------------------------------------------ //
    if verbose {
        eprintln!("[sequins] Parsing and type-checking...");
    }

    let (typed_opt, bag) = check(&src, filename);

    if bag.has_errors() {
        // Render user-facing diagnostics to stderr (Sequins-level only).
        let rendered = render_text(&bag, &src, filename)?;
        eprint!("{rendered}");
        return Err("Sequins compilation failed".into());
    }

    // If no errors, typed_opt is always Some. Unwrap is safe.
    let typed = typed_opt.expect("check() returned no TypedAst despite no errors");

    // ------------------------------------------------------------------ //
    // Step 3: Lower to SFG IR                                             //
    // ------------------------------------------------------------------ //
    if verbose {
        eprintln!("[sequins] Lowering to IR...");
    }

    // graph must be mutable: validate_dc_blocker() may insert DcBlocker nodes.
    let mut graph = sequins_ir::lower(&typed, filename);
    let plugin_name = graph.plugin_name().to_string();
    let crate_name = graph.crate_name().to_string();

    // ------------------------------------------------------------------ //
    // Step 3b: Graph validation                                           //
    // ------------------------------------------------------------------ //
    // Pipeline (in order):
    //   1. graph_validate()          — cycle detection (E0500)
    //   2. validate_signal_types()   — TYPE-02: control → audio output (E0420)
    //   3. validate_feedback_loops() — ROUTE-06: algebraic loop detection (E0321)
    //   4. validate_dc_blocker()     — COMP-01: auto-insert DcBlocker after feedback
    //                                  paths lacking one; emits W0001 warning
    //
    // Steps 1-3 are error-checks: abort on has_errors().
    // Step 4 is a warning pass: mutates graph, emits W0001, does NOT abort on warnings.
    // Invalid graphs must not reach codegen.
    if verbose {
        eprintln!("[sequins] Validating signal flow graph...");
    }

    let mut graph_bag = sequins_ir::graph_validate(&graph);
    sequins_ir::validate_signal_types(&graph, &mut graph_bag);
    sequins_ir::validate_feedback_loops(&graph, &mut graph_bag);

    if graph_bag.has_errors() {
        let rendered = render_text(&graph_bag, &src, filename)?;
        eprint!("{rendered}");
        return Err("Sequins compilation failed".into());
    }

    // COMP-01: auto-insert DC blockers. Mutates graph. Emits W0001 warnings.
    // Runs AFTER error checks — only mutate a structurally-valid graph.
    // Warnings do NOT abort the build (has_errors() returns false for warnings).
    sequins_ir::validate_dc_blocker(&mut graph, &mut graph_bag);

    // SAFE-01: Emit W0002 warning for every raw_dsp block.
    sequins_ir::validate_raw_dsp_warning(&graph, &mut graph_bag);

    // SAFE-02: RT-safety static analysis — E0600 for allocation patterns in raw_dsp.
    sequins_ir::validate_raw_dsp_rt_safety(&graph, &mut graph_bag);

    if graph_bag.has_errors() {
        let rendered = render_text(&graph_bag, &src, filename)?;
        eprint!("{rendered}");
        return Err("Sequins compilation failed".into());
    }

    if graph_bag.has_warnings() && verbose {
        let rendered = render_text(&graph_bag, &src, filename)?;
        eprint!("{rendered}");
    }

    // ------------------------------------------------------------------ //
    // Step 4: Write generated Cargo project                               //
    // ------------------------------------------------------------------ //
    // Generated project lives at ~/.sequins/generated/{crate_name}/ — NOT
    // relative to the .sqns file. Placing it outside every project workspace
    // prevents nih_plug_xtask::chdir_workspace_root() from walking up past
    // the generated project root and landing in the user's (or Sequins')
    // Cargo workspace, where `gainplugin` would not be a known package.
    // Cargo's incremental compilation still avoids unnecessary recompilation.
    let gen_dir: PathBuf = dirs::home_dir()
        .ok_or("Cannot determine home directory")?
        .join(".sequins")
        .join("generated")
        .join(&crate_name);

    if verbose {
        eprintln!("[sequins] Writing generated project to {}...", gen_dir.display());
    }

    sequins_codegen::write_project_au(&graph, &gen_dir, au)?;

    // ------------------------------------------------------------------ //
    // Step 5: rustfmt the generated lib.rs                                //
    // ------------------------------------------------------------------ //
    // Format before cargo sees it — prevents confusing rustc parse errors
    // in generated code. Silently ignore rustfmt failures (best-effort).
    let lib_rs = gen_dir.join("src").join("lib.rs");

    if verbose {
        eprintln!("[sequins] Formatting generated source...");
    }

    let _ = Command::new("rustfmt")
        .arg("--edition")
        .arg("2021")
        .arg(&lib_rs)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    // rustfmt failure is non-fatal — the code is syntactically valid; cargo will still build it.

    // ------------------------------------------------------------------ //
    // Step 6: cargo xtask bundle --release                                //
    // ------------------------------------------------------------------ //
    if verbose {
        eprintln!("[sequins] Running cargo xtask bundle...");
    }

    // stdout: verbose → inherit, else → null (no cargo noise in normal mode)
    // stderr: debug → inherit, else → piped (capture for error wrapping)
    let stdout_cfg = if verbose { Stdio::inherit() } else { Stdio::null() };
    let stderr_cfg = if debug { Stdio::inherit() } else { Stdio::piped() };

    let child = Command::new("cargo")
        .args(["xtask", "bundle", &crate_name, "--release"])
        .current_dir(&gen_dir)
        .stdout(stdout_cfg)
        .stderr(stderr_cfg)
        .spawn()
        .map_err(|e| format!("Failed to launch cargo: {e}"))?;

    let output = child.wait_with_output().map_err(|e| {
        format!("Failed to wait for cargo: {e}")
    })?;

    if !output.status.success() {
        eprintln!("Internal compiler error — this is a Sequins bug, not yours.");
        eprintln!("Run with --debug to see the raw cargo output.");
        if debug {
            // In debug mode stderr was inherited so already printed; nothing more to do.
        } else {
            // Captured stderr — print only when --debug wasn't supplied but user requested it
            // (we told them to use --debug, so nothing extra here in normal mode).
            let _ = output; // captured stderr stays silent in normal mode
        }
        return Err("cargo xtask bundle failed".into());
    }

    // ------------------------------------------------------------------ //
    // Step 7: Locate bundle and copy to ./build/                          //
    // ------------------------------------------------------------------ //
    // Bundle produced at: {gen_dir}/target/bundled/{PluginName}.vst3
    let bundle_name = format!("{plugin_name}.vst3");
    let bundle_src = gen_dir.join("target").join("bundled").join(&bundle_name);

    if !bundle_src.exists() {
        return Err(format!(
            "Expected bundle at '{}' but it was not found. This is a Sequins bug.",
            bundle_src.display()
        )
        .into());
    }

    // Copy to ./build/ relative to current working directory (not sqns_dir).
    let build_dir = PathBuf::from("build");
    fs::create_dir_all(&build_dir)?;

    let bundle_dst = build_dir.join(&bundle_name);

    // Remove existing bundle if present before copying.
    if bundle_dst.exists() {
        fs::remove_dir_all(&bundle_dst)?;
    }

    if verbose {
        eprintln!(
            "[sequins] Copying bundle to {}...",
            bundle_dst.display()
        );
    }

    copy_dir_all(&bundle_src, &bundle_dst)?;

    // Copy CLAP bundle if it exists (generated when nih_export_clap! is present).
    // CLAP bundles on macOS are directories (like .vst3); on Linux they are .so files.
    // copy_dir_all handles directories; fs::copy handles flat files.
    let clap_bundle_name = format!("{plugin_name}.clap");
    let clap_bundle_src = gen_dir.join("target").join("bundled").join(&clap_bundle_name);
    if clap_bundle_src.exists() {
        let clap_bundle_dst = build_dir.join(&clap_bundle_name);
        if clap_bundle_dst.exists() {
            if clap_bundle_dst.is_dir() {
                fs::remove_dir_all(&clap_bundle_dst)?;
            } else {
                fs::remove_file(&clap_bundle_dst)?;
            }
        }
        if verbose {
            eprintln!("[sequins] Copying CLAP bundle to {}...", clap_bundle_dst.display());
        }
        if clap_bundle_src.is_dir() {
            copy_dir_all(&clap_bundle_src, &clap_bundle_dst)?;
        } else {
            fs::copy(&clap_bundle_src, &clap_bundle_dst)?;
        }
    }

    // ------------------------------------------------------------------ //
    // Step 7b: AU bundle construction (--au only, FMT-02)                 //
    // ------------------------------------------------------------------ //
    // Constructs {PluginName}.component/Contents/{Info.plist,MacOS/{binary}}
    // from the compiled dylib. Requires clap-wrapper AUv2 export in the binary.
    let au_bundle_name = format!("{plugin_name}.component");
    if au {
        if verbose {
            eprintln!("[sequins] Constructing AU component bundle...");
        }

        let au_bundle_dst = build_dir.join(&au_bundle_name);
        if au_bundle_dst.exists() {
            fs::remove_dir_all(&au_bundle_dst)?;
        }

        let au_contents = au_bundle_dst.join("Contents");
        let au_macos = au_contents.join("MacOS");
        let au_resources = au_contents.join("Resources");
        fs::create_dir_all(&au_macos)?;
        fs::create_dir_all(&au_resources)?;

        // Copy dylib as the bundle executable (strip lib prefix and .dylib extension).
        let dylib_name = format!("lib{crate_name}.dylib");
        let dylib_src = gen_dir.join("target").join("release").join(&dylib_name);
        if !dylib_src.exists() {
            return Err(format!(
                "Expected dylib at '{}' but not found. Ensure cargo build --release succeeded.",
                dylib_src.display()
            ).into());
        }
        fs::copy(&dylib_src, au_macos.join(&plugin_name))?;

        // Generate Info.plist with AudioComponents dict.
        // subtype: first 4 chars of plugin name, right-padded with spaces.
        let subtype: String = {
            let chars: Vec<char> = plugin_name.chars().take(4).collect();
            let mut s = String::with_capacity(4);
            for c in &chars { s.push(*c); }
            while s.len() < 4 { s.push(' '); }
            s
        };
        let info_plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>English</string>
    <key>CFBundleExecutable</key>
    <string>{plugin_name}</string>
    <key>CFBundleIdentifier</key>
    <string>com.sequins.{crate_name}.audiounit</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>{plugin_name}</string>
    <key>CFBundlePackageType</key>
    <string>BNDL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0.0</string>
    <key>CFBundleVersion</key>
    <string>1.0.0</string>
    <key>AudioComponents</key>
    <array>
        <dict>
            <key>name</key>
            <string>Sequins: {plugin_name}</string>
            <key>description</key>
            <string>{plugin_name} Audio Unit</string>
            <key>manufacturer</key>
            <string>Seqn</string>
            <key>type</key>
            <string>aufx</string>
            <key>subtype</key>
            <string>{subtype}</string>
            <key>version</key>
            <integer>65536</integer>
            <key>factoryFunction</key>
            <string>GetPluginFactoryAUV2</string>
            <key>sandboxSafe</key>
            <true/>
        </dict>
    </array>
</dict>
</plist>"#,
            plugin_name = plugin_name,
            crate_name = crate_name,
            subtype = subtype,
        );
        fs::write(au_contents.join("Info.plist"), info_plist)?;

        // Ad-hoc codesign the .component bundle.
        let _ = Command::new("codesign")
            .args(["-f", "-s", "-"])
            .arg(&au_bundle_dst)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        if verbose {
            eprintln!("[sequins] AU bundle: {}", au_bundle_dst.display());
        }
    }

    // ------------------------------------------------------------------ //
    // Step 8: Ad-hoc codesign                                             //
    // ------------------------------------------------------------------ //
    // `codesign -f -s -` applies an ad-hoc signature to the .vst3 directory.
    // Ad-hoc signing satisfies macOS Gatekeeper for local testing in Logic Pro.
    // We warn but do not abort on failure — codesign is not available on Linux CI.
    if verbose {
        eprintln!("[sequins] Applying ad-hoc codesign...");
    }

    let codesign_status = Command::new("codesign")
        .args(["-f", "-s", "-"])
        .arg(&bundle_dst)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    match codesign_status {
        Ok(s) if !s.success() => {
            eprintln!(
                "warning: codesign returned non-zero exit code. The .vst3 bundle may not load in Logic Pro on Apple Silicon."
            );
        }
        Err(_) => {
            // codesign not available (Linux CI, non-macOS). Non-fatal.
            if verbose {
                eprintln!("[sequins] codesign not available — skipping (non-macOS?)");
            }
        }
        Ok(_) => {}
    }

    // Also codesign the CLAP bundle if present.
    let clap_bundle_dst = build_dir.join(&clap_bundle_name);
    if clap_bundle_dst.exists() {
        let _ = Command::new("codesign")
            .args(["-f", "-s", "-"])
            .arg(&clap_bundle_dst)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    // ------------------------------------------------------------------ //
    // Step 9: Success                                                      //
    // ------------------------------------------------------------------ //
    let elapsed = start.elapsed().as_secs_f64();
    let clap_bundle_dst = build_dir.join(&clap_bundle_name);
    let au_bundle_dst = build_dir.join(&au_bundle_name);
    let has_clap = clap_bundle_dst.exists();
    let has_au = au && au_bundle_dst.exists();
    match (has_clap, has_au) {
        (true, true) => println!("✓ Built {bundle_name} + {clap_bundle_name} + {au_bundle_name} ({elapsed:.1}s)"),
        (true, false) => println!("✓ Built {bundle_name} + {clap_bundle_name} ({elapsed:.1}s)"),
        (false, true) => println!("✓ Built {bundle_name} + {au_bundle_name} ({elapsed:.1}s)"),
        (false, false) => println!("✓ Built {bundle_name} ({elapsed:.1}s)"),
    }

    Ok(())
}

/// Recursively copy a directory tree from `src` to `dst`.
///
/// Creates `dst` if it does not exist. Overwrites files at `dst` if present.
/// The caller is responsible for removing `dst` first if a clean copy is required.
pub fn copy_dir_all(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &dst_path)?;
        } else {
            fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}
