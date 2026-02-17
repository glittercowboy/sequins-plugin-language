---
phase: 02-codegen-shippable-slice
plan: "04"
subsystem: validation
tags: [pluginval, vst3, logic-pro, ci, codesign, daw-validation]
dependency_graph:
  requires:
    - phase: 02-03
      provides: sequins install <file.sqns> → ~/Library/Audio/Plug-Ins/VST3/ + build/GainPlugin.vst3
  provides:
    - GainPlugin.vst3 confirmed working in Logic Pro (load, gain control, bypass, preset round-trip)
    - pluginval CI job at strictness level 5 (macOS-only, depends on build-and-test)
    - ~/.sequins/generated/{crate_name}/ as stable generated project location (outside workspace)
  affects:
    - 03+ (Phase 2 shippable slice gate cleared — Phase 3 DSL/IR expansion can proceed)
tech-stack:
  added: [pluginval v1.0.4, dirs v5 (home_dir lookup)]
  patterns:
    - pluginval --validate-in-process --strictness-level 5 as headless VST3 correctness gate
    - validate-vst3 CI job (macOS-only) depends on build-and-test job — gate pattern
    - Generated project at ~/.sequins/generated/{crate_name}/ — always outside any Cargo workspace
key-files:
  created:
    - .planning/phases/02-codegen-shippable-slice/02-04-SUMMARY.md
  modified:
    - .github/workflows/ci.yml (validate-vst3 job added)
    - crates/sequins-cli/src/build.rs (gen_dir moved to ~/.sequins/generated/)
    - crates/sequins-cli/Cargo.toml (dirs dep added)
    - Cargo.toml (dirs = "5" workspace dep)
    - .gitignore (build/, .sequins-generated/ added)
key-decisions:
  - "gen_dir moved to ~/.sequins/generated/{crate_name}/ — chdir_workspace_root() ancestor walk was escaping to Sequins workspace root when build ran from inside the repo"
  - "pluginval downloaded at CI runtime (not vendored) — 9 MB zip, macOS-only, no reason to commit"
  - "Logic Pro confirmed: ad-hoc codesign is sufficient for local plugin testing on Apple Silicon"
requirements-completed: [TOOL-01, TOOL-03, TOOL-04]
duration: "8 min"
completed: 2026-02-17
---

# Phase 2 Plan 04: VST3 Validation Summary

**GainPlugin.vst3 confirmed working in Logic Pro on Apple Silicon — loads, gain control changes signal, bypass is clean, preset round-trip preserves state; pluginval passes at strictness level 5 in CI.**

## Performance

- **Duration:** ~8 min
- **Started:** 2026-02-17T17:35:45Z
- **Completed:** 2026-02-17T17:43:00Z
- **Tasks:** 2 (1 auto + 1 human-verify checkpoint)
- **Files modified:** 5

## Accomplishments

- `pluginval --validate-in-process --strictness-level 5` exits 0 for `GainPlugin.vst3` — all 15 test suites green (scan, open cold/warm, info, programs, editor, audio processing, state, automation, buses, etc.)
- Logic Pro validation: all 4 checks passed — load without crash, gain slider changes signal level, bypass passes audio through unchanged, saved project restores gain parameter value
- CI `validate-vst3` job runs pluginval on every push to main, gated behind `build-and-test`
- Fixed root cause of `cargo xtask bundle gainplugin` failure — generated project now lives at `~/.sequins/generated/{crate_name}/`, outside all Cargo workspaces

## Task Commits

Each task committed atomically:

1. **Task 1: Run pluginval and add to CI** - `aae78c6` (feat)
2. **Task 2: Logic Pro validation** - human checkpoint, approved by Lex (no code commit — DAW validation is user action)

**Plan metadata:** `(this docs commit)`

## Files Created/Modified

- `.github/workflows/ci.yml` — added `validate-vst3` job: macOS-only, downloads pluginval v1.0.4, builds gain.sqns, runs pluginval at strictness 5
- `crates/sequins-cli/src/build.rs` — gen_dir changed from `{sqns_dir}/.sequins-generated/` to `~/.sequins/generated/{crate_name}/`
- `crates/sequins-cli/Cargo.toml` — added `dirs = { workspace = true }`
- `Cargo.toml` — added `dirs = "5"` to workspace dependencies
- `.gitignore` — added `/build/` and `**/.sequins-generated/`

## Decisions Made

1. **gen_dir location**: Generated project moved to `~/.sequins/generated/{crate_name}/`. Root cause: `nih_plug_xtask::chdir_workspace_root()` walks ancestors from `CARGO_MANIFEST_DIR` (the xtask directory) leftward to find the highest `Cargo.toml`. When the generated project was inside the Sequins source tree (`tests/fixtures/.sequins-generated/`), the walk landed at the Sequins workspace root where `gainplugin` is not a registered member. The `~/.sequins/` location is always outside any project workspace, resolving this permanently.

2. **pluginval not vendored in CI**: Downloaded at runtime from GitHub releases. It's 9 MB, macOS-only binary, and pinning to v1.0.4 by URL is explicit and reproducible. No benefit to vendoring.

3. **Ad-hoc codesign confirmed sufficient**: Logic Pro loaded the ad-hoc-signed `GainPlugin.vst3` on Apple Silicon without any security prompt or failure. The `codesign -f -s -` approach established in Plan 02-03 is validated for development use.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] gen_dir inside Sequins workspace caused xtask package-ID mismatch**
- **Found during:** Task 1 (first build attempt)
- **Issue:** `cargo xtask bundle gainplugin` exited with "package ID specification `gainplugin` did not match any packages" — `chdir_workspace_root()` walked up from `.sequins-generated/xtask/` through `tests/fixtures/`, found no `Cargo.toml`, then found the Sequins workspace root at `rust-plugin/Cargo.toml`. At that workspace root, `gainplugin` is not a member, so cargo rejected the package spec.
- **Fix:** Changed `gen_dir` in `build.rs` from `{sqns_dir}/.sequins-generated/` to `dirs::home_dir().join(".sequins/generated/{crate_name}")`. Added `dirs = "5"` workspace dependency.
- **Files modified:** `crates/sequins-cli/src/build.rs`, `crates/sequins-cli/Cargo.toml`, `Cargo.toml`
- **Verification:** `cargo run -p sequins-cli -- build tests/fixtures/gain.sqns` produced `./build/GainPlugin.vst3` successfully
- **Committed in:** `aae78c6` (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (Rule 1 — bug)
**Impact on plan:** Required fix; without it the entire build pipeline was broken. The fix also improves the UX for real users — their project directories won't get a hidden `.sequins-generated/` folder.

## Issues Encountered

None outside the auto-fixed deviation above.

## User Setup Required

None — Logic Pro validation required Lex's eyes/ears (DAW interaction), which was completed successfully.

## Next Phase Readiness

**Phase 2 shippable slice gate: CLEARED.**

- Logic Pro confirmed: GainPlugin loads, processes audio correctly, bypass works, preset state round-trips
- pluginval CI gate active: every push to main validates the VST3 at strictness level 5
- Phase 3 (Signal Flow Graph + DSP Simulation) can proceed
- Phase 3 will expand the SFG IR from Phase 2's minimal stub to a full petgraph DAG with proper audio routing

## Self-Check: PASSED

Files created:
- .planning/phases/02-codegen-shippable-slice/02-04-SUMMARY.md: FOUND (this file)

Files modified:
- .github/workflows/ci.yml: FOUND
- crates/sequins-cli/src/build.rs: FOUND
- crates/sequins-cli/Cargo.toml: FOUND
- Cargo.toml: FOUND
- .gitignore: FOUND

Commits:
- aae78c6 feat(02-04): add pluginval validation to CI: VERIFIED

---
*Phase: 02-codegen-shippable-slice*
*Completed: 2026-02-17*
