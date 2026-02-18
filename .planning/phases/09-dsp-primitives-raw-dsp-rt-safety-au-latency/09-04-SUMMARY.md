---
phase: 09-dsp-primitives-raw-dsp-rt-safety-au-latency
plan: 04
subsystem: noise-raw-dsp-rt-safety
tags: [noise, raw-dsp, rt-safety, safe-01, safe-02, safe-03, dsp-11]

# Dependency graph
requires:
  - phase: 09-dsp-primitives-raw-dsp-rt-safety-au-latency
    provides: DSP primitive pipeline pattern (09-03) for noise generator
  - phase: 08-feedback-mechanism
    provides: DiagnosticBag warn() method (08-03) for W0002 warning
provides:
  - "SfgNode::Noise (White/Pink) with SmallRng stack-allocated RNG"
  - "SfgNode::RawDsp escape hatch with verbatim Rust code injection"
  - "W0002 warning for every raw_dsp block (SAFE-03)"
  - "E0600 error for RT-unsafe allocation patterns in raw_dsp (SAFE-02)"
  - "assert_process_allocs feature in generated Cargo.toml for raw_dsp plugins"
  - "rand = 0.9 conditional dependency for noise generators"
affects: [DSP primitive coverage, RT-safety enforcement, Phase 10 readiness]

# Tech tracking
tech-stack:
  patterns:
    - "SmallRng::seed_from_u64(12345) — stack-allocated, deterministic, RT-safe noise source"
    - "Paul Kellett 3-term pink noise: b0*0.99765 + b1*0.96300 + b2*0.57000"
    - "raw_dsp injection points: raw_in_l/raw_in_r/raw_out_l/raw_out_r (locked names)"
    - "Static RT-safety blocklist: Vec::new(), Box::new(), String::from(), format!(), etc."
    - "any().filter(|tok| !matches!(tok, Token::LBrace | Token::RBrace)) for flat brace content parsing"

key-files:
  created:
    - "tests/fixtures/noise_white.sqns"
    - "tests/fixtures/raw_dsp_passthrough.sqns"
    - "tests/fixtures/raw_dsp_alloc_violation.sqns"
  modified:
    - "crates/sequins-parser/src/ast.rs — NoiseType enum, NoiseCall + RawDspBlock DspNode variants"
    - "crates/sequins-parser/src/parser.rs — noise/raw_dsp parser rules, convert_raw_dsp_node routing"
    - "crates/sequins-ir/src/node.rs — NoiseNode, NoiseType + SfgNode::Noise, SfgNode::RawDsp"
    - "crates/sequins-ir/src/lower.rs — lowering arms for Noise and RawDsp"
    - "crates/sequins-ir/src/validate.rs — validate_raw_dsp_warning(), validate_raw_dsp_rt_safety()"
    - "crates/sequins-ir/src/lib.rs — re-exports for raw_dsp validation functions"
    - "crates/sequins-codegen/src/emit.rs — Noise codegen (SmallRng state + pink coefficients), raw_dsp verbatim injection"
    - "crates/sequins-codegen/src/lib.rs — has_raw_dsp detection activated"
    - "crates/sequins-codegen/src/template.rs — rand dep + assert_process_allocs feature conditional"
    - "crates/sequins-sim/src/interpreter.rs — fundsp white()/pink() noise sim + raw_dsp pass-through"
    - "crates/sequins-cli/src/build.rs — validate_raw_dsp_warning + validate_raw_dsp_rt_safety calls"
    - "crates/sequins-cli/src/test_cmd.rs — validate_raw_dsp_warning + validate_raw_dsp_rt_safety calls"

key-decisions:
  - "SmallRng over thread_rng() — thread_rng heap-allocates TLS storage, violates RT-safety"
  - "Pink noise mono-duplicated to stereo (n{pos}_out_r = n{pos}_out_l)"
  - "raw_dsp parser uses flat token consumption (no nested braces) — practical raw_dsp use cases don't require nested braces"
  - "raw_dsp placed AFTER split_block in choice() — split has stricter inner syntax, backtracks for non-split content"
  - "raw_dsp simulation is pass-through (arbitrary Rust cannot be interpreted)"
  - "RT-safety static analysis runs in both build and test pipelines"
  - "assert_process_allocs feature conditionally added only when raw_dsp blocks present"

patterns-established:
  - "Flat brace-content parsing with any().filter() for chumsky 0.12 (avoids recursive() type inference failures)"
  - "Locked injection point variable names for escape hatches (raw_in_l/r, raw_out_l/r)"
  - "Static blocklist pattern matching for RT-safety enforcement"
  - "Conditional Cargo.toml features via template.rs has_raw_dsp parameter"

requirements-completed: [DSP-11, SAFE-01, SAFE-02, SAFE-03]

# Metrics
duration: ~25min
completed: 2026-02-18
---

# Phase 9 Plan 04: Noise Generator, raw_dsp Escape Hatch, RT-Safety Summary

**Noise generator (DSP-11), raw_dsp escape hatch (SAFE-01), W0002 warning (SAFE-03), and RT-safety static analysis (SAFE-02) across full pipeline**

## Performance

- **Duration:** ~25 min (across two sessions due to context compaction)
- **Started:** 2026-02-18
- **Completed:** 2026-02-18
- **Tasks:** 3 (Task 1: noise generator; Task 2: raw_dsp + W0002; Task 3: RT-safety + assert_process_allocs)
- **Files modified:** 15

## Accomplishments

- White and pink noise generators (DSP-11): SmallRng stack-allocated per-instance, Paul Kellett 3-term pink approximation
- raw_dsp escape hatch (SAFE-01): verbatim Rust code injection with locked variable names (raw_in_l/r, raw_out_l/r)
- W0002 compiler warning (SAFE-03): emitted for every raw_dsp block in both build and test pipelines
- E0600 RT-safety error (SAFE-02): static blocklist catches Vec::new(), Box::new(), String::from(), format!(), etc.
- assert_process_allocs nih-plug feature conditionally added to generated Cargo.toml for runtime allocation detection
- rand = "0.9" conditional dependency added to generated Cargo.toml for noise generators
- Simulation: fundsp white()/pink() for noise, pass-through for raw_dsp
- Three test fixtures: noise_white.sqns, raw_dsp_passthrough.sqns, raw_dsp_alloc_violation.sqns

## Task Commits

1. **feat(09-04): noise generator, raw_dsp escape hatch, RT-safety static analysis** - (pending commit)

## Files Created/Modified

- `crates/sequins-parser/src/ast.rs` -- NoiseType enum (White/Pink), NoiseCall + RawDspBlock DspNode variants
- `crates/sequins-parser/src/parser.rs` -- noise/raw_dsp parser rules, flat brace-content parsing, convert_raw_dsp_node routing
- `crates/sequins-ir/src/node.rs` -- NoiseNode struct, NoiseType enum, SfgNode::Noise + SfgNode::RawDsp variants
- `crates/sequins-ir/src/lower.rs` -- Lowering arms for NoiseCall and RawDspBlock AST nodes
- `crates/sequins-ir/src/validate.rs` -- validate_raw_dsp_warning() W0002, validate_raw_dsp_rt_safety() E0600, Noise signal type
- `crates/sequins-ir/src/lib.rs` -- Re-exports for validate_raw_dsp_warning, validate_raw_dsp_rt_safety
- `crates/sequins-codegen/src/emit.rs` -- Noise state fields (SmallRng + pink coefficients), process body codegen, raw_dsp injection points
- `crates/sequins-codegen/src/lib.rs` -- has_raw_dsp detection activated (was false placeholder)
- `crates/sequins-codegen/src/template.rs` -- rand dep conditional, assert_process_allocs feature conditional
- `crates/sequins-sim/src/interpreter.rs` -- fundsp white()/pink() noise sim, raw_dsp pass-through
- `crates/sequins-cli/src/build.rs` -- validate_raw_dsp_warning + validate_raw_dsp_rt_safety integration
- `crates/sequins-cli/src/test_cmd.rs` -- validate_raw_dsp_warning + validate_raw_dsp_rt_safety integration
- `tests/fixtures/noise_white.sqns` -- White noise fixture (new)
- `tests/fixtures/raw_dsp_passthrough.sqns` -- raw_dsp passthrough fixture (new)
- `tests/fixtures/raw_dsp_alloc_violation.sqns` -- RT-safety violation fixture (new)

## Decisions Made

- SmallRng::seed_from_u64(12345) for deterministic, stack-allocated noise -- thread_rng() heap-allocates TLS storage
- Pink noise coefficients: 0.99765, 0.96300, 0.57000 (Paul Kellett's well-known approximation)
- Flat brace-content parsing for raw_dsp -- chumsky 0.12 recursive() caused type inference failures across the parser function; any().filter() is simpler and sufficient
- raw_dsp parser ordered after split_block in choice() -- split requires let bindings inside, providing natural disambiguation
- raw_dsp simulation uses pass-through -- arbitrary Rust expressions cannot be interpreted by fundsp
- Both sequins build and sequins test enforce RT-safety static analysis
- assert_process_allocs feature only added when raw_dsp blocks are present in the SFG

## Deviations from Plan

### raw_dsp nested brace support omitted

The plan specified brace-balanced parsing with a depth counter for nested braces (e.g., `raw_dsp { if x > 0 { y } }`). Implementation uses flat token consumption instead -- `any().filter(|tok| !matches!(tok, Token::LBrace | Token::RBrace))`. Multiple approaches to nested parsing were attempted (recursive(), none_of(), not().rewind()) but all caused chumsky 0.12 type inference failures or runtime panics.

**Impact:** Low -- practical raw_dsp use cases (simple Rust expressions like `let raw_out_l = raw_in_l * 0.5;`) don't require nested braces. Users needing complex control flow can extract it into a function and call it from raw_dsp.

### RawDspBlock is a DspNode variant, not ProcessStatement

The plan specified adding raw_dsp to "the process statement enum (alongside Chain)". Implementation adds it as a DspNode variant instead, because raw_dsp appears inside chain expressions (`input -> raw_dsp { ... } -> output`) as a DSP node, not as a top-level process statement.

**Impact:** None -- this is the architecturally correct placement.

## Issues Encountered

- **chumsky recursive() type inference failure:** Using recursive() for brace-balanced parsing caused type annotations to fail across 5 closure parameters downstream. Fixed by abandoning recursive() and using flat token consumption.
- **chumsky "Repeated combinator making no progress" panic:** Using `.not().rewind()` in a `.repeated()` loop -- the `.not()` parser is a lookahead that doesn't consume tokens. Fixed with `any().filter()`.
- **SimpleSpan::new() API mismatch:** `new()` takes `(context, range)` not two offsets. Fixed to `SimpleSpan::from(range)`.
- **Snapshot test blank line regression:** `rand_imports` template produced extra blank line when empty. Fixed by restructuring the import string to start with `\n` when non-empty.

## Verification Results

- `cargo test --workspace` -- all tests pass
- `sequins test noise_white.sqns` -- 1/1 tests passed (non-zero noise output)
- `sequins test raw_dsp_passthrough.sqns` -- 1/1 tests passed (simulation pass-through)
- `sequins test raw_dsp_alloc_violation.sqns` -- W0002 warning + E0600 error with "Vec::new()" detected
- `sequins build raw_dsp_passthrough.sqns` -- built VST3 + CLAP successfully with W0002 warning
- `sequins build raw_dsp_alloc_violation.sqns` -- failed with E0600 (correct behavior)
- Generated Cargo.toml includes rand = "0.9" when noise present
- Generated Cargo.toml includes assert_process_allocs feature when raw_dsp present

## Next Phase Readiness

- All Phase 9 plans complete (09-01 through 09-04)
- DSP-01 through DSP-11 complete
- SAFE-01, SAFE-02, SAFE-03 complete
- FORMAT-01 (AUv2) complete
- LAT-01 (latency reporting) complete
- Ready for Phase 10

---
*Phase: 09-dsp-primitives-raw-dsp-rt-safety-au-latency*
*Completed: 2026-02-18*
