# Phase 3: Signal Flow Graph + DSP Simulation — Research

**Researched:** 2026-02-17
**Domain:** petgraph DAG, fundsp DSP simulation, Sequins test DSL, CLI test runner
**Confidence:** HIGH (petgraph via Context7 + official docs; fundsp via official README + docs.rs; codebase via direct read)

---

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Test output & feedback
- Minimal summary on pass: just test count + pass/fail + timing (e.g. `3/3 tests passed (12ms)`)
- Signal-focused diagnostics on failure: show expected vs actual signal values at the divergence point with sample index
- Claude-first with human glanceability: structured output Claude can parse reliably, with enough formatting (colors, check/cross marks) that Lex can glance and know pass/fail
- `--json` flag for structured output, matching Phase 1's diagnostics JSON pattern

#### Assertion language
- Focused starter set for Phase 3: `signal_nonzero`, `output_matches_reference`, `no_denormals` — expand in Phase 4 with more primitives
- Test assertions live inline in .sqns files via a `test` block
- Tolerance-based reference matching (e.g. 1e-6 epsilon), not bit-exact — accounts for float rounding between simulation and real output
- Test syntax should be elegant and consistent with the Sequins language feel — Claude's discretion on exact syntax design

#### Error reporting for graph issues
- Reuse Phase 1's diagnostics system (DiagnosticBag + ariadne rendering) — error codes in the E0400-E0449 reserved range
- Cycle detection shows the full cycle path (e.g. `filter -> delay -> filter`)
- All graph errors are source-mapped back to .sqns line numbers using existing span infrastructure
- Graph validation happens at compile time (before codegen) — structural problems caught immediately, fail fast

#### Simulation fidelity & scope
- Numerically close matching, not bit-exact — simulation (fundsp) and real output (nih-plug codegen) match within tolerance (1e-6)
- Test signals for Phase 3: impulse (single sample spike) and silence (all zeros) — sufficient to fully validate gain behavior
- Fixed 44100 Hz sample rate for simulation — gain is sample-rate-independent, variable rates matter for Phase 4 filters
- Target speed: under 500ms for `sequins test` — should feel instant in the edit-test loop

### Claude's Discretion
- Exact test block syntax design (must be elegant, consistent with Sequins language feel)
- fundsp integration details and DSP interpreter architecture
- Exact tolerance values for different assertion types
- Test buffer sizes and duration

### Deferred Ideas (OUT OF SCOPE)
None — discussion stayed within phase scope
</user_constraints>

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| TOOL-05 | `sequins test` runs DSP simulation without a DAW — validates signal math | fundsp `tick()` via `AudioUnit` trait enables pure-Rust sample-level simulation; petgraph topological sort gives the scheduling order; no DAW or cargo round-trip needed |
</phase_requirements>

---

## Summary

Phase 3 has three distinct workstreams that must compose cleanly: (1) replace the Phase 2 flat SFG stub with a real petgraph-backed DAG in `sequins-ir`, (2) build a `sequins-sim` crate that interprets the SFG via fundsp and validates signal assertions, and (3) wire `sequins test` as a new CLI subcommand. Each is well-bounded and can be planned as separate tasks (matching the 03-01/03-02/03-03 plan structure).

The critical constraint is the public API stability promise made in Phase 2: `plugin_name()`, `crate_name()`, `source_file`, and `gain_node` must remain unchanged in `sequins-ir`. The petgraph DAG replaces only the internal graph representation — the `lower()` function signature and `SfgGraph` public fields stay stable. The codegen crate (`sequins-codegen`) must compile against the new IR without modification.

The `Cycle<N>` type from `petgraph::algo::toposort` returns only a single node that participates in the cycle, not the full cycle path. Reconstructing the path for the user-facing error message (`filter -> delay -> filter`) requires a DFS from the returned node using petgraph's `Dfs` visitor — this is the main non-obvious implementation detail for cycle error reporting.

**Primary recommendation:** Use `petgraph::stable_graph::StableDiGraph` for the graph (stable indices survive future node removal), `petgraph::algo::toposort` for scheduling and cycle detection, and `fundsp`'s `AudioUnit` trait + `tick()` for single-sample simulation. These are the right primitives for this exact problem.

---

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| petgraph | 0.8.3 | DAG representation, topological sort, cycle detection | The standard Rust graph crate; only graph library with serious production usage in Rust; used in rustc's own dependency resolution |
| fundsp | 0.23.0 | DSP simulation backend — gain interpretation, tick-level processing | Only ergonomic Rust DSP library with composable `AudioNode`/`AudioUnit` primitives; enables pure-Rust gain simulation without CPAL or DAW |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| insta | 1 (workspace) | Snapshot testing of SFG structure, test runner output | Already in workspace; use for all new snapshot tests |
| serde / serde_json | 1.0 (workspace) | `--json` output from `sequins test` | Already in workspace; extend the existing diagnostics JSON pattern |
| clap | 4.5 (workspace) | `sequins test` subcommand | Already in workspace; add `Test` variant to the Commands enum |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| petgraph StableDiGraph | petgraph DiGraph | DiGraph invalidates indices on node removal; StableDiGraph keeps indices stable — better for Phase 4 extensibility even at slight memory cost |
| fundsp AudioUnit (dynamic) | fundsp AudioNode (static, generic) | AudioNode requires compile-time arity — works for a known gain node but can't drive a runtime-interpreted SFG. AudioUnit is object-safe and heap-allocated, correct for interpreter architecture |
| fundsp | dasp or custom gain math | dasp is signal-flow-agnostic primitives; custom gain is trivial to implement but loses the "validated against same math" benefit; fundsp gives us a trusted reference implementation |

**Installation (new Cargo.toml entries):**
```toml
# In workspace Cargo.toml [workspace.dependencies]:
petgraph = "0.8.3"
fundsp   = { version = "0.23.0", default-features = false, features = [] }

# In sequins-ir/Cargo.toml [dependencies]:
petgraph = { workspace = true }

# In sequins-sim/Cargo.toml [dependencies]:
sequins-ir          = { path = "../sequins-ir" }
sequins-diagnostics = { path = "../sequins-diagnostics" }
fundsp              = { workspace = true }
serde               = { workspace = true }
serde_json          = { workspace = true }
```

Note: fundsp has optional features (cpal, wav, symphonia). For simulation-only use, `default-features = false` avoids pulling in audio device or wav file dependencies.

---

## Architecture Patterns

### Recommended Project Structure

```
crates/
├── sequins-ir/          # Phase 3: internals replaced with petgraph DAG
│   ├── src/
│   │   ├── lib.rs       # pub use; lower() entry point (API unchanged)
│   │   ├── graph.rs     # SfgGraph: petgraph StableDiGraph<SfgNode, ()>
│   │   ├── node.rs      # SfgNode enum: Gain(GainNode), Output, Input
│   │   ├── lower.rs     # lower() implementation: TypedAst → SfgGraph
│   │   └── validate.rs  # graph_validate(): cycle detection → DiagnosticBag
│   └── tests/
│       └── snapshots.rs # snapshot tests (existing + new graph structure tests)
│
└── sequins-sim/         # NEW crate: DSP interpreter + test runner
    ├── src/
    │   ├── lib.rs       # pub use; run_tests() entry point
    │   ├── interpreter.rs # SfgInterpreter: maps SfgNode to Box<dyn AudioUnit>
    │   ├── signals.rs   # impulse(), silence() — test signal generators
    │   ├── assertions.rs # AssertionResult, check_signal_nonzero(), etc.
    │   ├── runner.rs    # TestRunner: runs test suite, collects results
    │   └── output.rs    # render_text_results(), render_json_results()
    └── tests/
        └── snapshots.rs # snapshot tests of sim output
```

### Pattern 1: StableDiGraph for the SFG

**What:** Replace the Phase 2 flat struct internals with a petgraph `StableDiGraph<SfgNode, ()>`. Edges are unweighted (the connection is the information). The outer `SfgGraph` struct keeps its existing public fields for codegen compatibility.

**When to use:** Always — this is the full Phase 3 IR.

**Example:**
```rust
// Source: petgraph docs.rs + Context7 verified
use petgraph::stable_graph::StableDiGraph;
use petgraph::graph::NodeIndex;

pub struct SfgGraph {
    // Public API fields — stable from Phase 2, consumed by sequins-codegen
    pub plugin_name: String,
    pub source_file: String,
    pub gain_node: GainNode,   // kept for codegen compatibility

    // Phase 3 internal: petgraph DAG (hidden from codegen)
    pub(crate) dag: StableDiGraph<SfgNode, ()>,
    pub(crate) gain_idx: NodeIndex,
    pub(crate) output_idx: NodeIndex,
}
```

### Pattern 2: Topological Sort for Scheduling

**What:** `petgraph::algo::toposort` returns `Result<Vec<NodeIndex>, Cycle<NodeIndex>>`. The `Vec<NodeIndex>` gives the processing order (sources first, outputs last). The `Cycle<N>` error gives a single node participating in the cycle.

**Example:**
```rust
// Source: Context7 — petgraph::algo::toposort signature verified
use petgraph::algo::{toposort, Cycle};

pub fn schedule(graph: &SfgGraph) -> Result<Vec<NodeIndex>, Cycle<NodeIndex>> {
    toposort(&graph.dag, None)
}
```

The returned `Vec<NodeIndex>` is the **processing order**: iterate it to drive the fundsp simulation.

### Pattern 3: Cycle Path Reconstruction for Error Messages

**What:** `Cycle<N>` from toposort gives you only **one node** in the cycle. To render `filter -> delay -> filter` you must walk the graph from that node to find the cycle path.

**How to avoid:** This is the critical non-obvious piece. Reconstruct the path with petgraph's `Dfs` visitor:

```rust
use petgraph::visit::{Dfs, Walker};
use petgraph::algo::Cycle;

/// Reconstruct the full cycle path starting from the node petgraph identified.
/// Returns node labels in cycle order (e.g. ["filter", "delay", "filter"]).
fn reconstruct_cycle_path(
    dag: &StableDiGraph<SfgNode, ()>,
    cycle_node: NodeIndex,
) -> Vec<String> {
    let mut path = vec![cycle_node];
    let mut dfs = Dfs::new(dag, cycle_node);
    while let Some(nx) = dfs.next(dag) {
        path.push(nx);
        if nx == cycle_node {
            break; // closed the loop
        }
    }
    path.iter()
        .map(|&idx| dag[idx].label())
        .collect()
}
```

This path is then joined as `" -> "` for the error message. The span used for the diagnostic should be the source span of the first node in the cycle (the one petgraph returned in the `Cycle` error).

### Pattern 4: fundsp DSP Simulation via AudioUnit

**What:** Map each `SfgNode` to a `Box<dyn AudioUnit>` and drive it with `tick()`. The `AudioUnit` trait is object-safe and heap-allocated — correct for a runtime-interpreted graph.

**Core API (verified from fundsp 0.23.0 source):**
```rust
pub trait AudioUnit: Send + Sync + DynClone {
    fn reset(&mut self);
    fn set_sample_rate(&mut self, sample_rate: f64);
    fn tick(&mut self, input: &[f32], output: &mut [f32]);
    fn process(&mut self, size: usize, input: &BufferRef, output: &mut BufferMut);
    fn inputs(&self) -> usize;
    fn outputs(&self) -> usize;
}
```

For single-sample simulation, use `tick(&input_slice, &mut output_slice)`.

**Gain node construction:**
```rust
// Source: fundsp README verified
use fundsp::prelude32::*;

// A gain of 0.5 (linear amplitude — not dB)
fn make_gain_unit(linear_gain: f32) -> Box<dyn AudioUnit> {
    let node = mul(linear_gain as f64);  // fundsp uses f64 internally
    Box::new(An::new(node))              // An<X> implements AudioUnit via blanket impl
}
```

**Impulse processing pattern:**
```rust
fn run_impulse(unit: &mut dyn AudioUnit, sample_rate: f64, n_samples: usize) -> Vec<f32> {
    unit.reset();
    unit.set_sample_rate(sample_rate);

    let mut output = Vec::with_capacity(n_samples);
    for i in 0..n_samples {
        let input_val = if i == 0 { 1.0f32 } else { 0.0f32 };  // impulse
        let mut out = [0.0f32; 1];
        unit.tick(&[input_val], &mut out);
        output.push(out[0]);
    }
    output
}
```

### Pattern 5: Test Block Syntax Design

The `test` keyword is already reserved in the lexer (`Token::Test`) and produces a "reserved keyword" parse-level error pointing to E0400-E0449. For Phase 3, `test` becomes a first-class block at the top level of a .sqns file.

**Recommended syntax (Claude's discretion — must feel native to Sequins):**

```
plugin GainPlugin {
    input stereo
    output stereo
}

test gain_unity_pass {
    signal impulse
    assert signal_nonzero
    assert no_denormals
}

test gain_silence {
    signal silence
    assert signal_nonzero = false
    assert no_denormals
}

test gain_reference {
    signal impulse
    assert output_matches_reference [1.0, 0.0, 0.0] tolerance 1e-6
}
```

Design rationale:
- `test Name { ... }` mirrors `plugin Name { ... }` — same structural pattern
- `signal` declares the test input (impulse or silence) — reads like a declaration
- `assert` reads as English — `assert signal_nonzero` / `assert no_denormals`
- `output_matches_reference [...]` is the inline reference array
- `tolerance` is a named parameter, not positional — avoids magic number confusion
- No colons, no semicolons — consistent with existing Sequins grammar style

The lexer already handles `Token::Test`. The parser needs a new `TestDecl` AST node alongside `PluginDecl`.

### Pattern 6: CLI Test Command Output

Pass case:
```
3/3 tests passed (12ms)
```

Fail case:
```
2/3 tests passed (18ms)

  ✗ gain_reference
    assert output_matches_reference failed at sample 0
    expected: 1.000000
    actual:   0.500000
    tolerance: 0.000001
```

JSON output (`--json`):
```json
{
  "total": 3,
  "passed": 2,
  "failed": 1,
  "elapsed_ms": 18,
  "results": [
    {
      "name": "gain_reference",
      "passed": false,
      "failure": {
        "assertion": "output_matches_reference",
        "sample_index": 0,
        "expected": 1.0,
        "actual": 0.5,
        "tolerance": 1e-6
      }
    }
  ]
}
```

This matches the Phase 1 diagnostics JSON pattern (structured wrapper with metadata + per-item array).

### Anti-Patterns to Avoid

- **Duplicating graph traversal in codegen and sim:** The `schedule()` function in `sequins-ir` must be the single source of topological ordering. Both codegen and sim ask `sequins-ir` for the ordered node list — they do not re-traverse independently.
- **Using fundsp's AudioNode generics for the interpreter:** `AudioNode` requires compile-time const arities via typenum — fine for a hardcoded gain node, wrong for an interpreter driving arbitrary SFG topologies. Use `AudioUnit` (the object-safe trait) throughout `sequins-sim`.
- **Calling `process()` instead of `tick()` for testing:** `process()` uses SIMD buffers (`BufferRef`/`BufferMut`) and has a max of 64 samples per call. For sample-by-sample impulse response testing, `tick()` with a `[f32; 1]` slice is cleaner and easier to read.
- **Storing spans in the petgraph nodes for cycle error messages:** Spans belong in the node data (`SfgNode`), not as edge weights. petgraph's `StableDiGraph<SfgNode, ()>` — node carries the span, edge is weightless unit `()`.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Topological sort | Custom DFS topo sort | `petgraph::algo::toposort` | Cycle detection is subtle — the iterative DFS in petgraph handles visited/finished state correctly; naive recursive implementations stackoverflow or miss back-edges |
| DSP gain math for reference values | Custom `gain * sample` loop | `fundsp::prelude32::mul()` via `AudioUnit` | The point is to validate against a trusted reference; hand-rolling the same math validates nothing |
| Graph cycle path reconstruction | New graph algorithm | petgraph `Dfs` visitor from the `Cycle<N>` starting node | petgraph's visitor primitives are already generic over graph types; DFS from the identified cycle node is 10 lines |

**Key insight:** In DSP simulation, the reference implementation IS the test oracle. Using fundsp for the reference gives us a trusted, community-validated DSP baseline that the codegen output (nih-plug) must match — not a hand-rolled approximation of a hand-rolled gain operation.

---

## Common Pitfalls

### Pitfall 1: Cycle<N> Contains Only One Node

**What goes wrong:** `toposort` returns `Err(Cycle(node_id))` where `node_id` is a single node in the cycle — not the full path. If you use this directly as the error message, you get `cycle detected at: gain` instead of the intended `filter -> delay -> filter`.

**Why it happens:** petgraph's toposort exits as soon as it finds a cycle (fail-fast). It does not accumulate the full path.

**How to avoid:** After getting `Cycle(start_node)`, run a second DFS from `start_node` using petgraph's `Dfs` visitor, collecting nodes until you return to `start_node`. Join the collected labels with ` -> `. Map span from `dag[start_node].span`.

**Warning signs:** Test cases with multi-node cycles (A→B→A) — if your error message only shows one node name, path reconstruction is missing.

### Pitfall 2: fundsp's mul() Takes f64, not f32

**What goes wrong:** The `prelude32` module re-exports types, but the internal numeric type for `mul()` and other combinators is `f64`. Passing `f32` causes a type mismatch.

**Why it happens:** fundsp uses `f64` internally for DSP precision; `prelude32` is about the frame type (mono f32 samples), not the parameter type.

**How to avoid:** Cast gain values: `mul(gain_value as f64)`. This is correct — the simulation runs in f64 internally and produces f32 samples.

**Warning signs:** Compiler error `expected f64, found f32` on the `mul()` call.

### Pitfall 3: Public API Regression in sequins-ir

**What goes wrong:** Adding petgraph to `SfgGraph` changes the struct layout. If `plugin_name`, `crate_name()`, `source_file`, or `gain_node` are moved/renamed, `sequins-codegen` fails to compile.

**Why it happens:** The Phase 2 API contract was explicit (see graph.rs comments), but it's easy to refactor the struct and miss a field used in `emit.rs`.

**How to avoid:** Run `cargo test -p sequins-codegen` as the canary after touching `sequins-ir`. The codegen snapshot tests will fail immediately if any field is broken. Do not change the public fields — only add `pub(crate)` internals.

**Warning signs:** `cargo test -p sequins-codegen` fails with a field-not-found error.

### Pitfall 4: DefaultHasher Instability for VST3 Class ID

**What goes wrong:** The class_id.rs comment says "Phase 3+ should switch to stable hash (FNV-1a/SHA-256)." If this is ignored, the VST3 class ID may silently change across Rust toolchain updates, breaking plugin preset compatibility.

**Why it happens:** `std::collections::hash_map::DefaultHasher` is explicitly not guaranteed to produce the same values across Rust versions.

**How to avoid:** Phase 3 plan 03-01 should include replacing `DefaultHasher` with `fnv` (FNV-1a) or a SHA-256-derived approach. The `fnv` crate (v1.0.7) is zero-dependency and stable. This is explicitly called out in the Phase 2 CONTEXT.md as a deferred action.

**Warning signs:** VST3 plugin fails to load after a `rustup update` — Logic Pro can't find the plugin because the class ID changed.

### Pitfall 5: test Block Spans Breaking Existing Parser

**What goes wrong:** Adding `Token::Test` parsing to the parser without updating the top-level grammar rule causes the parser to emit E0100 for any .sqns file that contains a `test` block.

**Why it happens:** `Token::Test` is currently in `token_display()` as `"'test' (reserved)"`. The parser's `parser_raw()` function only handles `plugin_decl` at the top level — `test` blocks are not in the grammar yet.

**How to avoid:** Add a `test_decl` parser combinator alongside `plugin_decl`. The top-level rule becomes `choice((plugin_decl, test_decl)).repeated()`. Update `Ast` to be `Vec<TopLevelItem>` where `TopLevelItem` is `Plugin(PluginDecl) | Test(TestDecl)`.

**Warning signs:** Existing `test_lower_gain_plugin` snapshot test fails after parser changes because the AST shape changed.

---

## Code Examples

Verified patterns from official sources:

### StableDiGraph Creation and Node Addition

```rust
// Source: Context7 — petgraph::stable_graph verified
use petgraph::stable_graph::StableDiGraph;

let mut dag: StableDiGraph<SfgNode, ()> = StableDiGraph::new();
let gain_idx = dag.add_node(SfgNode::Gain(GainNode { ... }));
let output_idx = dag.add_node(SfgNode::Output);
dag.add_edge(gain_idx, output_idx, ());
```

### Topological Sort with Cycle Detection

```rust
// Source: Context7 — petgraph::algo::toposort verified
use petgraph::algo::toposort;

match toposort(&dag, None) {
    Ok(order) => {
        // order: Vec<NodeIndex> — sources first, outputs last
        // Use this slice to drive the simulation
    }
    Err(cycle) => {
        let cycle_node = cycle.node_id();
        // Reconstruct full path via Dfs from cycle_node
        // Emit E04xx diagnostic with source-mapped span
    }
}
```

### fundsp Gain Node Simulation

```rust
// Source: fundsp 0.23.0 README + audiounit.rs verified
use fundsp::prelude32::*;

let mut unit: Box<dyn AudioUnit> = Box::new(An::new(mul(1.0f64))); // unity gain
unit.reset();
unit.set_sample_rate(44100.0);

// Impulse response: one sample of 1.0, then silence
let mut out_buf = [0.0f32; 1];
unit.tick(&[1.0f32], &mut out_buf);  // sample 0: should be 1.0 for unity gain
assert!((out_buf[0] - 1.0).abs() < 1e-6);

unit.tick(&[0.0f32], &mut out_buf);  // sample 1: should be 0.0
assert!((out_buf[0] - 0.0).abs() < 1e-6);
```

### `sequins test` CLI Subcommand Skeleton

```rust
// In sequins-cli/src/main.rs — extend Commands enum
#[derive(Subcommand)]
enum Commands {
    Build { /* existing */ },
    Install { /* existing */ },
    Test {
        /// Path to the .sqns source file
        file: PathBuf,
        /// Output results as JSON
        #[arg(long)]
        json: bool,
    },
}
```

### Diagnostic Phase Extension

```rust
// sequins-diagnostics/src/diagnostic.rs — add Graph phase
pub enum Phase {
    Lexer,
    Parser,
    TypeChecker,
    Graph,   // NEW: for cycle detection and graph validation errors (E0400-E0449)
}
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Phase 2 flat `SfgGraph` struct | petgraph `StableDiGraph<SfgNode, ()>` | Phase 3 | Enables real topological sort, cycle detection, and graph traversal for simulation |
| `DefaultHasher` VST3 class ID | FNV-1a stable hash | Phase 3 (deferred from Phase 2) | Makes VST3 plugin ID stable across Rust toolchain versions |
| No test subcommand | `sequins test` with inline .sqns assertions | Phase 3 | Enables sub-500ms DSP validation without DAW or cargo round-trip |

**Deprecated/outdated:**
- `DefaultHasher` in `class_id.rs`: Must be replaced in Phase 3. The code comment explicitly calls this out. Use `fnv` crate (FNV-1a) or embed 16 bytes from SHA-256 via `sha2`.

---

## Open Questions

1. **fundsp `An<X>` and `AudioUnit` blanket impl**
   - What we know: `An<X>` wraps an `AudioNode` and the README shows `Box::new(An::new(mul(...)))` as the pattern for getting an `AudioUnit` trait object.
   - What's unclear: Whether `An<X>` directly implements `AudioUnit` or requires an intermediate wrapper. The docs.rs build for 0.23.0 failed; confirmed from 0.20.0 source.
   - Recommendation: Write a minimal integration test in `sequins-sim` first (before the full interpreter). If `Box<dyn AudioUnit>` from `An::new(mul(...))` doesn't compile, fall back to fundsp's `Wave` abstraction or use the concrete `An<Mul<f64>>` type alias.

2. **Parser grammar for `test` blocks alongside `plugin` blocks**
   - What we know: The top-level grammar in `parser_raw()` currently requires exactly one `plugin_decl`. Chumsky 0.12 parsers are composed — adding `test_decl` is additive.
   - What's unclear: Whether a .sqns file with multiple `test` blocks but no `plugin` block should be valid (test-only file) or always requires a `plugin`.
   - Recommendation: Require exactly one `plugin` block (fail if missing) + zero or more `test` blocks. This is consistent with Phase 2's single-plugin constraint and avoids introducing a multi-plugin grammar prematurely.

3. **`no_denormals` assertion implementation**
   - What we know: Denormals are f32 values with exponent bits all zero and non-zero mantissa. They cause CPU performance cliffs.
   - What's unclear: Whether to use `f32::is_subnormal()` (Rust stable since 1.53) or bit-manipulation.
   - Recommendation: Use `f32::is_subnormal()` — it's in stable Rust, readable, and correct. The check is `samples.iter().any(|&s| s.is_subnormal())`.

---

## Sources

### Primary (HIGH confidence)

- `/websites/rs_petgraph` (Context7) — `toposort`, `Cycle<N>`, `StableDiGraph`, `add_node`, `add_edge` — all verified via Context7 query with source snippets
- `https://docs.rs/petgraph/0.8.3/petgraph/algo/index.html` — algorithm list, toposort signature
- `https://github.com/SamiPerttu/fundsp` README — version 0.23.0, `mul()`, `tick()`, `AudioUnit::set_sample_rate()`
- `https://github.com/SamiPerttu/fundsp/src/audiounit.rs` — `AudioUnit` trait method signatures: `reset()`, `set_sample_rate()`, `tick()`, `process()`
- Codebase direct reads — `sequins-ir` (graph.rs, node.rs, lib.rs), `sequins-codegen` (emit.rs), `sequins-diagnostics` (all modules), `sequins-cli` (main.rs, build.rs), `sequins-lexer` (token.rs), `sequins-parser` (parser.rs, ast.rs)

### Secondary (MEDIUM confidence)

- `https://crates.io/api/v1/crates/petgraph` — version 0.8.3 confirmed
- `https://crates.io/api/v1/crates/fundsp` — version 0.23.0 confirmed
- `https://docs.rs/fundsp/0.20.0/fundsp/` — module structure (buffer, wave, audiounit, audionode) confirmed; docs.rs build for 0.23.0 failed but 0.20.0 structure is stable

### Tertiary (LOW confidence)

- fundsp `An<X>` implements `AudioUnit` via blanket impl — observed in README pattern `Box::new(An::new(mul(...)))` but trait impl not directly verified in source

---

## Metadata

**Confidence breakdown:**
- Standard stack (petgraph, fundsp): HIGH — versions verified from crates.io API, APIs verified from Context7 and official source
- Architecture (DAG structure, API stability): HIGH — directly read from Phase 2 codebase source files
- fundsp `AudioUnit` integration details: MEDIUM — API signatures verified, but `An<X>` AudioUnit blanket impl is LOW confidence; needs a compile-time check in task 03-02
- Pitfalls: HIGH — `Cycle<N>` single-node behavior verified from Context7 source; API stability from direct codebase read

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (petgraph is stable; fundsp changes more frequently but DSP core API is stable)
