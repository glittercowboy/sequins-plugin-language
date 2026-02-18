---
phase: 09-dsp-primitives-raw-dsp-rt-safety-au-latency
plan: 02
subsystem: build-pipeline
tags: [auv2, clap-wrapper, audio-unit, logic-pro, codegen, cli]

# Dependency graph
requires:
  - phase: 09-dsp-primitives-raw-dsp-rt-safety-au-latency
    provides: CLAP export (nih_export_clap!) which clap-wrapper wraps for AUv2
  - phase: 07-clap-format
    provides: CLAP build pipeline pattern used for AU bundle construction
provides:
  - "sequins build --au flag"
  - ".component bundle construction (Contents/Info.plist + Contents/MacOS/binary)"
  - "clap-wrapper = { version = \"0.2.1\", features = [\"auv2\"] } conditional dep"
  - "clap_wrapper::export_auv2!() conditional emission in lib.rs"
  - "ad-hoc codesign of .component bundle"
  - "auval SUCCEEDED for gainplugin (aufx/Gain/Seqn)"
affects: [future AU build automation, Logic Pro plugin distribution]

# Tech tracking
tech-stack:
  added:
    - "clap-wrapper 0.2.1 (added to generated plugin Cargo.toml when --au specified)"
  patterns:
    - "Conditional dependency injection: cargo_toml(crate_name, au: bool)"
    - "Conditional export macro: emit_plugin_au(graph, au: bool)"
    - "write_project_with_options() dispatch: write_project (au=false) + write_project_au (au=true)"
    - ".component bundle: Contents/Info.plist + Contents/MacOS/{binary} from release dylib"
    - "Info.plist subtype: first 4 chars of plugin name, right-padded to 4 chars"

key-files:
  created:
    - "crates/sequins-codegen/tests/snapshots/snapshots__cargo_toml_au_template.snap"
    - "crates/sequins-codegen/tests/snapshots/snapshots__emit_plugin_au.snap"
    - "tests/fixtures/latency_plugin.sqns"
  modified:
    - "crates/sequins-cli/src/main.rs — --au flag on Build subcommand"
    - "crates/sequins-cli/src/build.rs — Step 7b: AU bundle construction"
    - "crates/sequins-codegen/src/template.rs — cargo_toml(crate_name, au: bool)"
    - "crates/sequins-codegen/src/emit.rs — emit_plugin_au(graph, au: bool)"
    - "crates/sequins-codegen/src/lib.rs — write_project_au() + write_project_with_options()"
    - "crates/sequins-codegen/tests/snapshots.rs — AU snapshot tests"

key-decisions:
  - "clap-wrapper dep is conditional on --au flag — never added to default VST3/CLAP builds"
  - "export_auv2!() macro emission is conditional on --au — default builds unaffected"
  - "Info.plist subtype derived from first 4 chars of plugin name (padded to 4) — simple and deterministic"
  - "Bundle construction reads from target/release/lib{crate_name}.dylib — not from xtask bundled output"
  - "AU bundle named {PluginName}.component in build/ alongside .vst3 and .clap"
  - "auval -v aufx Gain Seqn: AU VALIDATION SUCCEEDED — spike confirmed before template automation"
  - "Missing 09-01 parser/IR/token changes committed in fix(09-01) commit — were omitted from prior session"

patterns-established:
  - "AU bundle Info.plist: type=aufx, manufacturer=Seqn, factoryFunction=GetPluginFactoryAUV2, sandboxSafe=true"
  - "clap_entry symbol (from nih_export_clap!) must precede export_auv2!() — CLAP is required for AUv2 wrapping"

requirements-completed: [FMT-02]

# Metrics
duration: 10min
completed: 2026-02-18
---

# Phase 9 Plan 02: AUv2 Build Pipeline Summary

**clap-wrapper-rs 0.2.1 AUv2 bundling via sequins build --au: auval SUCCEEDED, .component produced alongside .vst3 and .clap**

## Performance

- **Duration:** ~10 min
- **Started:** 2026-02-18T04:44:00Z
- **Completed:** 2026-02-18T04:49:19Z
- **Tasks:** 2 (Task 1 spike already validated; Task 2 full pipeline)
- **Files modified:** 9

## Accomplishments

- `sequins build --au` flag implemented end-to-end — CLI → codegen → bundle construction → codesign
- `.component` bundle produced with correct macOS AU structure (Contents/Info.plist + Contents/MacOS/{binary})
- auval validation passed: `AU VALIDATION SUCCEEDED` for `aufx Gain Seqn`
- clap-wrapper dependency is conditional — default VST3/CLAP builds are unaffected
- Snapshot tests verify AU Cargo.toml and AU lib.rs contracts

## Task Commits

1. **fix(09-01): missing parser/IR/token changes** - `ad59db9` (fix)
2. **feat(09-02): AUv2 build pipeline** - `52c11e9` (feat)

## Files Created/Modified

- `crates/sequins-cli/src/main.rs` — --au flag on Build subcommand, passes au to run_build
- `crates/sequins-cli/src/build.rs` — Step 7b: .component bundle construction, Info.plist generation, codesign
- `crates/sequins-codegen/src/template.rs` — cargo_toml(crate_name, au: bool) adds clap-wrapper when au=true
- `crates/sequins-codegen/src/emit.rs` — emit_plugin_au(graph, au) appends export_auv2!() when au=true
- `crates/sequins-codegen/src/lib.rs` — write_project_au() + write_project_with_options() dispatch
- `crates/sequins-codegen/tests/snapshots.rs` — AU snapshot tests (cargo_toml_au, emit_plugin_au)
- `crates/sequins-codegen/tests/snapshots/snapshots__cargo_toml_au_template.snap` — new
- `crates/sequins-codegen/tests/snapshots/snapshots__emit_plugin_au.snap` — new
- `tests/fixtures/latency_plugin.sqns` — TOOL-07 fixture

## Decisions Made

- Info.plist subtype is first 4 chars of plugin name (padded to 4 with spaces): "Gain" for GainPlugin. Simple and deterministic without hashing.
- Bundle binary at `Contents/MacOS/{PluginName}` (no lib prefix, no .dylib extension) per macOS bundle convention.
- AU bundle copy in build.rs reads directly from `target/release/lib{crate_name}.dylib` — the xtask bundler produces .vst3/.clap but not .component, so we construct it manually.
- write_project_with_options() is the internal dispatch; public API exposes write_project() (default) and write_project_au() (AU-enabled) for clean separation.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Missing 09-01 parser/IR changes not committed in prior session**
- **Found during:** Task 1 (discovered via `git status --short`)
- **Issue:** Token.rs, ast.rs, parser.rs, context.rs, graph.rs, node.rs, parser snapshots — all modified for 09-01 but not in the 09-01 commit (85ff36f). Working tree had TOOL-07 latency keyword and DSP-06 LFO parser changes uncommitted.
- **Fix:** Committed as `fix(09-01)` — separate commit to preserve atomic history
- **Files modified:** 10 files (token, ast, parser, context, graph, node, snapshots)
- **Verification:** cargo test --workspace passes; latency/LFO pipeline intact
- **Committed in:** `ad59db9`

**2. [Rule 1 - Bug] Test file calling cargo_toml() with 1 argument**
- **Found during:** Task 2 (tests failed to compile)
- **Issue:** `crates/sequins-codegen/tests/snapshots.rs:128` called `cargo_toml("gainplugin")` but signature changed to require `au: bool` second argument
- **Fix:** Updated call to `cargo_toml("gainplugin", false)` — non-AU default
- **Files modified:** crates/sequins-codegen/tests/snapshots.rs
- **Verification:** All 20+ codegen tests pass
- **Committed in:** `52c11e9` (Task 2 commit)

---

**Total deviations:** 2 auto-fixed (1 missing commit cleanup, 1 test compilation bug)
**Impact on plan:** Both auto-fixes necessary for correctness. No scope creep.

## Checkpoint Status

**PENDING HUMAN VERIFICATION:** The .component is installed at `~/Library/Audio/Plug-Ins/Components/GainPlugin.component`. auval PASSED. Logic Pro UI verification is pending.

Verification steps:
1. Open Logic Pro
2. Open Audio Unit manager (Logic Pro > Settings > Audio Units)
3. Look for "Sequins: GainPlugin" in the AU list
4. If found, add to a track and verify it loads without error

## Issues Encountered

The working tree contained uncommitted 09-01 changes that were missing from the prior session's commit. This was caught and resolved as a Rule 1 auto-fix before proceeding with 09-02 work.

## Next Phase Readiness

- FMT-02 complete — AUv2 pipeline ships alongside VST3 and CLAP
- Pending Logic Pro visual confirmation (checkpoint)
- Next: Phase 09-03 (DSP primitives: envelope follower, allpass, waveshaper, noise) or 09-04 (raw_dsp + RT-safety)

---
*Phase: 09-dsp-primitives-raw-dsp-rt-safety-au-latency*
*Completed: 2026-02-18*
