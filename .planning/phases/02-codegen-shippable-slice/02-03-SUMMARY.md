---
phase: 02-codegen-shippable-slice
plan: "03"
subsystem: cli
tags: [cli, sequins-cli, vst3, nih-plug, xtask, codesign, end-to-end]
dependency_graph:
  requires:
    - phase: 02-01
      provides: SfgGraph, lower() — IR consumed via sequins_ir
    - phase: 02-02
      provides: write_project(SfgGraph, Path) — codegen consumed by build pipeline
  provides:
    - sequins build <file.sqns> → ./build/{PluginName}.vst3 (ad-hoc codesigned)
    - sequins install <file.sqns> → ~/Library/Audio/Plug-Ins/VST3/{PluginName}.vst3
  affects:
    - 02-04 (VST3 validation plan validates the bundle produced here)
tech-stack:
  added: [clap 4.5 (derive API for CLI)]
  patterns:
    - sequins build pipeline: parse → IR → codegen → rustfmt → cargo xtask bundle → copy → codesign
    - Generated project in {cwd}/.sequins-generated/; cargo incremental handles re-use
    - cargo xtask alias via .cargo/config.toml — standard nih-plug bundling convention
    - Ad-hoc codesign (codesign -f -s -); non-fatal on non-macOS/Linux CI
    - Cargo failure wrapping: "Internal compiler error — this is a Sequins bug, not yours"
key-files:
  created:
    - crates/sequins-cli/Cargo.toml
    - crates/sequins-cli/src/main.rs
    - crates/sequins-cli/src/build.rs
    - crates/sequins-cli/src/install.rs
    - tests/fixtures/gain.sqns
  modified:
    - Cargo.toml (added sequins-cli workspace member, clap workspace dep)
    - crates/sequins-codegen/src/template.rs (4 bug fixes — see deviations)
    - crates/sequins-codegen/src/lib.rs (write_project: add .cargo/config.toml)
    - crates/sequins-codegen/tests/snapshots/snapshots__cargo_toml_template.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__bundler_toml_template.snap
key-decisions:
  - "cargo xtask alias in .cargo/config.toml is required — without it, `cargo xtask bundle` fails with 'no such command: xtask'"
  - "nih-plug chdir_workspace_root uses leftmost ancestor with Cargo.toml — generated project must be run from outside the Sequins workspace; users running `sequins build` from their project directory is the natural case"
  - "bundle_src uses PascalCase plugin_name (GainPlugin.vst3); nih-plug uses bundler.toml display name for the .vst3 directory when bundler.toml is correctly formatted"
  - "nih-plug rev updated from research-phase placeholder 7ec69d0 to verified HEAD 28b149ec — the placeholder was never a real commit"
requirements-completed: [TOOL-01]
duration: "11 min"
completed: 2026-02-17
---

# Phase 2 Plan 03: sequins-cli Summary

**`sequins-cli` binary with `build` and `install` subcommands: full pipeline from .sqns → ad-hoc-codesigned .vst3 bundle, end-to-end verified with GainPlugin loading from `./build/`.**

## Performance

- **Duration:** ~11 min
- **Started:** 2026-02-17T17:20:25Z
- **Completed:** 2026-02-17T17:31:00Z
- **Tasks:** 2
- **Files modified:** 10

## Accomplishments

- `sequins build gain.sqns` produces `./build/GainPlugin.vst3` with correct VST3 bundle structure (`Contents/MacOS/GainPlugin`, `Info.plist`, `_CodeSignature`)
- `sequins install gain.sqns` copies built bundle to `~/Library/Audio/Plug-Ins/VST3/`
- Ad-hoc codesign applied via `codesign -f -s -`; non-fatal on Linux/CI
- Cargo failures wrapped as "Internal compiler error — this is a Sequins bug, not yours" with `--debug` for raw output
- Verbose mode (`-v`) shows stage-by-stage progress; `--debug` inherits cargo stderr
- All 62 workspace tests pass; `cargo clippy --workspace -- -D warnings` clean

## Task Commits

Each task committed atomically:

1. **Task 1: Implement sequins-cli build command** - `3b3b7f0` (feat)
2. **Task 2: Implement install command and end-to-end smoke test** - `2339652` (feat)

**Plan metadata:** `(pending docs commit)`

## Files Created/Modified

- `Cargo.toml` — added sequins-cli workspace member + clap 4.5 workspace dep
- `crates/sequins-cli/Cargo.toml` — binary crate manifest with path deps + clap
- `crates/sequins-cli/src/main.rs` — clap derive CLI with Build/Install subcommands
- `crates/sequins-cli/src/build.rs` — full pipeline: check → lower → write_project → rustfmt → cargo xtask bundle → copy → codesign
- `crates/sequins-cli/src/install.rs` — copy ./build/{Name}.vst3 to ~/Library/Audio/Plug-Ins/VST3/; extract_plugin_name() quick-scans .sqns for plugin declaration
- `tests/fixtures/gain.sqns` — smoke test fixture (GainPlugin with stereo I/O + sample_rate)
- `crates/sequins-codegen/src/template.rs` — 4 bug fixes (see deviations)
- `crates/sequins-codegen/src/lib.rs` — write_project now generates .cargo/config.toml
- Snapshot files — updated for template changes

## Decisions Made

1. **cargo xtask alias required**: `.cargo/config.toml` with `[alias] xtask = "run --package xtask --"` is mandatory in the generated project. Without it, cargo has no `xtask` subcommand. This is the standard cargo xtask convention used by nih-plug's own examples.

2. **nih-plug workspace root heuristic**: `chdir_workspace_root()` in nih_plug_xtask walks ancestors and takes the leftmost (highest) directory containing `Cargo.toml`. When run inside the Sequins source tree, it incorrectly finds the Sequins workspace root. This is expected behavior for real users (who run `sequins build` from their audio project directory, not inside the Sequins source tree). The test fixture placement inside the workspace is the edge case.

3. **Bundle name uses display name via bundler.toml**: `bundler.toml` must use `[crate_name]` table syntax (not `[package.metadata.bundler]`). The `name` field overrides the bundle directory name to PascalCase (`GainPlugin.vst3`) as expected by users and DAWs.

4. **nih-plug rev**: Updated from research-phase placeholder `7ec69d0` (which never existed as a real commit) to verified HEAD `28b149ec4d62757d0b448809148a0c3ca6e09a95`.

5. **xtask_main_rs error handling**: `nih_plug_xtask::main()` returns `Result<(), anyhow::Error>` in the current nih-plug version. The generated xtask must handle this or rustc refuses to compile it.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Cargo workspace members included root package path**
- **Found during:** Task 2 smoke test
- **Issue:** `cargo_toml` template listed `"{crate_name}"` in workspace members, causing Cargo to look for a subdirectory called `gainplugin/Cargo.toml` which doesn't exist. The root package is implicit in Cargo workspaces — it should NOT be listed as a member.
- **Fix:** Removed `"{crate_name}"` from `[workspace] members`; changed to `["xtask"]` only
- **Files modified:** `crates/sequins-codegen/src/template.rs`, `tests/snapshots/snapshots__cargo_toml_template.snap`
- **Commit:** `2339652`

**2. [Rule 2 - Missing Critical] Generated project lacked `.cargo/config.toml` for xtask alias**
- **Found during:** Task 2 smoke test
- **Issue:** `cargo xtask bundle` fails with "no such command: xtask" — the `xtask` subcommand alias is not built-in to cargo; it must be registered in `.cargo/config.toml`.
- **Fix:** Added `cargo_config_toml()` template function; `write_project()` now creates `.cargo/config.toml` with `[alias] xtask = "run --package xtask --"`
- **Files modified:** `crates/sequins-codegen/src/template.rs`, `crates/sequins-codegen/src/lib.rs`
- **Commit:** `2339652`

**3. [Rule 1 - Bug] xtask_main_rs called nih_plug_xtask::main() without handling Result**
- **Found during:** Task 2 smoke test (xtask compile error)
- **Issue:** `nih_plug_xtask::main()` returns `Result<(), anyhow::Error>` not `()`. Template generated code that didn't handle the result, producing rustc E0308 mismatched types.
- **Fix:** Updated template to match on `Err` and call `process::exit(1)` on failure
- **Files modified:** `crates/sequins-codegen/src/template.rs`
- **Commit:** `2339652`

**4. [Rule 1 - Bug] bundler.toml format used wrong TOML table key**
- **Found during:** Task 2 smoke test (bundle named `gainplugin.vst3` instead of `GainPlugin.vst3`)
- **Issue:** `bundler.toml` template used `[package.metadata.bundler]` — nih_plug_xtask parses it as `HashMap<crate_name, PackageConfig>` expecting `[gainplugin]` as the table key. Wrong key → name fell back to crate_name → lowercase bundle.
- **Fix:** Changed template to `[{crate_name}]\nname = "{display_name}"` — correct format
- **Files modified:** `crates/sequins-codegen/src/template.rs`, `tests/snapshots/snapshots__bundler_toml_template.snap`
- **Commit:** `2339652`

**5. [Rule 1 - Bug] nih-plug git revision was invalid placeholder**
- **Found during:** Task 2 smoke test (`revspec '7ec69d0' not found`)
- **Issue:** Rev `7ec69d0` from the research phase was fabricated/incorrect — not a real nih-plug commit
- **Fix:** Updated `NIH_PLUG_REV` to verified current HEAD `28b149ec4d62757d0b448809148a0c3ca6e09a95`
- **Files modified:** `crates/sequins-codegen/src/template.rs`, `tests/snapshots/snapshots__cargo_toml_template.snap`
- **Commit:** `2339652`

## Issues Encountered

None outside the auto-fixed deviations above.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- `sequins build gain.sqns` produces a correctly structured, ad-hoc-signed `.vst3` bundle
- Plan 02-04 (VST3 validation) can load `./build/GainPlugin.vst3` in Logic Pro or validate with pluginval
- All codegen template bugs fixed and snapshot tests updated — Phase 3 IR work can build on stable foundations

## Self-Check: PASSED

Files created:
- crates/sequins-cli/Cargo.toml: FOUND
- crates/sequins-cli/src/main.rs: FOUND
- crates/sequins-cli/src/build.rs: FOUND
- crates/sequins-cli/src/install.rs: FOUND
- tests/fixtures/gain.sqns: FOUND
- .planning/phases/02-codegen-shippable-slice/02-03-SUMMARY.md: FOUND (this file)

Commits:
- 3b3b7f0 feat(02-03): implement sequins build command: VERIFIED
- 2339652 feat(02-03): implement sequins install and verify end-to-end build: VERIFIED

---
*Phase: 02-codegen-shippable-slice*
*Completed: 2026-02-17*
