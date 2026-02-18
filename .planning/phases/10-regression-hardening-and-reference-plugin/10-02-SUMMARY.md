---
phase: 10-regression-hardening-and-reference-plugin
plan: 02
subsystem: build/validation
tags: [auval, pluginval, daw-validation, vst3, clap, au, preset-roundtrip, nih-plug-fork]

# Dependency graph
requires:
  - phase: 10-01
    provides: reference_plugin.sqns + codegen snapshot + simulation tests
provides:
  - "build/ReferencePlugin.vst3 — VST3 bundle validated by pluginval strictness 5"
  - "build/ReferencePlugin.clap — CLAP bundle"
  - "build/ReferencePlugin.component — AUv2 bundle validated by auval"
  - "glittercowboy/nih-plug fork — fixes VST3/CLAP state UI refresh after project load"
  - "Lex-approved DAW verification: AU loads in Logic Pro, VST3 loads in Ableton, preset round-trip works"
affects: [POC-02, milestone-v1.1-completion]

# Tech tracking
tech-stack:
  added:
    - "glittercowboy/nih-plug fork (rev fe4ad2b) — patched VST3 TriggerRestart + CLAP RescanParamValues after state restore"
  patterns:
    - "nih-plug fork maintained for state UI refresh fix — upstream doesn't notify host after IComponent::set_state()"
    - "Full param name used as #[id] — nih-plug has no ID length limit (6-char truncation was wrong)"

key-files:
  created:
    - .planning/phases/10-regression-hardening-and-reference-plugin/10-02-SUMMARY.md
  modified:
    - crates/sequins-codegen/src/template.rs
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-codegen/tests/snapshots/snapshots__cargo_toml_template.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__cargo_toml_au_template.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__feedback_delay_codegen.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__parallel_filter_codegen.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__qual01_osc_adsr_fixture.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__reference_plugin_codegen.snap

key-decisions:
  - "Forked nih-plug rather than workaround — upstream bug is in IComponent::set_state() not notifying host; no generated-code workaround possible"
  - "Removed 6-char #[id] truncation — nih-plug stores param IDs as plain String keys with no length limit; truncation was based on incorrect Phase 4 research"
  - "Fork URL: github.com/glittercowboy/nih-plug rev fe4ad2b — single commit on top of upstream 28b149e"

patterns-established:
  - "nih-plug fork maintenance: minimal patches on top of upstream rev; re-sync when upstream fixes land"

requirements-completed: [POC-02]

# Metrics
duration: ~45min (includes debug investigation of state UI refresh bug)
completed: 2026-02-18
---

# Phase 10 Plan 02: DAW Build, Validation, and Preset Round-Trip Summary

**Reference plugin AU + CLAP + VST3 built, auval passes, pluginval strictness 5 passes, nih-plug forked to fix state UI refresh, Lex approves DAW verification**

## Performance

- **Duration:** ~45 min (includes debugging state UI refresh issue)
- **Completed:** 2026-02-18
- **Tasks:** 2 (1 auto + 1 human-verify checkpoint)
- **Files modified:** 8

## Accomplishments

1. Built ReferencePlugin as VST3, CLAP, and AUv2 bundles via `sequins build --au`
2. auval passes: `auval -v aufx Refe Seqn` → AU VALIDATION SUCCEEDED
3. pluginval passes at strictness 5 on VST3 (all test suites including Plugin State)
4. Installed bundles to ~/Library/Audio/Plug-Ins/{Components,CLAP,VST3}/
5. Identified and fixed nih-plug state UI refresh bug:
   - **Root cause:** VST3 `IComponent::set_state()` and CLAP `ext_state_load()` restore param values internally but don't notify the host to refresh its generic parameter UI
   - **Fix:** Forked nih-plug (glittercowboy/nih-plug@fe4ad2b) adding `TriggerRestart(kParamValuesChanged)` for VST3 and `RescanParamValues` for CLAP after state restore
6. Removed incorrect 6-char `#[id]` truncation in emit.rs — nih-plug has no ID length limit
7. Lex verified: plugin loads and processes audio in DAWs, preset values survive session reload with correct UI display

## Bug Investigation: State UI Refresh

**Symptom:** After saving a DAW project with non-default parameter values and reopening, the audio processing was correct (restored values) but the host's generic parameter UI showed default values.

**Root cause chain:**
1. nih-plug `IComponent::set_state()` calls `set_state_inner()` which correctly deserializes and restores parameter values
2. `set_state_inner()` only emits `Task::ParameterValuesChanged` (which notifies custom editor, not host)
3. `TriggerRestart(kParamValuesChanged)` — which notifies the HOST — is only called from `set_state_object_from_gui()` (GUI thread context), not from the DAW-initiated state restore path
4. Result: host caches stale default values, never re-reads from plugin

**Fix (two commits):**
- `fe4ad2b` on glittercowboy/nih-plug: Add TriggerRestart/RescanParamValues after state restore
- `645e234` on sequins main: Switch to fork, remove ID truncation, update snapshots

## Task Commits

1. **Task 1: Build + auval + install** — builds produced as part of investigation
2. **Task 2: Human-verify checkpoint** — Lex approved after state UI fix applied

## Deviations from Plan

- Plan assumed straightforward build + install + verification. Encountered nih-plug state UI refresh bug requiring fork creation and debugging.
- Plan specified Ableton CLAP verification — Ableton uses VST3, not CLAP. VST3 verification performed instead.

## Issues Encountered

- **nih-plug state UI refresh bug** (RESOLVED) — Required forking nih-plug. See bug investigation section above.
- **Phase 4 incorrect 6-char ID limit** (RESOLVED) — Research claimed nih-plug #[id] has a 6-character limit. Investigation of nih_plug_derive source confirmed no such limit exists. Removed truncation.

---
*Phase: 10-regression-hardening-and-reference-plugin*
*Completed: 2026-02-18*
