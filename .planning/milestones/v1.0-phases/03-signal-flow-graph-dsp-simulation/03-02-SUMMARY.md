---
phase: 03-signal-flow-graph-dsp-simulation
plan: "02"
subsystem: sim
tags: [fundsp, AudioUnit, DSP, simulation, TDD, impulse, assertions, test-runner, JSON, text-output]

# Dependency graph
requires:
  - phase: 03-01
    provides: "SfgGraph with schedule_nodes() topological ordering and SfgNode enum variants"
provides:
  - "sequins-sim crate: fundsp-backed DSP interpreter, signal generators, assertion checkers, test runner, text/JSON output renderers"
  - "SfgInterpreter::simulate(graph, input) — maps SfgNode::Gain to fundsp mul() AudioUnit and drives tick() at 44100 Hz"
  - "impulse(n) and silence(n) signal generators"
  - "check_signal_nonzero, check_no_denormals, check_output_matches_reference assertion functions"
  - "run_tests(graph, tests) — test suite runner with timing"
  - "render_text and render_json output renderers"
affects:
  - 03-03-sequins-test-cli

# Tech tracking
tech-stack:
  added:
    - "fundsp = 0.23 std-only (prelude32 f32 API, mul() AudioUnit, tick() single-sample simulation)"
  patterns:
    - "An<X: AudioNode + Sync + Send> implements AudioUnit via blanket impl in fundsp audiounit.rs — Box::new(mul(gain)) gives Box<dyn AudioUnit>"
    - "prelude32::mul() takes f32 (not f64) — prelude32 is fully f32, no cast needed"
    - "tick(&[f32], &mut [f32]) is the object-safe AudioUnit API for single-sample simulation"
    - "schedule_nodes() added to SfgGraph as public external-crate-accessible counterpart to schedule()"
    - "output_matches_reference compares up to reference.len() samples — reference defines the first N expected values, not the full output"
    - "INSTA_UPDATE=always to accept and lock snapshot tests"

key-files:
  created:
    - "crates/sequins-sim/Cargo.toml — fundsp workspace dep (std feature only), sequins-ir, sequins-diagnostics, serde, serde_json; dev: insta, sequins-types"
    - "crates/sequins-sim/src/lib.rs — module declarations"
    - "crates/sequins-sim/src/signals.rs — impulse() and silence() generators"
    - "crates/sequins-sim/src/assertions.rs — AssertionKind, AssertionResult, FailureDetail, check_* functions"
    - "crates/sequins-sim/src/interpreter.rs — SfgInterpreter with simulate() and with_gain()"
    - "crates/sequins-sim/src/runner.rs — TestCase, SignalKind, TestResult, TestSuiteResult, run_tests()"
    - "crates/sequins-sim/src/output.rs — render_text() and render_json()"
    - "crates/sequins-sim/tests/snapshots.rs — 15 integration tests"
    - "crates/sequins-sim/tests/snapshots/snapshots__render_text_pass.snap"
    - "crates/sequins-sim/tests/snapshots/snapshots__render_text_fail.snap"
    - "crates/sequins-sim/tests/snapshots/snapshots__render_json.snap"
  modified:
    - "crates/sequins-ir/src/graph.rs — added schedule_nodes() public method returning Vec<&SfgNode> in topological order"
    - "Cargo.toml — added sequins-sim to workspace members, fundsp workspace dep with std feature"

key-decisions:
  - "fundsp prelude32::mul() takes f32 (not f64) — research incorrectly noted f64; prelude32 is f32 throughout; no cast needed"
  - "An<X: AudioNode + Sync + Send> implements AudioUnit via blanket impl — confirmed in fundsp audiounit.rs line 367; Box::new(mul(gain)) works directly"
  - "schedule_nodes() added to sequins-ir public API — schedule() returns Vec<NodeIndex> (petgraph internal), external crates need SfgNode data; schedule_nodes() maps indices to node refs cleanly"
  - "output_matches_reference compares up to reference.len() samples — reference is a partial specification of expected output; comparing more than reference length would reject valid test cases"
  - "N_SAMPLES = 64 for simulation — enough for gain impulse response (1 sample) with margin; sub-millisecond per test case"
  - "fundsp default-features=false + features=[std] — avoids pulling in cpal/wav/symphonia audio device and file deps; std feature required (resample.rs uses Vec/vec!)"

patterns-established:
  - "SfgInterpreter::with_gain() builder pattern for test overrides — Phase 4 will thread actual param values through TypedAst"
  - "Simulation pipeline: generate signal → simulate via fundsp → check assertions → time suite"
  - "render_json uses serde_json::to_string_pretty — matches Phase 1 DiagnosticsOutput structured wrapper pattern"

requirements-completed: [TOOL-05]

# Metrics
duration: 10min
completed: 2026-02-17
---

# Phase 3 Plan 02: sequins-sim DSP Simulation Backend Summary

**fundsp-backed DSP interpreter in sequins-sim crate: SfgInterpreter maps SfgNode::Gain to fundsp mul() AudioUnit, drives tick() at 44100 Hz; assertion checkers (signal_nonzero, no_denormals, output_matches_reference); TestRunner with text/JSON output**

## Performance

- **Duration:** 10 min
- **Started:** 2026-02-17T19:02:17Z
- **Completed:** 2026-02-17T19:12:38Z
- **Tasks:** 2
- **Files modified:** 13

## Accomplishments

- Created sequins-sim crate with fundsp-backed DSP simulation engine
- SfgInterpreter::simulate() maps SfgNode::Gain to fundsp prelude32::mul() AudioUnit via blanket impl, drives tick() sample-by-sample at 44100 Hz
- impulse(n) = [1.0, 0.0, ...] and silence(n) = [0.0, ...] signal generators
- Three assertion types: signal_nonzero (with expected bool), no_denormals (f32::is_subnormal), output_matches_reference (partial comparison up to reference length)
- run_tests() orchestrates signal generation → simulation → assertion checking with wall-clock timing
- render_text() produces "N/N tests passed (Xms)" on pass and signal-focused diagnostics with unicode check/cross marks on failure
- render_json() serializes TestSuiteResult to pretty JSON matching Phase 1 diagnostics pattern
- 15 integration tests all pass; 3 insta snapshot tests locked
- Added schedule_nodes() to sequins-ir SfgGraph public API (external crate access to topological node data)

## Task Commits

Each task was committed atomically:

1. **Task 1: Write failing tests for DSP interpreter, signals, assertions, runner (RED)** — `0a45349` (test)
2. **Task 2: Implement DSP interpreter with fundsp, signals, assertions, runner (GREEN)** — `1b7c44f` (feat)

## Files Created/Modified

- `crates/sequins-sim/Cargo.toml` — fundsp 0.23 (std-only), sequins-ir, sequins-diagnostics, serde, serde_json, insta dev-dep
- `crates/sequins-sim/src/lib.rs` — module declarations for 5 modules
- `crates/sequins-sim/src/signals.rs` — impulse() and silence() implementations
- `crates/sequins-sim/src/assertions.rs` — AssertionKind enum, AssertionResult, FailureDetail, check_signal_nonzero/check_no_denormals/check_output_matches_reference
- `crates/sequins-sim/src/interpreter.rs` — SfgInterpreter with simulate() via fundsp mul() AudioUnit, with_gain() override, N_SAMPLES=64 constant
- `crates/sequins-sim/src/runner.rs` — SignalKind, TestCase, TestResult, TestSuiteResult, run_tests() with timing
- `crates/sequins-sim/src/output.rs` — render_text() (pass: minimal, fail: diagnostic) and render_json() (serde_json pretty)
- `crates/sequins-sim/tests/snapshots.rs` — 15 integration tests (signals, simulation, assertions, runner, output)
- `crates/sequins-sim/tests/snapshots/` — 3 locked insta snapshots (text_pass, text_fail, json)
- `crates/sequins-ir/src/graph.rs` — schedule_nodes() public method added
- `Cargo.toml` — sequins-sim workspace member, fundsp = {version = "0.23", default-features = false, features = ["std"]}
- `Cargo.lock` — fundsp 0.23.0 + deps (funutd, microfft, wide, etc.) locked

## Decisions Made

- `prelude32::mul()` takes `f32` — research noted `f64` but fundsp's prelude32 API is f32 throughout; confirmed from source
- `An<X>` implements `AudioUnit` via blanket impl in `audiounit.rs` line 367 — `Box::new(mul(gain))` works directly without any wrapper
- `schedule_nodes()` added to public API — needed by external crates (sequins-sim) to get node data in topological order without exposing `NodeIndex` internals
- `output_matches_reference` compares up to `reference.len()` samples — reference is a partial spec; longer output with matching prefix passes
- `fundsp` with `features = ["std"]` required — `default-features = false` removed the `std` feature which fundsp's `resample.rs` requires for `Vec`/`vec!`

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added `std` feature to fundsp workspace dep**
- **Found during:** Task 1 (RED compile)
- **Issue:** Plan specified `default-features = false` for fundsp. `resample.rs` uses `vec![]` and `Vec<f32>` which requires the `std` feature. Compilation failed with "cannot find macro `vec` in this scope".
- **Fix:** Changed workspace dep to `fundsp = { version = "0.23", default-features = false, features = ["std"] }`. This still excludes `fft` (fft-convolver dep) and `files` (symphonia dep) which were the heavy optional features the plan intended to avoid.
- **Files modified:** `Cargo.toml`
- **Commit:** `0a45349` (Task 1)

**2. [Rule 3 - Blocking] Added `sequins-types` as dev-dependency to sequins-sim**
- **Found during:** Task 1 (integration test compile)
- **Issue:** Integration tests need `sequins_types::check()` to build SfgGraph via lower() for the make_gain_graph() helper. Not listed in plan's Cargo.toml spec.
- **Fix:** Added `sequins-types = { path = "../sequins-types" }` to `[dev-dependencies]`.
- **Files modified:** `crates/sequins-sim/Cargo.toml`
- **Commit:** `0a45349` (Task 1)

**3. [Rule 1 - Bug] Added `schedule_nodes()` to SfgGraph public API**
- **Found during:** Task 2 (interpreter implementation)
- **Issue:** `schedule()` returns `Vec<NodeIndex>` (petgraph internal type). `dag` is `pub(crate)` and not accessible from sequins-sim. The interpreter needs node data (SfgNode variants) in topological order — there was no way to get it from the external crate.
- **Fix:** Added `pub fn schedule_nodes(&self) -> Vec<&SfgNode>` to `SfgGraph` that maps the schedule indices to their node data.
- **Files modified:** `crates/sequins-ir/src/graph.rs`
- **Commit:** `1b7c44f` (Task 2)

**4. [Rule 1 - Bug] `prelude32::mul()` takes f32 not f64**
- **Found during:** Task 2 (interpreter implementation)
- **Issue:** Research doc stated "fundsp's mul() takes f64, not f32. Cast: `mul(gain_value as f64)`". Confirmed from fundsp source: prelude32::mul() signature is `fn mul<X: ConstantFrame<Sample = f32>>(x: X)` — takes f32. Using f64 would be a type error.
- **Fix:** Used `mul(gain_value)` with gain_value as f32 directly (no cast needed).
- **Files modified:** `crates/sequins-sim/src/interpreter.rs`
- **Commit:** `1b7c44f` (Task 2)

**5. [Rule 1 - Bug] `output_matches_reference` compares up to reference length, not full output**
- **Found during:** Task 2 (snapshot test for JSON output)
- **Issue:** Initial implementation required output.len() == reference.len() for pass. The test provides reference `[1.0, 0.0, 0.0, 0.0]` (4 samples) but output is N_SAMPLES=64 samples. Test failed at sample index 4 (length mismatch).
- **Fix:** Changed comparison to only compare up to `min(output.len(), reference.len())` samples. All matching → pass. A reference is a partial specification, not a full output contract.
- **Files modified:** `crates/sequins-sim/src/assertions.rs`
- **Commit:** `1b7c44f` (Task 2)

---

**Total deviations:** 5 auto-fixed (2 Rule 1 bugs, 1 Rule 1 incorrect research, 2 Rule 3 blocking)
**Impact on plan:** All fixes necessary for correctness. The `schedule_nodes()` addition is a clean API extension. The `mul()` f32 finding is a research correction (the code works correctly with f32). The `output_matches_reference` fix aligns with the intended semantics (partial reference comparison).

## Issues Encountered

- Research doc incorrectly stated `prelude32::mul()` takes f64 — actual signature uses f32. Always confirm from source when docs are inconsistent.
- `An<X>` does implement `AudioUnit` via blanket impl — confirmed in source despite research flagging it as LOW confidence.
- `default-features = false` for fundsp disables `std` which fundsp's resample.rs needs (uses Vec/vec!). Must use `features = ["std"]`.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- sequins-sim is ready for Phase 3 Plan 03 (sequins test CLI subcommand)
- run_tests(graph, tests) provides the simulation backend the CLI will call
- render_text() and render_json() provide the two output formats the CLI needs
- SfgInterpreter::with_gain() allows the CLI to pass runtime gain values when available

## Self-Check: PASSED

All files confirmed present. All commits confirmed in git log.

---
*Phase: 03-signal-flow-graph-dsp-simulation*
*Completed: 2026-02-17*
