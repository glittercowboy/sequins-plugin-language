# Phase 6: IR Foundation and Codegen Refactor - Research

**Researched:** 2026-02-17
**Domain:** Rust codegen, signal flow graph IR, state field naming, snapshot regression testing
**Confidence:** HIGH — all findings derived from direct codebase inspection; no external library research required for the core work

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| QUAL-01 | Existing v1.0 `.sqns` fixtures (gain.sqns, osc_adsr.sqns) produce byte-identical output after all v1.1 changes | Snapshot regression guard using `insta::assert_snapshot!` on the exact bytes produced by `emit_plugin()`; existing snapshots in `crates/sequins-codegen/tests/snapshots/` are the ground truth |
</phase_requirements>

---

## Summary

Phase 6 has a single structural objective: make the codegen and IR layers safe for parallel signal paths by replacing flat global state field names with schedule-position-indexed names. The current code uses names like `biquad_x1_l` regardless of how many filter instances exist in a process block — adding a second filter would silently generate a Rust struct with two fields of the same name, which the compiler catches but the user sees as a cryptic error. The fix is mechanical: emit `n0_biquad_x1_l`, `n1_biquad_x1_l` etc., indexed by the position of the node in the topological schedule.

The named-bus model is the second piece. Today `emit_process_from_sfg()` always uses `signal_l` and `signal_r` as the single shared stereo bus. Parallel routing (Phase 7) requires named intermediate buses. The groundwork here is to derive a stable bus name per node from its schedule position (`n0_out_l`, `n1_out_l`) instead of the single `signal_l`. This is a codegen output change only — the IR graph structure itself is unchanged.

The regression guard (QUAL-01) is the safety net. Before touching any codegen, snapshot tests must capture the exact bytes emitted for `gain.sqns` and `osc_adsr.sqns`. These fixtures have no parallel paths or duplicate nodes so their output must be byte-identical before and after the refactor. The existing `insta` snapshot infrastructure is already in place; the guard is adding two new fixture-level snapshot tests that run the full `emit_plugin()` pipeline on the real `.sqns` files.

**Primary recommendation:** Execute in strict sequence — regression guard first (snapshot the current output), then state field indexing, then named-bus signal variables. Each step keeps snapshots green before proceeding. No IR structure changes are needed in this phase.

---

## Standard Stack

### Core (already in workspace — no additions needed)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `insta` | `1` (workspace) | Snapshot regression testing | Already used in all crates; `.snap` files in `tests/snapshots/`; `INSTA_UPDATE=always` workflow established |
| `indoc` | `2` (workspace) | String template codegen via `formatdoc!` | Locked decision from Phase 2 — preserves `// GENERATED:` comments |
| `petgraph` | `0.8` (workspace) | SFG DAG; `schedule()` provides topological order | Already used; `schedule()` returns `Vec<NodeIndex>` with stable position indices |
| `fnv` | `1.0` (workspace) | FNV-1a hash for VST3 class ID | Already switched to FNV in Phase 3; no change needed |

**No new dependencies.** This phase is a pure refactor within existing crates.

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Position-based index `n{pos}_` | UUID per node | UUID requires adding `uuid` dep and threading IDs through IR; position index is zero-dep and deterministic from schedule order |
| `schedule_connected_nodes()` returning `(usize, &SfgNode)` tuples | Adding a new `schedule_indexed_connected_nodes()` method | New method is cleaner API; callers don't have to enumerate externally |

---

## Architecture Patterns

### Current Codegen Structure (before refactor)

```
emit_plugin(graph)
├── if param_decls.is_empty()  → emit gain plugin (Phase 3 backward-compat path — UNCHANGED)
└── else                        → emit_plugin_phase4(graph)
    ├── schedule_connected_nodes() → Vec<&SfgNode>  (flat, no position)
    ├── state_fields: flat names  (biquad_x1_l, delay_buf_l, etc.)
    └── emit_process_from_sfg(graph)
        └── signal_l / signal_r  (single bus, no naming)
```

### Target Codegen Structure (after refactor)

```
emit_plugin(graph)
├── if param_decls.is_empty()  → UNCHANGED (gain plugin path)
└── else                        → emit_plugin_phase4(graph)
    ├── schedule_connected_nodes_indexed() → Vec<(usize, &SfgNode)>  (new)
    ├── state_fields: indexed names  (n0_biquad_x1_l, n1_biquad_x1_l, etc.)
    └── emit_process_from_sfg(graph)
        └── n{pos}_out_l / n{pos}_out_r per node (named buses)
```

### Pattern 1: Schedule-Position Indexed State Fields

**What:** Every DSP state field gets a `n{schedule_pos}_` prefix derived from the node's position in the topological order returned by `schedule_connected_nodes()`.

**When to use:** All stateful nodes — Filter, Delay, Oscillator, Envelope. Not needed for Input/Output/Gain (these are stateless).

**Critical constraint:** Schedule position must be the position in the _connected_ schedule (post-filter), not the raw DAG node index. The synthetic placeholder Gain node is filtered out before counting. This means if a process block has `input -> filter lp(...) -> filter hp(...) -> output`, the filters are at positions 1 and 2 in the connected schedule (input=0, filter_lp=1, filter_hp=2, output=3).

**Current code location:** `emit.rs:emit_plugin_phase4()` lines 194-237 (state field generation) and lines 644-776 (process body generation).

**Required IR change:** `schedule_connected_nodes()` in `graph.rs` must return `Vec<(usize, &SfgNode)>` instead of `Vec<&SfgNode>`, OR a new method `schedule_connected_nodes_indexed()` must be added that returns the position alongside each node. The position is the enumerated index within the connected (filtered) schedule, not the raw petgraph `NodeIndex`.

**Example — current (broken for 2 filters):**
```rust
// Both filters generate the same field names — Rust compile error
biquad_x1_l: f32,  // filter 0
biquad_x1_l: f32,  // filter 1 — duplicate!
```

**Example — target:**
```rust
n1_biquad_x1_l: f32,  // filter at schedule position 1
n2_biquad_x1_l: f32,  // filter at schedule position 2
```

### Pattern 2: Named-Bus Signal Variables

**What:** Replace `signal_l`/`signal_r` (single stereo bus) with per-node output variables `n{pos}_out_l`/`n{pos}_out_r`. Each node reads from the previous node's output variable and writes to its own.

**Why now (not Phase 7):** Phase 7 adds `split`/`merge` syntax that requires multiple live signal buses simultaneously. If codegen still uses a single `signal_l`, the merge node has no way to reference the two input paths by name. The named-bus scheme must be in place before any parallel syntax is possible.

**Implementation:** The process body loop currently does:
```rust
let mut signal_l = 0.0f32;
let mut signal_r = 0.0f32;
// ... each node reads signal_l, modifies it, writes back
```

Target:
```rust
// n0 = Input (reads from buffer)
let n0_out_l = *out_l;
let n0_out_r = *out_r;
// n1 = Filter (reads n0_out_l, writes n1_out_l)
let n1_out_l = /* biquad applied to n0_out_l */;
let n1_out_r = /* biquad applied to n0_out_r */;
// n2 = Output (reads n2_prev_out_l = n1_out_l — the last node before output)
*out_l = n1_out_l;
*out_r = n1_out_r;
```

**Key insight for Output node:** The Output node's write-back must reference the previous node's output variables by name. The codegen needs the predecessor position to construct the correct variable name.

**For the single-path case (all current .sqns fixtures):** The named-bus output is equivalent to the flat `signal_l` pattern — the snapshot output changes but is semantically identical. Snapshot tests must be updated (accepted) after this change.

### Pattern 3: Regression Guard — Two Fixture-Level Snapshot Tests

**What:** Two new `#[test]` functions in `crates/sequins-codegen/tests/snapshots.rs` that run the full pipeline on the real fixture files.

**Why real files, not inline source:** The gain plugin test (`test_emit_gain_plugin`) already uses inline source, which is fine for unit testing. The fixture-level tests add end-to-end coverage from `.sqns` file read through `emit_plugin()` output. This catches any divergence in how file contents are parsed vs. inline strings.

**Implementation:**
```rust
// In crates/sequins-codegen/tests/snapshots.rs

fn load_and_emit(fixture_path: &str) -> String {
    let src = std::fs::read_to_string(fixture_path).expect("fixture read failed");
    let filename = std::path::Path::new(fixture_path)
        .file_name().unwrap().to_str().unwrap();
    let (typed_opt, bag) = sequins_types::check(&src, filename);
    assert!(!bag.has_errors(), "fixture has type errors: {:?}", bag.diagnostics());
    let typed = typed_opt.unwrap();
    let graph = sequins_ir::lower(&typed, filename);
    sequins_codegen::emit_plugin(&graph)
}

#[test]
fn test_fixture_gain_sqns_byte_identical() {
    let output = load_and_emit("../../tests/fixtures/gain.sqns");
    insta::assert_snapshot!("fixture_gain_sqns", output);
}

#[test]
fn test_fixture_osc_adsr_sqns_byte_identical() {
    let output = load_and_emit("../../tests/fixtures/osc_adsr.sqns");
    insta::assert_snapshot!("fixture_osc_adsr_sqns", output);
}
```

**Note on fixture paths:** Test working directory in Rust is the crate root (`crates/sequins-codegen/`). The path `../../tests/fixtures/` resolves to the workspace-level `tests/fixtures/`. This is the standard pattern used in integration tests. Alternatively, use `env!("CARGO_MANIFEST_DIR")` for robustness: `&format!("{}/../../tests/fixtures/gain.sqns", env!("CARGO_MANIFEST_DIR"))`.

**Snapshot acceptance workflow:**
1. Write tests → run `cargo test` → tests fail (no snapshot yet)
2. Run `INSTA_UPDATE=always cargo test` → snapshots created
3. Run `cargo test` again → green (snapshots match)
4. Make codegen changes → `cargo test` fails if output changes
5. If change is intentional: `INSTA_UPDATE=always cargo test` → review diffs → accept

### Anti-Patterns to Avoid

- **Changing IR graph structure:** Phase 6 does NOT add EdgeKind, named ports, or any new IR node types. Those belong to Phase 7+. The DAG topology is unchanged.
- **Modifying the gain plugin code path:** `emit_plugin()` dispatches to the Phase 3 gain path when `param_decls.is_empty()`. That path is byte-identical-stable and must not be touched.
- **Using raw petgraph NodeIndex as state field index:** `NodeIndex` values are petgraph internal identifiers that may not be 0,1,2,... They are stable within a run but their integer values depend on insertion order. The schedule position (enumeration index in topological order) is the correct index.
- **Accepting snapshots in batch without review:** After the named-bus refactor, snapshots for all Phase 4 tests will change. Each diff must be individually reviewed against the known-good behavior before acceptance.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Byte-identical output comparison | Custom file comparison logic | `insta::assert_snapshot!` | Already in workspace; `.snap` files are version-controlled and reviewed on diff |
| Topological schedule with positions | Custom graph traversal | `petgraph::algo::toposort()` + `.enumerate()` | Already used in `schedule()`; position is free from `enumerate()` |
| Node type name for field prefix | Custom type registry | Match on `SfgNode` variants in `emit.rs` | The variant names already encode the type (`Filter`, `Delay`, etc.) |

---

## Common Pitfalls

### Pitfall 1: schedule_connected_nodes Position vs. Raw Node Count

**What goes wrong:** Using the total node count in the DAG (including synthetic gain placeholder) as the schedule position index, making positions wrong or non-sequential.

**Why it happens:** The synthetic placeholder Gain node exists in the DAG for backward-compat (satisfies `SfgGraph.gain_idx`) but has no edges and is filtered out by `schedule_connected_nodes()`. If you enumerate the raw `schedule()` output rather than the connected output, positions are off.

**How to avoid:** Only enumerate within the `schedule_connected_nodes()` result. Position 0 is the first connected node, position 1 is the second, etc. The placeholder never appears in this enumeration.

**Warning signs:** In a simple `input -> filter -> output` plugin, the filter gets position index 1. If it gets position 2 or higher, enumeration is starting from the full schedule.

### Pitfall 2: Snapshot Drift on Named-Bus Refactor

**What goes wrong:** After changing `signal_l` to `n{pos}_out_l`, ALL Phase 4 snapshot tests fail simultaneously. Running `INSTA_UPDATE=always` batch-accepts all diffs without individual review. A subtle codegen regression in one snapshot hides behind the noise.

**Why it happens:** The named-bus rename touches every node's emit code. Every Phase 4 snapshot that includes a process body changes.

**How to avoid:** Update snapshots one test at a time. After each named-bus emit change (e.g., Input node first, then Filter, then Gain, then Output), run `INSTA_UPDATE=always cargo test -- test_emit_process_X` to update just that snapshot. Review the diff before proceeding.

### Pitfall 3: Output Node Cannot Reference Its Own Output Variable

**What goes wrong:** The Output node in named-bus mode needs to write `*out_l = n{prev_pos}_out_l;`. But emit code for the Output node is called without knowing what the previous node's position is, since it only sees its own position.

**Why it happens:** The current codegen iterates over nodes in order but doesn't pass predecessor position context to each node's emit code.

**How to avoid:** The emit loop must be position-aware. When processing the Output node at position `pos`, the predecessor's output variable is at position `pos - 1` (in the linear single-path case). For correctness, use the actual predecessor lookup: `graph.predecessors(idx)` gives the predecessor NodeIndex, and its schedule position can be looked up from the enumerated list. In Phase 6, single-path is the only case, so `pos - 1` is safe. Document this assumption explicitly with a `// NOTE: single signal path assumed — Phase 7 generalizes this` comment.

### Pitfall 4: Gain Plugin Snapshot Breaks on Any Touch to emit_plugin_phase3

**What goes wrong:** The regression guard catches an unexpected change to the gain plugin output.

**Why it happens:** The Phase 3 gain path in `emit_plugin()` is branched on `param_decls.is_empty()`. Any change to code that runs before this branch (e.g., the class ID computation or the top-level format string) will change gain plugin output.

**How to avoid:** The Phase 3 gain path is carved out — treat it as frozen. Do not touch `emit_params_struct()`, `emit_process_body()`, or the `formatdoc!` in the gain branch. If a change is unavoidable, the snapshot must be explicitly updated with a documented reason.

### Pitfall 5: Fixture Path Resolution in Integration Tests

**What goes wrong:** `std::fs::read_to_string("../../tests/fixtures/gain.sqns")` fails with "No such file or directory" because the Rust test runner's cwd is not the crate directory.

**Why it happens:** Rust test binaries run from the workspace root, not the crate directory, in some configurations. Path relative to crate manifest is safer.

**How to avoid:** Use `env!("CARGO_MANIFEST_DIR")` to build an absolute path:
```rust
let path = format!("{}/../../tests/fixtures/gain.sqns", env!("CARGO_MANIFEST_DIR"));
```
This is evaluated at compile time and is always correct regardless of where the test binary runs from.

---

## Code Examples

### Verified from codebase: Current schedule_connected_nodes() call site

```rust
// From crates/sequins-codegen/src/emit.rs emit_plugin_phase4()
let nodes = graph.schedule_connected_nodes();
let has_filter = nodes.iter().any(|n| matches!(n, SfgNode::Filter(_)));
// ...
for node in &nodes {
    match node { ... }
}
```

### What it needs to become (position-indexed)

```rust
// New method on SfgGraph: schedule_connected_nodes_indexed()
// Returns (schedule_position, &SfgNode) pairs
let indexed_nodes = graph.schedule_connected_nodes_indexed();
for (pos, node) in &indexed_nodes {
    match node {
        SfgNode::Filter(f) => {
            // State field: n{pos}_biquad_x1_l
            // Signal var: n{pos}_out_l reads from n{pos-1}_out_l
        }
        // ...
    }
}
```

### Adding schedule_connected_nodes_indexed() to SfgGraph

```rust
// In crates/sequins-ir/src/graph.rs — add alongside schedule_connected_nodes()

/// Returns (schedule_position, &SfgNode) pairs for connected nodes in topological order.
///
/// Position is the index within the connected schedule (0-based). Synthetic placeholder
/// nodes (unconnected gain nodes from lower_with_process) are excluded.
///
/// Used by codegen to derive indexed state field names (n{pos}_biquad_x1_l) and
/// named bus variables (n{pos}_out_l) for collision-free multi-instance support.
pub fn schedule_connected_nodes_indexed(&self) -> Vec<(usize, &SfgNode)> {
    self.schedule()
        .into_iter()
        .filter(|&idx| {
            self.dag.edges(idx).next().is_some()
                || self.dag.edges_directed(idx, petgraph::Direction::Incoming).next().is_some()
        })
        .map(|idx| {
            self.dag.node_weight(idx)
                .expect("schedule() returned invalid NodeIndex")
        })
        .enumerate()
        .collect()
}
```

### State field emission with indexed names

```rust
// In emit_plugin_phase4(), building state_fields:
// Instead of flat: state_fields.push_str("    biquad_x1_l: f32,\n");
// Use indexed:
for (pos, node) in &indexed_nodes {
    match node {
        SfgNode::Filter(_) => {
            let p = pos;
            state_fields.push_str(&format!("    n{p}_biquad_x1_l: f32,\n"));
            state_fields.push_str(&format!("    n{p}_biquad_x2_l: f32,\n"));
            // ... etc
        }
        SfgNode::Delay(_) => {
            state_fields.push_str(&format!("    n{p}_delay_buf_l: Vec<f32>,\n"));
            // ...
        }
        _ => {}
    }
}
```

### Regression guard test structure

```rust
// In crates/sequins-codegen/tests/snapshots.rs

fn emit_from_fixture(fixture_name: &str) -> String {
    let path = format!(
        "{}/../../tests/fixtures/{}",
        env!("CARGO_MANIFEST_DIR"),
        fixture_name
    );
    let src = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("Cannot read fixture {fixture_name}: {e}"));
    let (typed_opt, bag) = sequins_types::check(&src, fixture_name);
    assert!(
        !bag.has_errors(),
        "fixture {fixture_name} has type errors: {:?}",
        bag.diagnostics()
    );
    let typed = typed_opt.unwrap();
    let graph = sequins_ir::lower(&typed, fixture_name);
    sequins_codegen::emit_plugin(&graph)
}

#[test]
fn test_qual01_gain_fixture_byte_identical() {
    // QUAL-01: gain.sqns must produce byte-identical output after all v1.1 changes.
    // This snapshot is the ground truth. Any change to this snap requires explicit review.
    let output = emit_from_fixture("gain.sqns");
    insta::assert_snapshot!("qual01_gain_fixture", output);
}

#[test]
fn test_qual01_osc_adsr_fixture_byte_identical() {
    // QUAL-01: osc_adsr.sqns must produce byte-identical output after all v1.1 changes.
    let output = emit_from_fixture("osc_adsr.sqns");
    insta::assert_snapshot!("qual01_osc_adsr_fixture", output);
}
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| DefaultHasher for VST3 class ID | FNV-1a (FnvHasher) | Phase 3 | Stable across Rust toolchain versions |
| Flat SFG struct | petgraph StableDiGraph | Phase 3 | Enables topological sort, cycle detection |
| No process blocks | `lower_with_process()` / `lower_gain_only()` dispatch | Phase 4 | Backward compat maintained |
| Flat state field names | **[Phase 6 target]** indexed names `n{pos}_*` | Phase 6 | Enables multiple instances of same node type |
| Single `signal_l`/`signal_r` bus | **[Phase 6 target]** `n{pos}_out_l`/`n{pos}_out_r` per node | Phase 6 | Required foundation for Phase 7 parallel routing |

**Deprecated/outdated in Phase 6:**
- Flat `biquad_x1_l`, `biquad_x2_l`, etc. (replaced by indexed versions)
- `schedule_connected_nodes()` returning `Vec<&SfgNode>` — still useful for has_filter/has_delay detection, but codegen iteration needs the indexed version

---

## Open Questions

1. **Does the gain plugin process body (Phase 3 path) need named-bus treatment?**
   - What we know: The gain plugin path uses `emit_process_body()` which emits `for channel_samples in buffer.iter_samples() { let gain = ...; for sample in channel_samples { *sample *= gain; } }` — no `signal_l`/`signal_r` at all.
   - What's unclear: Whether this path should be aligned to named-bus format.
   - Recommendation: Leave Phase 3 gain path completely unchanged. It uses the per-channel-sample nih-plug idiom which is correct and different from Phase 4's stereo pair idiom. QUAL-01 regression guard locks this output.

2. **Should `schedule_connected_nodes_indexed()` replace `schedule_connected_nodes()` entirely?**
   - What we know: `schedule_connected_nodes()` is called in two places in `emit.rs` — once for has_filter/has_delay detection (line ~194) and once for process body iteration (line ~617). The has_filter detection doesn't need positions.
   - What's unclear: Whether it's cleaner to have one method or two.
   - Recommendation: Add `schedule_connected_nodes_indexed()` as a new method; keep `schedule_connected_nodes()` for the has_* detection pattern. Two clear-intent methods.

3. **Will the fixture tests need absolute paths or can relative paths work?**
   - What we know: `env!("CARGO_MANIFEST_DIR")` is evaluated at compile time and is always the crate directory regardless of test runner behavior.
   - What's unclear: Nothing — `CARGO_MANIFEST_DIR` is the right approach.
   - Recommendation: Use `env!("CARGO_MANIFEST_DIR")` in all fixture path construction.

4. **Do the `osc_adsr.sqns` fixture tests need to work end-to-end through `sequins build`?**
   - What we know: `sequins build` on `osc_adsr.sqns` requires a full cargo build of the generated plugin, which is slow (~minutes) and not suitable for unit tests.
   - What's unclear: Whether QUAL-01 requires end-to-end build or just codegen output comparison.
   - Recommendation: QUAL-01 is satisfied by `emit_plugin()` byte-identical output comparison in the snapshot test. The full `sequins build` path is covered by Phase 5 end-to-end verification and doesn't need to repeat here. The byte-identical claim is about the generated Rust source, not the compiled `.vst3` binary.

---

## Execution Sequence

Phase 6 must be executed in this order to keep tests green throughout:

1. **Task 1: Regression guard** — Add `test_qual01_gain_fixture_byte_identical` and `test_qual01_osc_adsr_fixture_byte_identical`. Run `INSTA_UPDATE=always cargo test` to create snapshots. Verify snapshots are correct by inspection. All other tests must remain green.

2. **Task 2: Add `schedule_connected_nodes_indexed()` to `SfgGraph`** — New method in `graph.rs`. Unit tests for the new method. All existing tests still green.

3. **Task 3: State field indexing** — Replace flat state field emission in `emit_plugin_phase4()` with indexed names. Update all snapshot tests that show state fields. Regression guard (Task 1) must stay green — gain plugin has no state fields so its snapshot is unchanged. `osc_adsr.sqns` has state fields so its snapshot will change; this is expected and must be reviewed carefully.

4. **Task 4: Named-bus signal variables** — Replace `signal_l`/`signal_r` with `n{pos}_out_l`/`n{pos}_out_r` in `emit_process_from_sfg()`. Update process-body snapshot tests. Regression guard for gain plugin unchanged (Phase 3 path untouched). `osc_adsr.sqns` snapshot changes; review diff.

5. **Task 5: Two-filter collision test** — Add a test that creates a plugin with two filters in one process block and verifies (a) no Rust compile error in the generated source (at least: no duplicate field names in the emitted struct), and (b) state fields are `n{a}_biquad_*` and `n{b}_biquad_*` with different indices.

---

## Sources

### Primary (HIGH confidence)

Direct codebase inspection:
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/src/emit.rs` — full codegen implementation
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/graph.rs` — SfgGraph, schedule methods
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/lower.rs` — IR lowering
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/tests/snapshots.rs` — existing test structure
- `/Users/lexchristopherson/Developer/projects/rust-plugin/tests/fixtures/gain.sqns` — QUAL-01 fixture
- `/Users/lexchristopherson/Developer/projects/rust-plugin/tests/fixtures/osc_adsr.sqns` — QUAL-01 fixture
- `/Users/lexchristopherson/Developer/projects/rust-plugin/.planning/REQUIREMENTS.md` — QUAL-01 definition
- `/Users/lexchristopherson/Developer/projects/rust-plugin/.planning/STATE.md` — architecture decisions

Context7 `/mitsuhiko/insta` — snapshot testing workflow confirmed: `INSTA_UPDATE=always cargo test` creates/updates `.snap` files; subsequent `cargo test` fails on diff.

---

## Metadata

**Confidence breakdown:**
- Regression guard implementation: HIGH — existing insta infrastructure; pattern is established in the codebase
- State field indexing: HIGH — mechanical rename; position comes from `enumerate()` on existing `schedule_connected_nodes()`
- Named-bus refactor: HIGH — algorithmic pattern is clear; main complexity is Output node predecessor reference
- Snapshot update workflow: HIGH — established workflow in this codebase already

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (stable codebase; no external libraries changing)
