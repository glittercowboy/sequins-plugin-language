---
phase: 07-parallel-routing-and-signal-math
plan: 01
subsystem: codegen
tags: [nih-plug, clap, vst3, codegen, plugin-format]

# Dependency graph
requires:
  - phase: 06-ir-foundation-codegen-refactor
    provides: named-bus codegen model (n{pos}_out_l/r) enabling multiple node instances

provides:
  - "plugin_clap_id() function returning com.sequins.{crate_name} — permanent, deterministic"
  - "impl ClapPlugin + nih_export_clap!() in both Phase 3 and Phase 4 codegen paths"
  - "build.rs copies both .vst3 and .clap bundles from target/bundled/ to ./build/"
  - "QUAL-01 snapshots updated to new baseline reflecting CLAP emission"

affects: [07-02, 07-03, 07-04, 09-au-wrapping]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "CLAP_ID = com.sequins.{crate_name} — reverse domain, lowercase, permanent once shipped"
    - "Both plugin format exports follow same pattern: nih_export_vst3!() then nih_export_clap!()"
    - "CLAP bundle copy in build.rs handles both directory (macOS) and file (Linux) formats"

key-files:
  created: []
  modified:
    - crates/sequins-codegen/src/class_id.rs
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-cli/src/build.rs
    - crates/sequins-codegen/tests/snapshots/snapshots__qual01_gain_fixture.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__qual01_osc_adsr_fixture.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_gain_plugin.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_plugin_phase4_freq.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__two_filters_no_collision.snap
    - crates/sequins-ir/src/lower.rs
    - crates/sequins-parser/src/ast.rs

key-decisions:
  - "CLAP_ID format is com.sequins.{plugin_name.to_lowercase()} — permanent per FMT-03"
  - "CLAP emission added after VST3 in both Phase 3 and Phase 4 codegen paths — same pattern, no special-casing"
  - "build.rs uses is_dir() guard for CLAP copy — .clap is a directory on macOS, file on Linux"
  - "CLAP codesign is best-effort (like VST3) — missing codesign not fatal on Linux CI"

patterns-established:
  - "Format exports: impl Vst3Plugin + nih_export_vst3!() THEN impl ClapPlugin + nih_export_clap!()"
  - "CLAP_ID GENERATED comment: marks it as permanent, warns against post-ship changes"

requirements-completed: [FMT-01, FMT-03]

# Metrics
duration: 7min
completed: 2026-02-18
---

# Phase 7 Plan 01: CLAP Format Output Summary

**impl ClapPlugin + nih_export_clap!() added to both codegen paths; build.rs copies .clap alongside .vst3; CLAP_ID is com.sequins.{name} permanent per FMT-03**

## Performance

- **Duration:** 7 min
- **Started:** 2026-02-18T00:44:38Z
- **Completed:** 2026-02-18T00:51:38Z
- **Tasks:** 2
- **Files modified:** 10

## Accomplishments
- Both Phase 3 (gain-only) and Phase 4 (process block) codegen paths now emit `impl ClapPlugin` and `nih_export_clap!()` in generated source
- `plugin_clap_id()` in class_id.rs returns `"com.sequins.{crate_name}"` — deterministic, permanent, no hashing
- build.rs copies both `.vst3` and `.clap` bundles to `./build/`, with platform-aware file/directory handling and ad-hoc codesign for both
- QUAL-01 snapshots updated — diff shows only ClapPlugin block additions, no regressions

## Task Commits

Each task was committed atomically:

1. **Task 1: Add CLAP emission to codegen (both paths)** - `bddd762` (feat)
2. **Task 2: Update build.rs + update QUAL-01 snapshots** - `cb80752` (feat, includes pre-existing Phase 7 parser additions from working tree)
3. **Unit tests for plugin_clap_id()** - `cb73b6d` (test)

## Files Created/Modified
- `crates/sequins-codegen/src/class_id.rs` - Added `plugin_clap_id()` function + unit tests
- `crates/sequins-codegen/src/emit.rs` - Added `impl ClapPlugin + nih_export_clap!()` in Phase 3 and Phase 4 paths; fixed pre-existing vec_init_then_push clippy lint
- `crates/sequins-cli/src/build.rs` - CLAP bundle copy + codesign + dual-format success message
- `crates/sequins-codegen/tests/snapshots/*.snap` - Five snapshots updated with ClapPlugin additions
- `crates/sequins-ir/src/lower.rs` - Added skip arms for Phase 7 DspNode variants (MixCall/AddCall/MultiplyCall/SplitBlock)
- `crates/sequins-parser/src/ast.rs` - Pre-existing Phase 7 AST additions (committed in cb80752)

## Decisions Made
- CLAP_ID format: `com.sequins.{plugin_name.to_lowercase()}` — reverse domain, lowercase crate name, no hashing (unlike VST3 which uses FNV-1a). Simpler, human-readable, permanent.
- Both codegen paths use identical CLAP impl pattern — no special-casing between Phase 3 and Phase 4.
- build.rs CLAP copy is conditional (`if clap_bundle_src.exists()`) — backward compatible with any plugins built before CLAP support.
- CLAP codesign is fire-and-forget (result ignored) — same non-fatal pattern as VST3 codesign for Linux CI compatibility.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed vec_init_then_push clippy lint in emit_process_from_sfg**
- **Found during:** Task 1 (clippy -D warnings verification)
- **Issue:** Pre-existing `Vec::new()` followed by 4 immediate `.push()` calls triggered `-D warnings` clippy lint
- **Fix:** Converted to `vec![...]` macro initialization
- **Files modified:** `crates/sequins-codegen/src/emit.rs`
- **Verification:** `cargo clippy -p sequins-codegen -- -D warnings` clean
- **Committed in:** bddd762

**2. [Rule 1 - Bug] Added missing match arms for Phase 7 DspNode variants in lower.rs**
- **Found during:** Task 2 (cargo test --workspace)
- **Issue:** Phase 7 AST variants (MixCall, AddCall, MultiplyCall, SplitBlock) added to ast.rs were not covered in `lower_chain_expr()` match — compile error
- **Fix:** Added `continue` arms for all four variants (Phase 7 lowering is in later plans)
- **Files modified:** `crates/sequins-ir/src/lower.rs`
- **Verification:** `cargo build -p sequins-ir` succeeds
- **Committed in:** cb80752

---

**Total deviations:** 2 auto-fixed (Rule 1 — bug fixes)
**Impact on plan:** Both fixes required for compilation and clean clippy. No scope creep.

## Issues Encountered
- Phase 7 parser additions (ast.rs, parser.rs, new snapshot tests) were already in the working tree as uncommitted changes. These were staged and committed together with Task 2 changes since they were blocking the test suite from compiling.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Phase 7 Plan 02 (parallel routing IR) can proceed — codegen is now CLAP-aware
- CLAP_IDs are committed in snapshots, establishing permanent values for GainPlugin and OscAdsrTest
- Phase 7 Plans 03/04 (mix/add lowering + codegen) depend on the DspNode variants that are now in the parser and have compile-safe placeholder arms in lower.rs

## Self-Check: PASSED

- class_id.rs: FOUND
- emit.rs: FOUND
- build.rs: FOUND
- SUMMARY.md: FOUND
- Commit bddd762 (Task 1): FOUND
- Commit cb80752 (Task 2): FOUND
- Commit cb73b6d (unit tests): FOUND
- plugin_clap_id in class_id.rs: FOUND
- ClapPlugin in emit.rs: FOUND
- .clap in build.rs: FOUND

---
*Phase: 07-parallel-routing-and-signal-math*
*Completed: 2026-02-18*
