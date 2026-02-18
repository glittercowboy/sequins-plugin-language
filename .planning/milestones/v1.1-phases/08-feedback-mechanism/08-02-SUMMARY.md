---
phase: 08-feedback-mechanism
plan: 02
subsystem: parser, ir, codegen, sim
tags: [feedback, dc-blocker, ROUTE-05, sample-major-loop, IIR]
dependency_graph:
  requires: [08-01]
  provides: [ROUTE-05, feedback-codegen, dc-blocker-sim, feedback-delay-fixture]
  affects: [sequins-lexer, sequins-parser, sequins-ir, sequins-codegen, sequins-sim]
tech_stack:
  added: []
  patterns:
    - "Token keyword priority over SnakeIdent regex in logos DFA"
    - "FeedbackRef → SfgNode::Feedback with EdgeKind::Feedback back-edge"
    - "Feedback write-back at end of sample loop (not inline with node)"
    - "Sample-major loop (outer=sample, inner=nodes) for feedback graphs"
    - "DC blocker IIR: y = x - x1 + coeff*y1, coeff = 1 - 2*PI*5/sample_rate"
    - "Position-indexed state fields (n{pos}_fb_prev_l/r) for collision safety"
key_files:
  created:
    - tests/fixtures/feedback_delay.sqns
    - crates/sequins-codegen/tests/snapshots/snapshots__feedback_delay_codegen.snap
  modified:
    - crates/sequins-lexer/src/token.rs
    - crates/sequins-parser/src/ast.rs
    - crates/sequins-parser/src/parser.rs
    - crates/sequins-ir/src/lower.rs
    - crates/sequins-codegen/src/emit.rs
    - crates/sequins-sim/src/interpreter.rs
    - crates/sequins-ir/tests/snapshots.rs
    - crates/sequins-codegen/tests/snapshots.rs
    - crates/sequins-sim/tests/snapshots.rs
    - crates/sequins-sim/tests/dsp_reference.rs
decisions:
  - "DC blocker coefficient = 1 - (2*PI*5/sample_rate) computed in initialize() not hardcoded"
  - "Feedback write-back emitted AFTER all DSP nodes — ensures source output computed first"
  - "Sample-major loop activated only when Feedback nodes present — no behavioral change otherwise"
  - "Token::Feedback declared before SnakeIdent in logos DFA — keyword takes priority"
  - "feedback param renamed to fb_amount in dsp_reference.rs test to avoid keyword conflict"
metrics:
  duration: "~35 minutes (including context reset from previous session)"
  completed: "2026-02-17"
  tasks_completed: 2
  files_changed: 12
---

# Phase 8 Plan 02: Feedback Codegen + DC Blocker IIR + Sample-Major Simulation Summary

Full feedback feature vertical slice: parser syntax, IR lowering, codegen, sample-major simulation, and fixture — proving ROUTE-05 end-to-end.

## What Was Built

### Task 1: Parser + IR Lowering (commit f54b1c9)

Added `feedback(binding)` and `dc_blocker` syntax to the entire compiler pipeline:

**Lexer (`crates/sequins-lexer/src/token.rs`):**
- Added `Token::Feedback` (#[token("feedback")]) and `Token::DcBlocker` (#[token("dc_blocker")])
- Both declared before `SnakeIdent` regex — logos DFA priority ensures keyword tokens fire before identifier catch-all

**Parser (`crates/sequins-parser/src/ast.rs`, `parser.rs`):**
- Added `DspNode::FeedbackRef { source: String, span }` and `DspNode::DcBlockerCall { span }` variants
- Added `RawDspNode::FeedbackRef` and `RawDspNode::DcBlockerCall` in raw AST
- Added `feedback_call` parser: `feedback(SnakeIdent)` → `FeedbackRef`
- Added `dc_blocker_call` parser: standalone `dc_blocker` keyword → `DcBlockerCall`
- Updated `named_arg` parser to accept `Token::Feedback` as key (for `delay(feedback: param)`)
- Both wired into `dsp_node` choice() before split_block

**IR Lowering (`crates/sequins-ir/src/lower.rs`):**
- `FeedbackRef` arm: creates `SfgNode::Feedback(FeedbackNode { source_binding, span })`, adds `EdgeKind::Signal` from chain predecessor, adds `EdgeKind::Feedback` back-edge from source binding lookup
- `DcBlockerCall` arm: creates `SfgNode::DcBlocker { span, auto_inserted: false }`, falls through to standard Signal edge connection

**Tests added:**
- `test_feedback_and_dc_blocker_parse_roundtrip` — parse+lower produces Feedback and DcBlocker nodes
- `test_feedback_lowering_produces_feedback_node_with_back_edge` — FeedbackNode.source_binding="delayed", EdgeKind::Feedback from Delay node
- `test_dc_blocker_lowering_produces_dc_blocker_node` — SfgNode::DcBlocker with auto_inserted=false

### Task 2: Codegen + Simulation + Fixture (commit 65e3f8d)

**Codegen (`crates/sequins-codegen/src/emit.rs`):**

State fields (Task 1 also added to `emit_plugin_phase4()` state field loop):
```rust
// Feedback:
n{pos}_fb_prev_l: f32,
n{pos}_fb_prev_r: f32,

// DcBlocker:
n{pos}_dcblock_x1_l/r: f32,
n{pos}_dcblock_y1_l/r: f32,
n{pos}_dcblock_coeff: f32,
```

DcBlocker coefficient in `initialize()` (not hardcoded):
```rust
self.n6_dcblock_coeff = 1.0 - (2.0 * std::f32::consts::PI * 5.0 / buffer_config.sample_rate);
```

Feedback process body (reads prev-cycle value):
```rust
let n{pos}_out_l = self.n{pos}_fb_prev_l;
let n{pos}_out_r = self.n{pos}_fb_prev_r;
```

DcBlocker process body (IIR difference equation):
```rust
let n{pos}_out_l = n{pred_pos}_out_l - self.n{pos}_dcblock_x1_l + self.n{pos}_dcblock_coeff * self.n{pos}_dcblock_y1_l;
self.n{pos}_dcblock_x1_l = n{pred_pos}_out_l;
self.n{pos}_dcblock_y1_l = n{pos}_out_l;
// ... same for _r channel
```

Feedback write-back (emitted AFTER all DSP nodes in sample loop):
```rust
// GENERATED: feedback write-back for node n0 — stores source output for next sample
self.n0_fb_prev_l = n2_out_l;  // n2 is the Delay node (source of 'delayed' binding)
self.n0_fb_prev_r = n2_out_r;
```

**Simulation (`crates/sequins-sim/src/interpreter.rs`):**

Restructured `simulate()` to detect Feedback nodes and dispatch:
- `simulate_node_major()` — existing behavior for non-feedback graphs (outer=nodes, inner=samples)
- `simulate_with_feedback()` — new sample-major loop (outer=samples, inner=nodes)

The sample-major loop tracks:
- `fb_state: HashMap<NodeIndex, f32>` — prev-cycle value per Feedback node (init 0.0)
- `dc_state: HashMap<NodeIndex, (f32, f32)>` — (x1, y1) per DcBlocker node
- Stateful DSP units (filter, osc, env, delay) built once before the sample loop
- After all nodes process sample `i`, feedback state updated from Feedback predecessors

**Fixture (`tests/fixtures/feedback_delay.sqns`):**
```sqns
plugin FeedbackDelay { input stereo; output stereo }
params { param delay_time: Ms = 100 [10..1000]; param feedback_amount: = 0.5 [0..0.99]; param mix: = 0.5 [0..1] }
process {
    let dry = input
    let delayed = input -> delay(time: delay_time, feedback: feedback_amount)
    let fb = feedback(delayed)
    let wet = add(delayed, fb)
    mix(dry, wet, mix) -> dc_blocker -> output
}
```

**Tests added:**
- `test_feedback_delay_fixture_codegen` — insta snapshot + checks for fb_prev_l, dcblock_coeff, write-back, and sample_rate in initialize()
- `test_route05_feedback_decaying_echo` — verifies echo1 energy > echo3 energy (decay shape)
- `test_route05_feedback_causal_delay` — verifies impulse reaches output immediately on dry path

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Token::Feedback conflicts with `feedback` named-arg key in delay()**

- **Found during:** Task 1 — test_delay_with_feedback
- **Issue:** `delay(feedback: param_name)` — the named arg key `feedback` lexes as `Token::Feedback` (keyword), but `named_arg` parser used `just(Token::SnakeIdent)` for the key
- **Fix:** Updated `named_arg_key` parser to `choice((just(Token::SnakeIdent).map_with(...), just(Token::Feedback).map_with(...)))` — accepts both
- **Files modified:** `crates/sequins-parser/src/parser.rs`

**2. [Rule 1 - Bug] test_delay_with_feedback uses `feedback` as param name**

- **Found during:** Task 1 — cargo test
- **Issue:** `param feedback: = 0.5 [0..1]` — `feedback` is now `Token::Feedback` keyword, param names must be `Token::SnakeIdent`
- **Fix:** Renamed param to `fb_amount` throughout `crates/sequins-sim/tests/dsp_reference.rs`
- **Files modified:** `crates/sequins-sim/tests/dsp_reference.rs`

**3. [Rule 1 - Bug] test_route05_feedback_decaying_echo assertion was backwards**

- **Found during:** Task 2 — cargo test
- **Issue:** Test asserted `first_quarter_energy >= last_quarter_energy` but with mix=1.0, the first 441 samples are silence (delay hasn't filled yet) — first echo appears at t=441 (second quarter)
- **Fix:** Rewrote assertion to compare echo1 region (441..882) vs echo3 region (1323..1764) — verifies decaying shape correctly
- **Files modified:** `crates/sequins-sim/tests/snapshots.rs`

## Verification

All success criteria satisfied:

- `cargo test --workspace` — all tests pass (0 failures)
- `cargo clippy --workspace -- -D warnings` — zero warnings
- `feedback(binding)` parses and lowers to SfgNode::Feedback with EdgeKind::Feedback back-edge
- `dc_blocker` parses and lowers to SfgNode::DcBlocker
- Codegen emits feedback prev-cycle state fields (fb_prev_l/r), IIR state fields, and DC blocker coefficient from sample_rate
- Feedback write-back emitted at END of sample loop (after all DSP nodes)
- Simulation uses sample-major loop for feedback graphs
- `feedback_delay.sqns` produces decaying echo in simulation (ROUTE-05 proved)
- Codegen snapshot locked: `snapshots__feedback_delay_codegen.snap`

## Self-Check: PASSED

Files verified:
- `tests/fixtures/feedback_delay.sqns` — FOUND
- `crates/sequins-codegen/src/emit.rs` — FOUND (fb_prev_l present)
- `crates/sequins-sim/src/interpreter.rs` — FOUND (fb_state present)
- `crates/sequins-codegen/tests/snapshots/snapshots__feedback_delay_codegen.snap` — FOUND

Commits verified:
- f54b1c9 (Task 1) — FOUND
- 65e3f8d (Task 2) — FOUND
