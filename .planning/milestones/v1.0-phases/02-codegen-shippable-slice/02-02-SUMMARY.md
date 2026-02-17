---
phase: 02-codegen-shippable-slice
plan: "02"
subsystem: codegen
tags: [codegen, nih-plug, vst3, tdd, snapshot-tests, indoc, rust-codegen]
dependency_graph:
  requires:
    - phase: 02-01
      provides: SfgGraph, GainNode, lower() — SFG IR consumed by emit_plugin()
  provides:
    - emit_plugin(SfgGraph) → complete nih-plug .rs source string
    - write_project(SfgGraph, Path) → complete Cargo project on disk
    - plugin_class_id(name) → deterministic 16-byte VST3 class ID
    - cargo_toml, bundler_toml, xtask_main_rs, xtask_cargo_toml template functions
  affects:
    - 02-03 (sequins-cli depends on write_project() + emit_plugin() from this crate)
    - 02-04 (VST3 validation requires the generated project structure from write_project())
tech-stack:
  added: [indoc 2.x (formatdoc! for string template codegen)]
  patterns:
    - String template codegen (formatdoc!) + rustfmt post-processing
    - TDD red-green with insta snapshot tests for codegen output
    - Two-pass DefaultHasher for deterministic 16-byte VST3 class IDs
    - Origin-mapping comments in generated code (// GENERATED: from file line N)
key-files:
  created:
    - crates/sequins-codegen/Cargo.toml
    - crates/sequins-codegen/src/lib.rs
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-codegen/src/template.rs
    - crates/sequins-codegen/src/class_id.rs
    - crates/sequins-codegen/tests/snapshots.rs
    - crates/sequins-codegen/tests/snapshots/snapshots__emit_gain_plugin.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__cargo_toml_template.snap
    - crates/sequins-codegen/tests/snapshots/snapshots__bundler_toml_template.snap
  modified:
    - Cargo.toml (added sequins-codegen to workspace members, indoc to workspace.dependencies)
key-decisions:
  - "String template codegen (indoc::formatdoc!) preferred over quote!/syn/prettyplease — formatdoc! preserves // GENERATED: comments which prettyplease strips"
  - "emit_plugin() does NOT run rustfmt — separation of concerns; the CLI (Plan 02-03) is responsible for formatting the output"
  - "write_project() does NOT run rustfmt — same rationale as emit_plugin()"
  - "DefaultHasher two-pass for VST3 class ID — deterministic from plugin name, no external hash dependency; Phase 3+ should switch to stable hash (FNV-1a/SHA-256)"
  - "nih-plug pinned to rev 7ec69d0 in generated Cargo.toml — explicit SHA prevents silent drift; update intentionally"
  - "Cargo.toml uses combined workspace+package format — single file handles both workspace members (xtask) and the plugin package config"
patterns-established:
  - "Codegen pattern: emit_*() returns String; write_*() writes to disk; never mix IO with generation"
  - "Origin comments: // GENERATED: from {source_file} line {N} — {description} — always present in generated output"
  - "Template functions are pure: same inputs → same output; no side effects"
requirements-completed: [DSP-01, TOOL-03, TOOL-04]
duration: "5 min"
completed: 2026-02-17
---

# Phase 2 Plan 02: sequins-codegen Summary

**`sequins-codegen` crate emitting complete nih-plug VST3 Rust source from SfgGraph via indoc::formatdoc! with origin-mapping comments, auto-bypass (TOOL-03), #[derive(Params)] serialization (TOOL-04), and dB-scaled Skewed gain (DSP-01).**

## Performance

- **Duration:** ~5 min
- **Started:** 2026-02-17T17:12:43Z
- **Completed:** 2026-02-17T17:17:22Z
- **Tasks:** 2 (RED + GREEN)
- **Files modified:** 10

## Accomplishments

- `emit_plugin(graph)` generates a complete, syntactically valid nih-plug `.rs` file from an SfgGraph — includes plugin struct, params struct, Default impls, Plugin trait impl with process fn, Vst3Plugin impl, and `nih_export_vst3!` macro
- `write_project(graph, output_dir)` writes a complete Cargo project to disk: `Cargo.toml`, `bundler.toml`, `src/lib.rs`, `xtask/Cargo.toml`, `xtask/src/main.rs`
- `plugin_class_id(name)` produces deterministic 16-byte VST3 class IDs — same name always produces same ID (verified by snapshot test)
- All 5 snapshot tests locked and stable; `cargo test --workspace` passes all 58 tests; `cargo clippy --workspace -- -D warnings` clean

## Task Commits

Each task committed atomically:

1. **Task 1: RED — Write failing snapshot tests for codegen** - `bb85572` (test)
2. **Task 2: GREEN — Implement codegen to pass all tests** - `97d1955` (feat)

**Plan metadata:** `(pending docs commit)`

## Files Created/Modified

- `Cargo.toml` — added sequins-codegen workspace member + indoc workspace dep
- `crates/sequins-codegen/Cargo.toml` — crate manifest with sequins-ir dep and insta dev dep
- `crates/sequins-codegen/src/lib.rs` — public API: `emit_plugin` + `write_project`
- `crates/sequins-codegen/src/emit.rs` — `emit_plugin(SfgGraph) -> String` via formatdoc!
- `crates/sequins-codegen/src/template.rs` — `cargo_toml`, `bundler_toml`, `xtask_main_rs`, `xtask_cargo_toml`
- `crates/sequins-codegen/src/class_id.rs` — `plugin_class_id`, `class_id_literal`
- `crates/sequins-codegen/tests/snapshots.rs` — 5 snapshot tests
- `crates/sequins-codegen/tests/snapshots/snapshots__emit_gain_plugin.snap` — locked
- `crates/sequins-codegen/tests/snapshots/snapshots__cargo_toml_template.snap` — locked
- `crates/sequins-codegen/tests/snapshots/snapshots__bundler_toml_template.snap` — locked

## Decisions Made

1. **String templates over proc-macros**: `indoc::formatdoc!` used for all codegen. `quote!/syn/prettyplease` was rejected because `prettyplease` strips non-doc `//` comments — exactly the `// GENERATED:` origin-mapping comments required by the spec.

2. **emit/write separation**: `emit_plugin()` returns a String (pure function, no IO). `write_project()` does IO. Neither runs `rustfmt` — that is the CLI's responsibility (Plan 02-03, separation of concerns).

3. **DefaultHasher for class ID**: Two passes over the name (name + "{name}_2") produce 16 bytes. No external dependency. Note in code that Phase 3+ should switch to a stable hash since DefaultHasher's output is not guaranteed across Rust versions. Acceptable for Phase 2 because the generated project is always rebuilt from source with a pinned toolchain.

4. **nih-plug pinned to SHA**: Generated `Cargo.toml` uses `rev = "7ec69d0"`. Floating `branch = "master"` was rejected — it would cause silent API breakage when nih-plug updates. The generated project's `Cargo.lock` provides full reproducibility.

5. **Cargo.toml combined format**: The generated top-level `Cargo.toml` is both a workspace manifest and the plugin package config (workspace members include xtask; [package] + [lib] + [dependencies] are the plugin crate). This is valid Cargo and avoids a separate inner crate directory.

## Deviations from Plan

None — plan executed exactly as written.

## Issues Encountered

None.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- `sequins-codegen` crate complete. Plan 02-03 (sequins-cli) can depend on `emit_plugin()` and `write_project()` directly.
- Generated project structure is correct for `cargo xtask bundle` to work once nih-plug is pulled.
- Rustfmt formatting of generated source deferred to CLI layer (Plan 02-03) — the generated `.rs` is syntactically valid but not formatted.

## Self-Check: PASSED

Files created:
- crates/sequins-codegen/Cargo.toml: FOUND
- crates/sequins-codegen/src/lib.rs: FOUND
- crates/sequins-codegen/src/emit.rs: FOUND
- crates/sequins-codegen/src/template.rs: FOUND
- crates/sequins-codegen/src/class_id.rs: FOUND
- crates/sequins-codegen/tests/snapshots.rs: FOUND
- crates/sequins-codegen/tests/snapshots/snapshots__emit_gain_plugin.snap: FOUND
- crates/sequins-codegen/tests/snapshots/snapshots__cargo_toml_template.snap: FOUND
- crates/sequins-codegen/tests/snapshots/snapshots__bundler_toml_template.snap: FOUND
- .planning/phases/02-codegen-shippable-slice/02-02-SUMMARY.md: FOUND

Commits:
- bb85572 test(02-02): add failing snapshot tests for codegen: FOUND
- 97d1955 feat(02-02): implement codegen emitting nih-plug Rust from SfgGraph: FOUND
- a7b1e48 docs(02-02): complete sequins-codegen plan: FOUND

---
*Phase: 02-codegen-shippable-slice*
*Completed: 2026-02-17*
