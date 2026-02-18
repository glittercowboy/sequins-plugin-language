# Phase 8: Feedback Mechanism - Research

**Researched:** 2026-02-17
**Domain:** DSP feedback routing, algebraic loop detection, DC blocker auto-insertion, petgraph edge types
**Confidence:** HIGH — all findings derived from direct codebase inspection + prior architecture research

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| ROUTE-05 | Plugin can route signal through a feedback path with compiler-enforced 1-sample delay | New `feedback {}` syntax in parser; `SfgNode::Feedback` in IR; codegen emits prev-cycle state fields; validated by delay-with-feedback fixture + sim test |
| ROUTE-06 | Feedback path without a delay produces a compile error (prevents algebraic loops) | `validate_feedback_loops()` in `validate.rs`; emits E0321 when a feedback path cycle contains no `SfgNode::Delay`; new fixture triggers the error |
| COMP-01 | Compiler auto-inserts DC blocker after waveshaper and feedback paths when not explicitly present, with a warning | `validate_dc_blocker()` pass in `validate.rs`; detects feedback/waveshaper node without a DC blocker successor; emits a warning and mutates the graph to insert `SfgNode::DcBlocker` before codegen |

</phase_requirements>

---

## Summary

Phase 8 adds a single new language feature — feedback paths — along with two compiler enforcement rules. There are three independent technical problems that must be solved in order.

**Problem 1 (ROUTE-05, ROUTE-06): Feedback routing without breaking petgraph toposort.** Feedback in DSP is a cycle, but petgraph's `toposort` panics on any cycle. The locked architectural decision from the Roadmap v1.1 is: use `EdgeKind::Signal | EdgeKind::Feedback` on `StableDiGraph<SfgNode, EdgeKind>` edges. Feedback edges are excluded from toposort; the DAG remains acyclic for scheduling. The `graph_validate()` cycle detection must be updated to allow cycles where every back-edge is `EdgeKind::Feedback`. A cycle where any back-edge is `EdgeKind::Signal` is still E0500. A feedback cycle where the path contains no `SfgNode::Delay` node is E0321.

**Problem 2 (COMP-01): DC blocker auto-insertion.** The compiler must detect when a feedback path or waveshaper node exists without a DC blocker and insert one automatically with a warning. This is a pure graph analysis pass — scan for `SfgNode::Feedback` nodes without a `SfgNode::DcBlocker` in their downstream path. The DC blocker coefficient is sample-rate-derived: `1.0 - (2.0 * PI * 5.0 / sample_rate)` — not hardcoded 0.995 (locked decision from Roadmap v1.1). COMP-01 also covers waveshaper (Phase 9 primitive), but since waveshaper doesn't exist yet in Phase 8, the DC blocker check for waveshaper is a stub that will be fully exercised in Phase 9.

**Problem 3 (sim + codegen): Stateful feedback across process() boundaries.** The Delay node already demonstrates the required pattern: a ring buffer stored as a plugin struct field, written at end of one call, read at start of the next. The feedback node reads from a `{bus_name}_fb_prev_l/r: f32` field (initialized to 0.0), writes to `{bus_name}_fb_l/r` at end of the sample loop, which becomes the next call's prev value. This produces the enforced 1-sample delay — the output of sample N is fed into sample N+1, never into sample N itself.

**Primary recommendation:** Three task groups — (A) EdgeKind IR change + ROUTE-06 algebraic loop validation, (B) feedback syntax + codegen + sim for ROUTE-05, (C) DC blocker auto-insertion for COMP-01. Do Group A first because the EdgeKind change touches the `StableDiGraph` type signature and requires updating `graph_validate()` before any feedback syntax is useful.

---

## Standard Stack

### Core (already in workspace — no new deps needed)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `petgraph` | `0.8` (workspace) | `StableDiGraph<SfgNode, EdgeKind>` — feedback edges excluded from toposort | Already used; changing edge type from `()` to `EdgeKind` is a type-system change, not a new dep |
| `chumsky` | `0.12` (workspace) | Parser for `feedback {}` block syntax | Already used for all parser work |
| `indoc` | `2` (workspace) | `formatdoc!` for feedback state field + DC blocker code templates | Already used throughout codegen |
| `insta` | `1` (workspace) | Snapshot tests for feedback codegen and DC blocker warning | Already used throughout |
| `fundsp` | workspace | DC blocker simulation via `dcblock()` | Already in workspace — `dcblock()` is a fundsp node |

### No New Dependencies

Phase 8 requires zero new crate dependencies. All DSP patterns (ring buffer for delay, DC blocker IIR) are hand-rolled from arithmetic, not from a DSP library.

---

## Architecture Patterns

### Current Codebase State (Phase 7 complete)

```
StableDiGraph<SfgNode, ()>       ← edge type is unit — no edge metadata
graph_validate():                 ← rejects ALL cycles as E0500
schedule():                       ← petgraph toposort (panics on cycle)
SfgNode variants:                 ← Input, Output, Gain, Filter, Delay, Mix, Add, Multiply, Oscillator, Envelope
emit_process_from_sfg():          ← named buses n{pos}_out_l/r; predecessor position map
SfgInterpreter::simulate():       ← topological order; per-node signal map
```

### Target Codebase State (Phase 8 complete)

```
StableDiGraph<SfgNode, EdgeKind>  ← edge type carries Signal | Feedback distinction
EdgeKind { Signal, Feedback }     ← new enum in sequins-ir/src/graph.rs or node.rs
graph_validate():                 ← cycles with ALL Feedback back-edges = ALLOWED (ROUTE-05)
                                  ← cycles with any Signal back-edge = E0500 (unchanged)
validate_feedback_loops():        ← NEW: feedback cycle without Delay node → E0321 (ROUTE-06)
validate_dc_blocker():            ← NEW: Feedback/Waveshaper without DcBlocker → warning + auto-insert (COMP-01)
schedule():                       ← toposort on signal-edge-only graph (feedback edges excluded)
SfgNode::Feedback(FeedbackNode):  ← NEW: reads prev_l/r state fields; writes fb_l/r for next call
SfgNode::DcBlocker { span }       ← NEW: first-order IIR high-pass; auto-inserted by COMP-01
emit_process_from_sfg():          ← NEW arms for Feedback and DcBlocker
SfgInterpreter::simulate():       ← NEW: feedback state tracking; DcBlocker fundsp mapping
```

### Pattern 1: EdgeKind Change on StableDiGraph

**What:** Change `StableDiGraph<SfgNode, ()>` to `StableDiGraph<SfgNode, EdgeKind>` where `EdgeKind` distinguishes signal flow edges from feedback edges.

**Why:** petgraph's `toposort` fails on any cycle. Feedback paths create cycles. The only way to keep `toposort` working is to make feedback edges invisible to it. The cleanest approach: separate feedback edges from signal edges at the IR level so toposort can ignore them.

**EdgeKind enum:**

```rust
// In crates/sequins-ir/src/graph.rs (or node.rs)
/// Edge kind for the SFG DAG.
///
/// Signal edges represent zero-delay signal flow — used for toposort scheduling.
/// Feedback edges represent 1-sample-delayed feedback paths — excluded from toposort.
///
/// A cycle composed entirely of Feedback edges is valid (ROUTE-05).
/// A cycle with any Signal edge is an algebraic loop (E0500).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// Zero-delay signal flow edge. Used in topological scheduling.
    Signal,
    /// 1-sample-delayed feedback edge. Excluded from toposort.
    /// The 1-sample delay is enforced by validate_feedback_loops() (E0321).
    Feedback,
}
```

**Impact radius of the EdgeKind change:**

Every place that calls `dag.add_edge(a, b, ())` must change to `dag.add_edge(a, b, EdgeKind::Signal)`. Every place that iterates edges and assumes the weight is `()` must handle `EdgeKind`. The `predecessors()` and `schedule_connected_*()` methods must filter to Signal edges only for toposort purposes.

Files that must change:
- `crates/sequins-ir/src/graph.rs` — `SfgGraph` struct, all `dag.add_edge()` calls, `schedule()`, `predecessors()`
- `crates/sequins-ir/src/lower.rs` — all `dag.add_edge(prev_idx, idx, ())` calls → `dag.add_edge(..., EdgeKind::Signal)`
- `crates/sequins-ir/src/validate.rs` — `graph_validate()` cycle detection now needs to check whether cycle back-edges are Feedback kind; `validate_feedback_loops()` new function

**Toposort on signal-edges only:**

```rust
// In graph.rs — schedule() must filter to Signal edges for toposort:
pub fn schedule(&self) -> Vec<NodeIndex> {
    // Build a view of the graph with only Signal edges for toposort.
    // Feedback edges are excluded — they represent 1-sample-delayed paths.
    use petgraph::visit::{EdgeFiltered, IntoEdges};
    let signal_only = petgraph::visit::EdgeFiltered::from_fn(&self.dag, |e| {
        *e.weight() == EdgeKind::Signal
    });
    match petgraph::algo::toposort(&signal_only, None) {
        Ok(order) => order,
        Err(cycle) => panic!(
            "schedule() called on graph with a signal-edge cycle at node {:?}. \
             Call graph_validate() first. Feedback cycles (all-Feedback edges) are valid.",
            cycle.node_id()
        ),
    }
}
```

**predecessors() must also filter to Signal edges by default:**

```rust
// In graph.rs — predecessors() returns Signal-edge predecessors only
// (feedback predecessors are handled separately in the Feedback node codegen)
pub fn predecessors(&self, idx: NodeIndex) -> Vec<NodeIndex> {
    let mut preds: Vec<NodeIndex> = self.dag
        .edges_directed(idx, petgraph::Direction::Incoming)
        .filter(|e| *e.weight() == EdgeKind::Signal)
        .map(|edge| edge.source())
        .collect();
    preds.reverse(); // restore insertion order (FIFO)
    preds
}

/// Returns feedback-edge predecessors for a node.
/// Used by codegen to identify what feeds into a Feedback node.
pub fn feedback_predecessors(&self, idx: NodeIndex) -> Vec<NodeIndex> {
    let mut preds: Vec<NodeIndex> = self.dag
        .edges_directed(idx, petgraph::Direction::Incoming)
        .filter(|e| *e.weight() == EdgeKind::Feedback)
        .map(|edge| edge.source())
        .collect();
    preds.reverse();
    preds
}
```

### Pattern 2: SfgNode::Feedback — The 1-Sample Delay Source Node

**What:** A `Feedback` node is a DAG source (zero Signal predecessors). It reads from a plugin struct field holding the output of a named bus from the previous `process()` call. This preserves the 1-sample delay guarantee at the IR level.

**Key insight:** The Feedback node does NOT represent a cycle in the signal-edge graph. It is a source that happens to read state written by a downstream node's previous execution. The feedback loop is closed through plugin struct fields, not through DAG edges.

```rust
// In crates/sequins-ir/src/node.rs — new variant
/// A feedback source node — reads from the previous process() call's output.
///
/// Feedback paths produce a 1-sample delay:
///   - The output of sample N is stored in n{pos}_fb_prev_l/r at end of sample N.
///   - The Feedback node at sample N+1 reads n{pos}_fb_prev_l/r.
///
/// This keeps the SFG DAG acyclic (no signal-edge cycle) while enabling
/// true audio feedback routing (ROUTE-05).
///
/// The back-edge from the feedback bus to this node is stored as an
/// EdgeKind::Feedback edge in the DAG for validate_feedback_loops() to find
/// and verify the delay is present.
pub struct FeedbackNode {
    /// Name of the let binding that feeds back into this node.
    /// The node reads `self.n{fb_source_pos}_fb_prev_l/r` at the start of each sample.
    pub source_binding: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}
```

**DSL Syntax Design for ROUTE-05:**

The feedback syntax must:
1. Name a let binding as the feedback source
2. Allow the feedback signal to be used in a downstream chain
3. Be unambiguous from existing let bindings

The simplest approach consistent with the existing syntax: a `feedback` keyword that references a named bus and inserts the previous-cycle value into the signal chain.

```sqns
// Feedback delay effect — decaying echo:
plugin EchoFeedback {
    input stereo
    output stereo
}

params {
    param delay_time: Ms = 250 [10..2000]
    param feedback_amount: = 0.4 [0..0.99]
    param mix: = 0.5 [0..1]
}

process {
    let delayed = input -> delay(time: delay_time, feedback: feedback_amount)
    let fb = feedback(delayed)               // references 'delayed' binding from prev call
    let wet = add(input, fb)
    mix(input, wet, mix) -> output
}
```

OR (alternative syntax that reads more clearly):

```sqns
process {
    let dry = input
    let delayed_input = add(input, feedback(fb_signal))    // fb_signal is the name we're feeding back
    let delayed = delayed_input -> delay(time: delay_time, feedback: feedback_amount)
    let fb_signal = delayed                                 // this is what feeds back
    mix(dry, delayed, mix) -> dc_blocker -> output
}
```

**Critical syntax decision:** The Roadmap describes `feedback {}` as a block, but the ARCHITECTURE.md describes `feedback(bus_name)` as a function call. Research recommends: `feedback(source_binding_name)` as a positional call (consistent with `mix()`, `add()`, `multiply()` precedents from Phase 7). This is simpler to parse and consistent with the DSL pattern.

**Parser addition needed:**

```rust
// In ast.rs DspNode enum:
/// `feedback(bus_name)` — read from named bus from previous process() call.
///
/// Produces the 1-sample-delayed output of `bus_name`. The compiler validates
/// that the feedback cycle contains at least one Delay node (E0321).
FeedbackRef {
    /// Name of the let binding to feed back (from previous process() call)
    source: String,
    span: SimpleSpan,
}
```

### Pattern 3: validate_feedback_loops() — E0321 Algebraic Loop Detection

**What:** After the EdgeKind change, `graph_validate()` allows cycles composed entirely of Feedback edges. `validate_feedback_loops()` is a new pass that validates those allowed cycles contain at least one `SfgNode::Delay` node. A feedback cycle without a Delay node is an algebraic loop — E0321.

**Algorithm:**

```rust
// In validate.rs:
/// Validate that every feedback cycle in the SFG contains at least one Delay node.
///
/// A feedback cycle without a Delay node is an algebraic loop — computing
/// current output requires knowing current output, which is undefined (E0321).
///
/// This pass runs AFTER graph_validate() (which already checked that signal-edge
/// cycles are absent). Here we find cycles formed by Feedback edges and verify
/// that the DSP path within each cycle contains a Delay node.
///
/// ROUTE-06: Feedback path without a delay → E0321.
pub fn validate_feedback_loops(graph: &SfgGraph, bag: &mut DiagnosticBag) {
    // Find all FeedbackNode nodes in the graph.
    // For each, trace the signal-edge path from the Feedback node back to its
    // feedback_predecessor (the node that feeds the Feedback back-edge).
    // If no Delay node exists on that path, emit E0321.
    for idx in graph.schedule() {
        if let Some(SfgNode::Feedback(fb_node)) = graph.node_data(idx) {
            // Check if any Delay node exists in the feedback source path.
            // The feedback source is the signal-edge predecessor chain that
            // eventually leads back through the Feedback back-edge.
            let fb_preds = graph.feedback_predecessors(idx);
            if fb_preds.is_empty() {
                // Feedback node with no back-edge source: compiler/lowering bug.
                continue;
            }
            let source_idx = fb_preds[0];
            if !path_contains_delay(graph, source_idx) {
                let span = fb_node.span;
                bag.error(
                    "E0321",
                    span.start,
                    span.end,
                    "feedback path does not contain a delay node — this creates an algebraic loop",
                    "Add a delay node inside the feedback path to enforce 1-sample delay. \
                     Example: let feedback_in = add(input, feedback(my_bus)); \
                     let my_bus = feedback_in -> delay(time: delay_ms, feedback: fb_amt)",
                    Phase::Graph,
                );
            }
        }
    }
}

/// Returns true if any node reachable from `start` via Signal edges is a Delay node.
fn path_contains_delay(graph: &SfgGraph, start: NodeIndex) -> bool {
    // BFS/DFS from start via Signal-edge predecessors.
    // The feedback path flows from the Feedback node's source back through DSP nodes.
    let mut visited = std::collections::HashSet::new();
    let mut stack = vec![start];
    while let Some(idx) = stack.pop() {
        if visited.contains(&idx) { continue; }
        visited.insert(idx);
        if matches!(graph.node_data(idx), Some(SfgNode::Delay(_))) {
            return true;
        }
        for pred_idx in graph.predecessors(idx) {
            stack.push(pred_idx);
        }
    }
    false
}
```

**Error code E0321 in context:**

The error code scheme from STATE.md and prior research:
- E0300-E0399: type checker errors (used in sequins-types, Phase 1/4 work)
- E0400-E0449: type/signal errors (E0420 from Phase 7 lives here)
- E0500-E0549: graph validation errors (E0500 = cycle detection)

E0321 is listed in ARCHITECTURE.md as a graph validation code. However, looking at the actual error code scheme, E0321 falls in the E0300-E0399 range (type checker). The ARCHITECTURE.md predates the actual error code scheme in the codebase. The correct placement based on codebase convention: E0321 should be in the E0500 range (graph validation), specifically **E0501** (the next available graph error code after E0500). However, the success criteria in the phase definition explicitly says "E0321" — this must be honored as stated. The planner should use E0321 as specified in the success criteria, issued from `Phase::Graph` validation, consistent with the architectural intent.

### Pattern 4: SfgNode::DcBlocker and COMP-01 Auto-Insertion

**What:** The DC blocker is a first-order high-pass IIR filter that removes DC offset from a signal. It is auto-inserted by the compiler (COMP-01) after feedback paths (and waveshaper nodes in Phase 9) when not explicitly present.

**DC Blocker DSP:**

```
// Locked architectural decision (Roadmap v1.1):
// coefficient = 1.0 - (2.0 * PI * 5.0 / sample_rate)
// NOT hardcoded 0.995 — that produces ~10 Hz cutoff at 96kHz
//
// Difference equation:
//   y[n] = x[n] - x[n-1] + coefficient * y[n-1]
//
// State: x1 (previous input), y1 (previous output)
// Initialized to 0.0 in Default impl.
// Coefficient recomputed in initialize() from actual sample rate.
```

**Auto-insertion algorithm (COMP-01):**

```rust
/// COMP-01: Auto-insert DC blocker after feedback paths without an explicit dc_blocker.
///
/// Walks the schedule. For each FeedbackNode (or WaveshaperNode in Phase 9),
/// check if its downstream signal path (successors) includes a DcBlocker node
/// before the Output node. If not:
///   1. Emit a compiler WARNING (not an error) describing auto-insertion.
///   2. Insert a SfgNode::DcBlocker node immediately after the Feedback node.
///   3. Rewire: the node that was previously a successor of the Feedback node
///      becomes a successor of the inserted DcBlocker instead.
///
/// The WARNING message must tell the author they can suppress it by adding
/// dc_blocker explicitly to the process block.
pub fn validate_dc_blocker(graph: &mut SfgGraph, bag: &mut DiagnosticBag) {
    // Implementation: graph mutation for auto-insertion is the complex part.
    // See "Don't Hand-Roll" section for alternatives.
}
```

**Graph mutation challenge:** Inserting a node into the middle of a DAG requires:
1. Finding the edge from Feedback node to its successor(s)
2. Removing that edge
3. Adding a DcBlocker node
4. Adding edge: Feedback → DcBlocker
5. Adding edge: DcBlocker → former successor(s)

This is straightforward with `StableDiGraph` (add/remove edges are O(1)). The mutation happens before the codegen step — the modified graph is what codegen sees.

**Warning mechanism:** The current DiagnosticBag only emits errors (checked code paths). COMP-01 requires a warning level. Options:
- Add a `DiagnosticBag::warn()` method that emits diagnostics with severity Warning
- Keep the warning as a `println!` to stderr (simpler, less architectural)

Research recommends: add `bag.warn()` with severity Severity::Warning to DiagnosticBag. This makes warnings visible in JSON output and test-observable. The DiagnosticBag currently uses only `Severity::Error` (confirmed from STATE.md: "[01-01]: Severity::Error only — no warnings tier per CONTEXT.md locked decision"). **Critical finding:** the locked decision from Phase 1 was "Severity::Error only." COMP-01 explicitly requires a warning. This is a conflict between a Phase 1 locked decision and a Phase 8 requirement. The planner must address this: either add a Severity::Warning level to DiagnosticBag (overriding the Phase 1 decision for this specific requirement), or emit the COMP-01 message as a diagnostic that looks like a warning but uses Severity::Error with a "W" prefix code. Recommend: add Severity::Warning — COMP-01 is explicit about it being a warning, not an error.

**New DcBlocker state fields in codegen:**

```rust
// Per DcBlocker node at schedule position pos:
n{pos}_dcblock_x1_l: f32,    // previous input, left
n{pos}_dcblock_y1_l: f32,    // previous output, left
n{pos}_dcblock_x1_r: f32,    // previous input, right
n{pos}_dcblock_y1_r: f32,    // previous output, right
n{pos}_dcblock_coeff: f32,   // coefficient = 1.0 - (2*PI*5.0/sample_rate)
```

`n{pos}_dcblock_coeff` is recomputed in `initialize()`:

```rust
// In initialize():
self.n{pos}_dcblock_coeff = 1.0 - (2.0 * std::f32::consts::PI * 5.0 / sample_rate);
```

Process body emission:

```rust
// SfgNode::DcBlocker at position pos, predecessor at pred_pos:
let dc_x1 = self.n{pos}_dcblock_x1_l;
let dc_y1 = self.n{pos}_dcblock_y1_l;
let dc_coeff = self.n{pos}_dcblock_coeff;
let n{pos}_out_l = n{pred_pos}_out_l - dc_x1 + dc_coeff * dc_y1;
self.n{pos}_dcblock_x1_l = n{pred_pos}_out_l;
self.n{pos}_dcblock_y1_l = n{pos}_out_l;
// (same for _r channel)
```

### Pattern 5: Feedback Codegen — Prev-Cycle State Fields

**What:** The Feedback node reads from plugin struct fields written at the end of the previous sample-loop iteration. This is the same pattern as the existing Delay node (already implemented in emit.rs).

**New state fields per FeedbackNode at position pos:**

```rust
// In emit_plugin_phase4() state field generation:
// SfgNode::Feedback: previous-cycle output values
n{pos}_fb_prev_l: f32,    // previous sample's feedback output, left channel
n{pos}_fb_prev_r: f32,    // previous sample's feedback output, right channel
```

**Process body — Feedback node reads prev, writes current:**

The Feedback node does two things in the process body:
1. Reads `self.n{pos}_fb_prev_l/r` as its output for this sample.
2. At the END of the sample loop (or in the Output node's post-processing), writes the current feedback bus value to `self.n{pos}_fb_prev_l/r` for the next call.

**Code shape:**

```rust
// SfgNode::Feedback(fb_node) at position pos:
// Step 1: Read previous cycle's value as this cycle's output.
let n{pos}_out_l = self.n{pos}_fb_prev_l;
let n{pos}_out_r = self.n{pos}_fb_prev_r;

// ... rest of process chain runs using n{pos}_out_l/r as signal source ...

// Step 2: After the chain runs, store this cycle's bus value for next call.
// This is emitted AFTER the node that is the feedback source.
// The feedback source position is fb_source_pos (the Feedback back-edge predecessor).
self.n{pos}_fb_prev_l = n{fb_source_pos}_out_l;
self.n{pos}_fb_prev_r = n{fb_source_pos}_out_r;
```

**Implementation challenge:** The "write feedback state" must emit AFTER the feedback source node runs in topological order. This requires the codegen to:
1. Know which node is the feedback source (via `graph.feedback_predecessors(feedback_node_idx)`)
2. Emit the `self.n{pos}_fb_prev_l = n{fb_source_pos}_out_l;` lines AFTER the source node's emit block

One approach: a two-pass emit — first pass emits all process nodes in order; second pass appends feedback state writes after each source node. Simpler: collect all feedback writes and emit them at the very end of the sample loop (after all nodes have run). This works because the feedback value is used in the NEXT sample, not the current one.

### Pattern 6: Simulation — Feedback State in SfgInterpreter

**What:** The current `SfgInterpreter::simulate()` processes a whole input buffer in one call, topologically. For feedback, the simulation must process sample-by-sample to correctly propagate the 1-sample delay across samples within the buffer.

**Current approach:** `simulate()` processes all N samples for each node in topological order (node-major loop). This is wrong for feedback — the N samples for the Feedback node should each read the previous N-1 output from the feedback source.

**Required change:** For graphs with feedback, simulate() must switch to a **sample-major loop** (outer loop = sample index, inner loop = nodes in topological order). This ensures that after processing sample N's entire chain, the feedback state is updated for sample N+1.

```rust
// Pseudo-code for sample-major simulation with feedback:
let mut fb_state: HashMap<NodeIndex, f32> = HashMap::new();  // prev-sample feedback values

for sample_i in 0..n {
    // Process each node for this sample
    for &idx in &schedule {
        let node = graph.node_data(idx).unwrap();
        let input_val: f32 = match node {
            SfgNode::Feedback(_) => *fb_state.get(&idx).unwrap_or(&0.0),
            _ => /* sum of predecessor signals for this sample */,
        };
        let output_val = process_node_single_sample(node, input_val, ...);
        signals[idx][sample_i] = output_val;
    }
    // After all nodes processed for this sample, update feedback state
    for &idx in &schedule {
        if matches!(graph.node_data(idx), Some(SfgNode::Feedback(_))) {
            let fb_preds = graph.feedback_predecessors(idx);
            if let Some(&source_idx) = fb_preds.first() {
                fb_state.insert(idx, signals[source_idx][sample_i]);
            }
        }
    }
}
```

**Backward compatibility:** Non-feedback graphs can continue to use the existing node-major loop. Only graphs with `SfgNode::Feedback` nodes need the sample-major loop. Check for presence of any Feedback node in the schedule before choosing the loop strategy.

### Anti-Patterns to Avoid

- **Representing feedback as a regular Signal edge in the DAG:** `toposort` panics on cycles. The feedback back-edge MUST be `EdgeKind::Feedback`. Never add a feedback back-edge as `EdgeKind::Signal`.

- **Hardcoding 0.995 as the DC blocker coefficient:** The locked decision is sample-rate-derived: `1.0 - (2.0 * PI * 5.0 / sample_rate)`. Hardcoding 0.995 produces ~10 Hz cutoff at 96 kHz (too aggressive) and ~5 Hz cutoff at 44.1 kHz (correct range but not computed from the formula). Always derive in `initialize()`.

- **Emitting feedback state writes in-line with the node:** The feedback "write" must happen AFTER the feedback source has run for this sample, not inline with the Feedback node's read. If both read and write are emitted at the Feedback node's position, the value read and written in the same sample is self-referential (algebraic loop). Emit writes at the END of the sample loop.

- **Using node-major simulation loop for feedback graphs:** Simulating all N samples for one node before moving to the next node makes inter-sample feedback invisible. The feedback from sample N's output only correctly propagates to sample N+1 in a sample-major loop.

- **Skipping the validate_feedback_loops() check:** Without E0321 enforcement, users can write a feedback path that contains only `add(input, feedback(my_bus))` where `my_bus` contains no delay. This is an algebraic loop that produces NaN or self-referential computation. The check is mandatory.

- **Adding DiagnosticBag warnings without checking the Phase 1 locked decision:** The Phase 1 decision was "Severity::Error only." COMP-01 requires a warning. The planner must explicitly address this conflict and add Severity::Warning support, or document why the Phase 1 constraint is being overridden for COMP-01.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| DC blocker DSP | Custom high-pass filter coefficient search | `y[n] = x[n] - x[n-1] + coeff * y[n-1]` where `coeff = 1.0 - (2*PI*5/sr)` | Exact formula from locked architectural decision; no trial-and-error |
| DC blocker simulation | Custom IIR implementation | `fundsp::dcblock()` | Already in fundsp workspace dep; just `Box::new(dcblock())` |
| Feedback cycle detection | Custom DFS cycle finder | petgraph's `toposort` + EdgeKind filter | petgraph handles it; just filter to Signal edges |
| Graph node insertion for COMP-01 | Custom graph traversal | `dag.add_node()` + `dag.remove_edge()` + `dag.add_edge()` on `StableDiGraph` | StableDiGraph handles mid-chain insertion in O(1) per operation |
| E0321 path traversal | Full cycle enumeration | BFS from feedback source via predecessors() | Only need to know IF a Delay exists, not the full cycle path |

---

## Common Pitfalls

### Pitfall 1: EdgeKind Change Breaks All Existing Tests

**What goes wrong:** Changing `StableDiGraph<SfgNode, ()>` to `StableDiGraph<SfgNode, EdgeKind>` is a type-level change. Every call to `dag.add_edge(a, b, ())` becomes a type error. Every match on edge weights that assumed `()` breaks. This is a large blast radius touching lower.rs, graph.rs, validate.rs, and all test code that directly constructs `SfgGraph` structs.

**Why it happens:** The edge type is baked into the `StableDiGraph` type parameter. It is not possible to change it incrementally — all calls must change atomically.

**How to avoid:** Make the EdgeKind change the FIRST commit in Phase 8. Fix all compilation errors before writing any new test. Use `cargo check` after the type change to find every call site. The change is mechanical: `dag.add_edge(a, b, ())` → `dag.add_edge(a, b, EdgeKind::Signal)`. The `SfgGraph` struct in test helpers that directly construct `dag` must also change.

**Warning signs:** `cargo test` fails with multiple unrelated errors. This is the EdgeKind blast radius — fix all of them before writing new tests.

### Pitfall 2: graph_validate() Still Rejects Valid Feedback Cycles

**What goes wrong:** After the EdgeKind change, `graph_validate()` still uses `petgraph::algo::toposort(&graph.dag, None)` which now sees Feedback edges. A feedback path creates a cycle in `dag` even with EdgeKind — toposort returns an error. The existing E0500 fires for valid feedback paths.

**Why it happens:** `toposort` doesn't know about EdgeKind. It sees all edges regardless of kind.

**How to avoid:** Change `graph_validate()` to run toposort on a signal-edge-only filtered view:

```rust
// In graph_validate():
let signal_graph = EdgeFiltered::from_fn(&graph.dag, |e| *e.weight() == EdgeKind::Signal);
match petgraph::algo::toposort(&signal_graph, None) { ... }
```

Also update `reconstruct_cycle()` to use the same filtered view — cycle reconstruction on the full DAG will confusingly include feedback edges in the cycle path.

**Warning signs:** A `.sqns` file with `feedback(bus_name)` produces E0500 even though the feedback path is valid.

### Pitfall 3: DC Blocker Warning vs. Phase 1 "Errors Only" Decision

**What goes wrong:** COMP-01 requires emitting a compiler warning. The Phase 1 locked decision was "Severity::Error only — no warnings tier." These conflict. If DiagnosticBag only supports Severity::Error, a DC blocker warning cannot be issued.

**Why it happens:** Phase 1 chose to keep diagnostics simple. COMP-01 is the first requirement that explicitly needs a different severity.

**How to avoid:** Add `Severity::Warning` to the diagnostic severity enum in `sequins-diagnostics`. Add a `DiagnosticBag::warn()` method. Update `render_text()` and `render_json()` to distinguish warnings from errors. The `has_errors()` method returns false for warning-only bags — warnings do not abort the build.

If the team decides NOT to add Severity::Warning, an alternative is to emit COMP-01 as a print-to-stderr side effect (bypassing DiagnosticBag). This is lower quality but avoids touching the diagnostics infrastructure.

**Recommendation:** Add Severity::Warning. The Phase 1 decision was appropriate for that phase (avoiding premature complexity), but COMP-01 makes warnings a first-class requirement. Document the override.

### Pitfall 4: Feedback Node Position in the Schedule

**What goes wrong:** The Feedback node is a DAG source (no Signal predecessors). In topological order, source nodes come first. A Feedback node at position 0 or 1 reads from `self.n{pos}_fb_prev_l/r` which is the correct pattern. But the feedback source (the node whose output is fed back) appears later in the schedule at `fb_source_pos`. The codegen must emit the "write fb_prev" lines after `fb_source_pos`, not at position 0.

**Why it happens:** The feedback write must happen after the feedback source executes, but the Feedback node itself (which does the read) is scheduled BEFORE the source.

**How to avoid:** Use a two-pass codegen for feedback: first pass emits all node code in schedule order; second pass looks up feedback source positions and emits `self.n{pos}_fb_prev_l = n{fb_source_pos}_out_l;` immediately after the source node's code block. Alternatively, collect all feedback writes and emit them at the VERY END of the per-sample loop body, after all nodes have executed. The latter is simpler and always correct.

**Warning signs:** The feedback value fed to the next sample is always 0.0 (the Default value) rather than the actual output. This means the write is never happening, or is happening before the source node executes.

### Pitfall 5: Simulation Loop Strategy — Node-Major vs. Sample-Major

**What goes wrong:** The current `SfgInterpreter::simulate()` processes all N samples for each node before moving to the next node (node-major). For a feedback graph: sample 0 of the feedback source runs and produces output; but sample 0 of the Feedback node has already been computed using `fb_state = 0.0` (initial), never getting the sample 0 output. When sample 1 of the Feedback node runs, it should get sample 0 of the feedback source — but in node-major order, the Feedback node processes ALL N samples before the feedback source.

**Why it happens:** Node-major loop is correct for linear (non-feedback) graphs. Feedback requires the inter-sample state to propagate.

**How to avoid:** Detect if any `SfgNode::Feedback` nodes exist in the schedule. If yes, use sample-major loop (outer loop = sample, inner loop = nodes). If no feedback nodes, continue using node-major loop for performance.

**Warning signs:** Feedback simulation test shows the first N samples of feedback are 0.0 (not decaying from the feedback source), then the correct value appears later. This is the node-major vs. sample-major symptom.

### Pitfall 6: Fixture Design for Success Criterion 1 (Decaying Echo)

**What goes wrong:** The success criterion says "produces the expected decaying echo output in `sequins test`." If the fixture is too simple (e.g., a 1-sample feedback of input with gain=0.9), the expected output values require precise calculation. If the test tolerance is too tight, floating-point differences cause flaky tests.

**Why it happens:** Feedback introduces accumulation of floating-point error across samples.

**How to avoid:** Test the SHAPE of the decay, not exact sample values. For a decaying echo with feedback_amount=0.5 and 4-sample delay:
- Impulse at sample 0 → output at sample 4 = 1.0, sample 8 = 0.5, sample 12 = 0.25, ...
- Test: `output[4] > output[8] > output[12]` (monotonically decreasing) rather than exact equality.
- Test: `output[4].abs() > 0.9` (significantly non-zero) and `output[N-1] < 0.01` (decayed by end).

---

## Code Examples

### EdgeKind enum and StableDiGraph type change

```rust
// In crates/sequins-ir/src/graph.rs — add before SfgGraph struct:

/// Edge kind for the SFG directed graph.
///
/// Signal edges represent zero-delay signal flow (used in toposort).
/// Feedback edges represent 1-sample-delayed feedback paths (excluded from toposort).
///
/// A cycle through only Feedback edges is a valid feedback path (ROUTE-05).
/// A cycle through any Signal edge is an algebraic loop (E0500).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// Zero-delay signal flow — used in topological scheduling.
    Signal,
    /// 1-sample-delayed feedback edge — excluded from toposort.
    Feedback,
}

// In SfgGraph struct — change dag type:
pub(crate) dag: StableDiGraph<SfgNode, EdgeKind>,  // was: StableDiGraph<SfgNode, ()>
```

### FeedbackNode in node.rs

```rust
// In crates/sequins-ir/src/node.rs — add after EnvelopeNode:

/// A feedback source node reading from the previous process() call's output.
///
/// The Feedback node has zero Signal-edge predecessors in the DAG.
/// The back-edge from the feedback source to this node is stored as
/// EdgeKind::Feedback (excluded from toposort).
///
/// Produces the 1-sample-delayed output of `source_binding`.
/// compile error E0321 is emitted if the feedback cycle has no Delay node.
pub struct FeedbackNode {
    /// Name of the let binding to read from (previous process() call's value)
    pub source_binding: String,
    /// Source byte span for error reporting
    pub span: SimpleSpan,
}

// In SfgNode enum — add after Envelope:

// ── Phase 8: Feedback mechanism ──────────────────────────────────────────────

/// A feedback source node — reads the previous process() call's output of a named bus.
///
/// The 1-sample delay is enforced at compile time (E0321 if no Delay in feedback cycle).
/// Codegen emits:
///   let n{pos}_out_l = self.n{pos}_fb_prev_l;  // read prev cycle
///   // (at end of sample loop:)
///   self.n{pos}_fb_prev_l = n{fb_source_pos}_out_l;  // write for next cycle
Feedback(FeedbackNode),

/// A DC offset removal filter — first-order high-pass IIR.
///
/// Coefficient: 1.0 - (2.0 * PI * 5.0 / sample_rate) — computed in initialize().
/// Auto-inserted by COMP-01 after feedback and waveshaper paths.
DcBlocker {
    /// Source byte span for error reporting (synthesized span for auto-inserted nodes)
    span: SimpleSpan,
    /// True if auto-inserted by COMP-01 (false if explicit in .sqns source)
    auto_inserted: bool,
},
```

### Feedback DSL syntax (parser addition)

```rust
// In crates/sequins-parser/src/ast.rs DspNode enum:

/// `feedback(source_binding)` — read from named bus from previous process() call.
///
/// ROUTE-05: enables feedback routing with compiler-enforced 1-sample delay.
/// The compiler validates (E0321) that the feedback cycle contains a Delay node.
FeedbackRef {
    /// Name of the let binding to feed back from the previous call
    source: String,
    span: SimpleSpan,
},

/// `dc_blocker` — explicit DC offset removal filter.
///
/// DSP-10 (Phase 9) adds this as a first-class DSP primitive.
/// In Phase 8, it exists as an IR node (SfgNode::DcBlocker) for COMP-01 auto-insertion
/// but may not have parser syntax yet (depends on Phase 8 scope decision).
DcBlockerCall {
    span: SimpleSpan,
},
```

### DC Blocker coefficient computation in initialize()

```rust
// In emit.rs — inside the initialize() body:
// For each DcBlocker node at position pos:
"    self.n{pos}_dcblock_coeff = 1.0 - (2.0 * std::f32::consts::PI * 5.0 / sample_rate);"
```

### validate_feedback_loops() skeleton

```rust
// In crates/sequins-ir/src/validate.rs:
pub fn validate_feedback_loops(graph: &SfgGraph, bag: &mut DiagnosticBag) {
    use petgraph::visit::EdgeRef;
    for &idx in &graph.schedule() {
        if let Some(SfgNode::Feedback(fb_node)) = graph.node_data(idx) {
            // Feedback back-edge: the source is the node connected via EdgeKind::Feedback
            let source_indices: Vec<_> = graph.dag
                .edges_directed(idx, petgraph::Direction::Incoming)
                .filter(|e| *e.weight() == EdgeKind::Feedback)
                .map(|e| e.source())
                .collect();

            let has_delay = source_indices.iter().any(|&src| {
                path_contains_delay_from(graph, src)
            });

            if !has_delay {
                bag.error(
                    "E0321",
                    fb_node.span.start,
                    fb_node.span.end,
                    "feedback path contains no delay node — this creates an algebraic loop",
                    "Insert a delay node inside the feedback path. The delay enforces 1 sample \
                     of separation between output and input. Example: let signal = input -> \
                     delay(time: delay_ms, feedback: 0.0); let with_fb = add(signal, feedback(signal));",
                    Phase::Graph,
                );
            }
        }
    }
}
```

### Decaying echo fixture (.sqns)

```sqns
// tests/fixtures/feedback_delay.sqns
// ROUTE-05: feedback path with delay produces decaying echo.
// Success criterion 1: compiles + produces decaying echo in sequins test.

plugin FeedbackDelay {
    input stereo
    output stereo
}

params {
    param delay_time: Ms = 100 [10..1000]
    param feedback_amount: = 0.5 [0..0.99]
    param mix: = 0.5 [0..1]
}

process {
    let dry = input
    let delayed = input -> delay(time: delay_time, feedback: feedback_amount)
    let fb = feedback(delayed)
    let wet = add(delayed, fb)
    mix(dry, wet, mix) -> dc_blocker -> output
}
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| No feedback support | FeedbackNode + EdgeKind in DAG | Phase 8 (this phase) | Enables delay-with-feedback, comb filters, reverb building blocks |
| `StableDiGraph<SfgNode, ()>` | `StableDiGraph<SfgNode, EdgeKind>` | Phase 8 (this phase) | Feedback edges excluded from toposort — DAG property maintained |
| E0500 for all cycles | E0500 for Signal-edge cycles; E0321 for no-delay feedback | Phase 8 (this phase) | Distinguishes illegal cycles from valid feedback |
| No DC blocker | DcBlocker auto-inserted after feedback (COMP-01) | Phase 8 (this phase) | Prevents DC drift buildup in feedback paths |
| Severity::Error only | Severity::Warning added for COMP-01 | Phase 8 (this phase) | COMP-01 requires a warning (not an error) for auto-insertion |

**Deprecated in Phase 8:**
- The `reconstruct_cycle()` and `dfs_cycle()` functions in validate.rs — must be updated to operate on the signal-edge-filtered graph, not the full DAG.

---

## Open Questions

1. **What is the exact feedback DSL syntax?**
   - What we know: The Roadmap mentions `feedback {}` (block syntax). The ARCHITECTURE.md uses `feedback(bus_name)` (function call). Phase 7 established `mix()`, `add()`, `multiply()` as positional function calls.
   - What's unclear: Should `feedback` be a block (like `split { }`) or a function call (`feedback(name)`)?
   - Recommendation: Use `feedback(source_binding_name)` as a positional function call — consistent with Phase 7 precedent; simpler to parse; block syntax adds no expressiveness for a single-argument operation. This is a PLANNING DECISION that should be locked before work starts.

2. **Does Phase 8 add the `dc_blocker` keyword to the parser, or is it IR-only for COMP-01?**
   - What we know: COMP-01 says the compiler auto-inserts DC blocker. Success criterion 3 says "A plugin with a waveshaper or feedback path that lacks an explicit `dc_blocker` node receives a compiler warning." The phrase "explicit `dc_blocker` node" implies the user CAN write one explicitly.
   - What's unclear: Whether the parser must accept `dc_blocker` as a DSP node in Phase 8, or if it's deferred to Phase 9 (when waveshaper is added).
   - Recommendation: Add `dc_blocker` to the parser in Phase 8. The COMP-01 warning says "add dc_blocker explicitly to suppress this warning" — users need the ability to write it. Adding it in Phase 8 is minimal parser work (single keyword, no args) and makes COMP-01 correctly suppressable.

3. **How does COMP-01 handle the graph mutation for auto-insertion?**
   - What we know: The DC blocker must be inserted into the graph after a feedback node. Graph mutation with `StableDiGraph` is O(1) per edge add/remove.
   - What's unclear: Whether COMP-01 mutates the SfgGraph directly before codegen, or produces a "transformed" SfgGraph. Direct mutation is simpler.
   - Recommendation: Mutate the graph in-place in `validate_dc_blocker()`. The function signature changes from `&SfgGraph` to `&mut SfgGraph`. Codegen sees the post-mutation graph.

4. **How does the simulation handle DC blocker for COMP-01 testing?**
   - What we know: fundsp has `dcblock()` which implements a DC blocking filter.
   - What's unclear: The exact fundsp API for `dcblock()` in prelude32 (f32 mode).
   - Recommendation: Verify with Context7. Based on pattern from other fundsp nodes: `Box::new(dcblock())` should give a `Box<dyn AudioUnit>` that implements the DC block filter with 1 input, 1 output.

5. **Does validate_dc_blocker() need to emit warnings for BOTH feedback and waveshaper?**
   - What we know: COMP-01 says "after waveshaper and feedback paths." Waveshaper is a Phase 9 primitive (SfgNode::Waveshaper doesn't exist yet).
   - What's unclear: Should Phase 8 implement COMP-01 only for feedback (stub for waveshaper), or fully?
   - Recommendation: Implement fully for feedback in Phase 8. Add a comment/stub for waveshaper that activates in Phase 9. The validate_dc_blocker() function simply has no waveshaper nodes to find in Phase 8.

---

## Sources

### Primary (HIGH confidence)

Direct codebase inspection:

- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/graph.rs` — `SfgGraph`, `StableDiGraph<SfgNode, ()>`, `schedule()`, `predecessors()`, `node_to_position()`, `schedule_connected_with_idx()`
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/node.rs` — `SfgNode` enum, `FeedbackNode` pattern (for new Feedback + DcBlocker variants)
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/lower.rs` — all `dag.add_edge(prev_idx, idx, ())` call sites; `lower_chain_expr()` extension pattern for new DspNode variants
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-ir/src/validate.rs` — `graph_validate()`, `reconstruct_cycle()`, `dfs_cycle()`, `validate_signal_types()` — all must be updated for EdgeKind
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-codegen/src/emit.rs` — lines 764–786: `SfgNode::Delay` codegen (model for `SfgNode::Feedback` state field pattern); Mix/Add/Multiply predecessor position pattern (model for DcBlocker predecessor lookup)
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-sim/src/interpreter.rs` — `DelayBuffer` (model for feedback state tracking in simulation); `simulate()` node-major loop (must switch to sample-major for feedback)
- `/Users/lexchristopherson/Developer/projects/rust-plugin/crates/sequins-parser/src/ast.rs` — `DspNode` enum (Phase 7 additions show the pattern for FeedbackRef + DcBlockerCall)
- `/Users/lexchristopherson/Developer/projects/rust-plugin/.planning/STATE.md` — locked architectural decisions: EdgeKind enum, DC blocker coefficient formula, Phase 1 Severity::Error-only constraint

Prior planning research:

- `/Users/lexchristopherson/Developer/projects/rust-plugin/.planning/research/PITFALLS.md` — Pitfall 2: Feedback Loop Exception Breaks DAG Contract (pages 34-57)
- `/Users/lexchristopherson/Developer/projects/rust-plugin/.planning/research/ARCHITECTURE.md` — Feedback topology + FeedbackNode pattern; DC blocker state fields; EdgeKind design
- `/Users/lexchristopherson/Developer/projects/rust-plugin/.planning/research/FEATURES.md` — Feedback feature analysis and comparison with Faust `~` operator

Roadmap decisions (HIGH confidence — locked):
- `[Roadmap v1.1]`: Feedback uses EdgeKind enum (Signal | Feedback) on StableDiGraph edges — feedback edges excluded from toposort
- `[Roadmap v1.1]`: DC blocker coefficient is sample-rate-derived (`1.0 - (2.0 * PI * 5.0 / sample_rate)`)
- `[Roadmap v1.1]`: feedback state crosses process() boundaries via plugin struct fields (same pattern as existing Delay node)

### Secondary (MEDIUM confidence)

- petgraph `EdgeFiltered` adapter: used to run toposort on a subset of edges — confirmed available in petgraph docs as `petgraph::visit::EdgeFiltered`; exact API verified from petgraph 0.8 documentation pattern
- fundsp `dcblock()` node: available in fundsp prelude32 — confirmed from fundsp crate in workspace + prior Phase 4 research showing fundsp functions in prelude32 are f32 throughout

### Tertiary (LOW confidence)

- The exact DSL syntax for `feedback(binding_name)` — designed based on Phase 7 precedent and architectural research; not specified in a locked decision
- Whether `dc_blocker` needs parser support in Phase 8 — inferred from COMP-01 requirement wording ("explicit dc_blocker node"); not explicitly addressed in roadmap

---

## Metadata

**Confidence breakdown:**
- EdgeKind IR change + toposort fix: HIGH — pattern is established in prior research; petgraph EdgeFiltered is standard usage
- E0321 algebraic loop detection: HIGH — algorithm is clear; builds on existing validate.rs pattern
- COMP-01 DC blocker auto-insertion: MEDIUM — graph mutation approach is clear; warning severity conflict with Phase 1 decision needs planner resolution
- Feedback syntax design: MEDIUM — `feedback(name)` recommended but not locked; planner should confirm before tasking
- Simulation feedback (sample-major loop): HIGH — pattern is clear; SfgInterpreter already has per-node signal map that supports this change

**Research date:** 2026-02-17
**Valid until:** 2026-03-17 (stable codebase; petgraph 0.8 API stable; fundsp pinned in workspace)
