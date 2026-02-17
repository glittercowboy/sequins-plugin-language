---
phase: 02-codegen-shippable-slice
plan: "01"
subsystem: sequins-ir
tags: [ir, sfg, lowering, tdd, snapshot-tests]
dependency_graph:
  requires: [sequins-types, sequins-parser]
  provides: [sequins-ir, SfgGraph, GainNode, lower()]
  affects: [sequins-codegen (Plan 02-02 depends on SfgGraph API)]
tech_stack:
  added: [serde (workspace), insta yaml snapshots]
  patterns: [TDD red-green, snapshot testing, flat stub pattern]
key_files:
  created:
    - crates/sequins-ir/Cargo.toml
    - crates/sequins-ir/src/lib.rs
    - crates/sequins-ir/src/graph.rs
    - crates/sequins-ir/src/node.rs
    - crates/sequins-ir/tests/snapshots.rs
    - crates/sequins-ir/tests/snapshots/snapshots__lower_gain_plugin.snap
  modified:
    - Cargo.toml (added sequins-ir to workspace members)
decisions:
  - source_line hardcoded to 1 in Phase 2 stub (lower() lacks raw source string; plugin is always declared at line 1 in valid .sqns; Phase 3 will thread source through to compute exact byte-offset-to-line conversion)
  - crate_name() returns all-lowercase with no separators (GainPlugin → gainplugin) matching the Cargo.toml package name convention from research
  - GainNode param_name hardcoded to "gain" in Phase 2 (param syntax is Phase 4; gain is implicit for shippable slice)
  - SfgGraph uses flat struct not petgraph (Phase 3 replaces internals; public API kept stable for codegen)
metrics:
  duration: "3 min"
  completed: 2026-02-17
  tasks_completed: 2
  files_created: 6
  files_modified: 1
---

# Phase 2 Plan 01: sequins-ir SFG Stub Summary

**One-liner:** Minimal flat-struct SFG IR crate with `lower(TypedAst) -> SfgGraph` producing plugin_name, source_file, and GainNode for gain→output codegen path.

## What Was Built

The `sequins-ir` crate is the intermediate representation layer between the type-checked AST (sequins-types) and code generation (sequins-codegen). Plan 01 implements the Phase 2 stub — intentionally minimal with no petgraph, just a flat struct representing the gain→output signal path.

**Public API (stable for Plan 02-02 codegen to depend on):**
- `lower(&TypedAst, &str) -> SfgGraph` — lowers type-checked AST to SFG stub
- `SfgGraph { plugin_name, source_file, gain_node }` — flat signal flow graph
- `SfgGraph::crate_name()` — returns lowercase package name (e.g., "gainplugin")
- `SfgGraph::plugin_name()` — returns PascalCase struct name (e.g., "GainPlugin")
- `GainNode { param_name, source_line }` — gain primitive with codegen origin-mapping data

## TDD Execution

**RED (commit 705cd76):** Created all struct types + `lower()` stub that panics with `todo!()`. Three snapshot tests written:
- `test_lower_gain_plugin`: full pipeline snapshot of SfgGraph
- `test_lower_preserves_plugin_name`: plugin_name() matches .sqns declaration
- `test_crate_name_kebab`: crate_name() produces all-lowercase

All 3 tests confirmed FAILED from `todo!()` panic before proceeding to GREEN.

**GREEN (commit 0b5acbe):** Implemented `lower()` — extracts plugin_name from TypedAst.plugin.name, constructs GainNode with param_name="gain" and source_line=1, returns SfgGraph. Accepted snapshot with `INSTA_UPDATE=always`. All 3 tests locked and passing.

## Verification Results

- `cargo test -p sequins-ir`: 3/3 pass, snapshot locked
- `cargo test --workspace`: 53/53 pass (Phase 1 preserved: 11 diagnostics + 13 lexer + 10 parser + 16 types + 3 new IR tests)
- `cargo clippy --workspace -- -D warnings`: clean

## Decisions Made

1. **source_line = 1 in Phase 2**: `lower()` receives only `&TypedAst` (not raw source string), so exact byte-to-line conversion is impossible. Plugin is always declared at line 1 in valid .sqns files for Phase 2. Phase 3 will thread the raw source through to compute real line numbers from `span.start`.

2. **crate_name() all-lowercase, no separators**: "GainPlugin" → "gainplugin". Research (02-RESEARCH.md Pitfall 6) shows the Cargo package name and bundle display name are separate concerns — `crate_name()` drives the Cargo package; `plugin_name()` drives the bundle name via bundler.toml.

3. **param_name hardcoded to "gain"**: .sqns `param` syntax is Phase 4. In Phase 2, every plugin has an implicit gain parameter — the GainNode is synthesized from the plugin declaration, not from explicit AST params.

4. **Flat struct, not petgraph**: Phase 3 replaces the internals with a petgraph-backed DAG. The public API (`plugin_name()`, `crate_name()`, `gain_node` field) is stable enough for sequins-codegen to depend on without modification when Phase 3 swaps internals.

## Deviations from Plan

None — plan executed exactly as written.

## Self-Check: PASSED

Files created:
- crates/sequins-ir/Cargo.toml: FOUND
- crates/sequins-ir/src/lib.rs: FOUND
- crates/sequins-ir/src/graph.rs: FOUND
- crates/sequins-ir/src/node.rs: FOUND
- crates/sequins-ir/tests/snapshots.rs: FOUND
- crates/sequins-ir/tests/snapshots/snapshots__lower_gain_plugin.snap: FOUND

Commits:
- 705cd76 test(02-01): add failing snapshot tests for SFG lowering: FOUND
- 0b5acbe feat(02-01): implement SFG stub lowering from TypedAst: FOUND
