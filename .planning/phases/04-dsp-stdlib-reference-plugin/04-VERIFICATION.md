---
phase: 04-dsp-stdlib-reference-plugin
verified: 2026-02-17T21:30:00Z
status: passed
score: 15/15 must-haves verified
re_verification: false
human_verification:
  - test: "Load SequinsDelay in Logic Pro and validate delay effect + 4 knobs + state recall"
    expected: "Delay effect audible, all 4 params (time, feedback, cutoff, mix) visible and automatable, state saves/restores on project reload"
    why_human: "Cannot programmatically verify DAW audio processing, parameter display, and state recall — requires human in DAW"
    status: "COMPLETED — Logic Pro validation approved 2026-02-17 (human checkpoint in 04-04 plan)"
known_limitations:
  - "mix param does not behave as true dry/wet knob — at 0% output is fully muted (no parallel dry path). Documented as v1.1 scope item requiring split syntax."
  - "Release binary (target/release/sequins, built 13:29) is stale — predates Phase 4. Debug binary (target/debug/sequins, built 15:01) works correctly. VST3 was built and validated via debug binary."
---

# Phase 04: DSP Stdlib + Reference Plugin Verification Report

**Phase Goal:** The v1 DSL surface is complete — all standard DSP primitives, full parameter syntax, and signal routing — and one reference plugin built in Sequins proves the language
**Verified:** 2026-02-17T21:30:00Z
**Status:** PASSED
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | param declarations parse to ParamDecl AST nodes with name, unit, default, range | VERIFIED | `ParamDecl` struct in `crates/sequins-parser/src/ast.rs:178`; param_decl() combinator in parser.rs; 8 new parser snapshots cover Hz, ms, Linear params |
| 2 | `process { input -> gain(0.5) -> output }` parses to ChainExpr with ordered DspNode list | VERIFIED | `ChainExpr`, `ProcessBlock`, `ProcessStatement` in ast.rs:300-341; chain_expr() combinator at parser.rs:979; 24 parser tests pass |
| 3 | DSP primitive syntax (filter lp(...), delay(...), osc sine(...), adsr(...)) parses to typed DspNode variants | VERIFIED | `DspNode` enum with FilterCall, DelayCall, OscCall, AdsrCall, GainParam variants in ast.rs:242-298; dsp_node() combinator in parser.rs |
| 4 | Existing gain plugin .sqns files without process block continue to parse | VERIFIED | lower_gain_only() in lower.rs:75-78; backward compat path in emit_plugin() at emit.rs:60-162; existing gain plugin snapshot unchanged |
| 5 | Arrow token `->` lexes as Token::Arrow distinct from minus and greater-than | VERIFIED | `Token::Arrow` at token.rs:91-92; DotDot placed before Dot; no conflict since Sequins has no minus token; 21 lexer tests pass |
| 6 | param/filter/delay/osc/env tokens no longer reserved — they are active keywords | VERIFIED | checker.rs comment at line 15: "E0406 'import' reserved — future use" (E0400-E0405 removed); `test_phase4_keywords_not_reserved` passes in sequins-types |
| 7 | ParamDecl values validated: default within range, range min < max, unit types correct | VERIFIED | validate_param_decls() at checker.rs:462; E0310/E0311/E0312 error codes; tests param_default_out_of_range_e0310, param_inverted_range_e0311, param_duplicate_name_e0312 pass |
| 8 | SfgNode enum has Filter, Delay, Oscillator, Envelope, Input variants | VERIFIED | `SfgNode` enum at node.rs:165-187; all 5 new variants present with label() and span() match arms |
| 9 | lower() builds SFG edges from process block chain expressions | VERIFIED | lower_with_process() + lower_chain_expr() in lower.rs; lower() dispatches at lower.rs:72-78; 13 sequins-ir tests pass |
| 10 | Codegen emits FloatParam declarations from param_decls with correct FloatRange per unit | VERIFIED | emit_params_from_decls() at emit.rs:429; FloatRange::Skewed for Hz/Ms, Linear for Db/Linear at emit.rs:547,563; snapshots__emit_params_hz.snap and snapshots__emit_params_linear.snap exist; test_emit_params_hz passes |
| 11 | Codegen emits per-node process body code in topological order | VERIFIED | emit_process_from_sfg() at emit.rs:613; schedule_connected_nodes() filters synthetic nodes; test_emit_process_filter, test_emit_process_gain pass |
| 12 | Simulation interpreter maps all SfgNode types to fundsp units | VERIFIED | interpreter.rs:277-291; SfgNode::Filter → lowpass_hz/highpass_hz/bandpass_hz/notch_hz; DelayBuffer ring buffer at interpreter.rs:66-80; Oscillator → fundsp osc units; Envelope → adsr_live |
| 13 | All 5 DSP primitive reference tests pass | VERIFIED | 6 tests in crates/sequins-sim/tests/dsp_reference.rs: filter_lp, filter_hp, delay_with_feedback, oscillator_sine, adsr_envelope, gain_unity_regression — all pass |
| 14 | SequinsDelay.sqns compiles via `sequins build` without errors | VERIFIED | examples/stereo_delay.sqns exists with correct content; SequinsDelay.vst3 in build/ and ~/Library/Audio/Plug-Ins/VST3/; pluginval strictness 5 passed per SUMMARY |
| 15 | The reference plugin is self-documenting — readable without knowing Rust | VERIFIED | stereo_delay.sqns: 28 lines, 4 params with units/ranges, single process chain, inline comments explaining signal flow; approved by Lex as self-documenting |

**Score:** 15/15 truths verified

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/sequins-lexer/src/token.rs` | Token::Arrow, DotDot, LParen, RParen, Process, Params, Let, active keywords | VERIFIED | Arrow at line 91, DotDot at 97, LParen at 114, RParen at 118, Process at 49, Params at 53, Let at 57; param/filter/delay/osc/env in "Active keywords (Phase 4)" section |
| `crates/sequins-parser/src/ast.rs` | ParamDecl, ParamUnit, ProcessBlock, ChainExpr, DspNode, DspNodeKind AST types | VERIFIED | ParamUnit at 165, ParamDecl at 178, ParamsBlock at 199, FilterMode at 206, Waveform at 218, DspNode at 242, ChainExpr at 307, LetBinding at 316, ProcessStatement at 329, ProcessBlock at 338; Params/Process in TopLevelItem at 351-358 |
| `crates/sequins-parser/src/parser.rs` | param_decl(), process_block(), chain_expr(), dsp_node() parser combinators | VERIFIED | process_block at line 1020, params_block at line 1081, chain_expr uses Token::Arrow at line 979; dsp_node, param_decl combinators present |
| `crates/sequins-types/src/checker.rs` | Removed E0400-E0405 reserved scans, param validation rules | VERIFIED | E0406 only remaining reserved; validate_param_decls() at line 462; TypedAst with params/process fields at lines 44-56 |
| `crates/sequins-ir/src/node.rs` | SfgNode::Filter, Delay, Oscillator, Envelope, Input variants | VERIFIED | FilterNode, DelayNode, OscillatorNode, EnvelopeNode structs; IrParamDecl; SfgNode enum with all Phase 4 variants at lines 165-222 |
| `crates/sequins-ir/src/lower.rs` | Extended lower() reading process block and params from TypedAst | VERIFIED | lower() at line 61; lower_with_process() and lower_gain_only() dispatch at lines 72-78; lower_param_decl() and derive_display_name() |
| `crates/sequins-ir/src/graph.rs` | Extended SfgGraph with param_decls field | VERIFIED | param_decls: Vec<IrParamDecl> at line 53; schedule_connected_nodes(), predecessors(), node_data() methods added |
| `crates/sequins-codegen/src/emit.rs` | emit_params_from_decls(), emit_process_from_sfg() for Phase 4 codegen | VERIFIED | emit_params_from_decls() at line 429; FloatRange::Skewed at lines 547, 563; emit_process_from_sfg() at line 613; emit_plugin() Phase 4 dispatch at line 60 |
| `crates/sequins-sim/src/interpreter.rs` | SfgInterpreter handling all SfgNode variants with fundsp units | VERIFIED | DelayBuffer struct at line 66; SfgNode::Filter at line 277; fundsp lowpass_hz/highpass_hz/bandpass_hz/notch_hz at lines 288-291; with_param() builder method present |
| `crates/sequins-sim/tests/dsp_reference.rs` | 6 DSP reference integration tests | VERIFIED | File exists; 6 tests verified: filter_lp, filter_hp, delay_with_feedback, oscillator_sine, adsr_envelope, gain_unity_regression; all pass |
| `examples/stereo_delay.sqns` | SequinsDelay reference plugin source — exercises params, filter, delay, gain, and -> routing | VERIFIED | File exists; contains plugin SequinsDelay, params {time/ms, feedback, cutoff/Hz, mix}, process chain with delay+filter+gain |

### Key Link Verification

| From | To | Via | Status | Details |
|------|-----|-----|--------|---------|
| `crates/sequins-lexer/src/token.rs` | `crates/sequins-parser/src/parser.rs` | Token::Arrow consumed by chain_expr() | VERIFIED | Token::Arrow at parser.rs:979 in chain_expr; Token::Params at line 1081 in params_block; Token::Process at line 1020 in process_block |
| `crates/sequins-parser/src/ast.rs` | `crates/sequins-parser/src/parser.rs` | parser_raw() builds RawDspNode/RawChainExpr → parse() converts to ParamDecl/ProcessBlock | VERIFIED | ParamDecl constructed in parse() at parser.rs:290 from RawParamDecl spans; ChainExpr/ProcessBlock built via raw intermediates |
| `crates/sequins-types/src/checker.rs` | `crates/sequins-ir/src/lower.rs` | TypedAst carries params and process blocks; lower() reads them | VERIFIED | TypedAst.params/process consumed by lower() at lower.rs:64-78; TypedAst fields defined at checker.rs:44-56 |
| `crates/sequins-ir/src/node.rs` | `crates/sequins-ir/src/lower.rs` | lower() creates SfgNode::Filter/Delay/etc from ProcessBlock DspNode variants | VERIFIED | SfgNode::Filter/Delay/Oscillator/Envelope constructed in lower_chain_expr(); pattern "SfgNode::Filter" used in lower.rs |
| `crates/sequins-codegen/src/emit.rs` | `crates/sequins-ir/src/graph.rs` | emit reads graph.param_decls for FloatParam generation | VERIFIED | graph.param_decls accessed at emit.rs:60; schedule_connected_nodes() called in emit_process_from_sfg() |
| `crates/sequins-sim/src/interpreter.rs` | `crates/sequins-ir/src/node.rs` | simulate() matches on SfgNode::Filter/Delay/Oscillator/Envelope | VERIFIED | SfgNode::Filter matched at interpreter.rs:277; fundsp units constructed per FilterMode |
| `examples/stereo_delay.sqns` | `crates/sequins-codegen/src/emit.rs` | sequins build produces VST3 via codegen | VERIFIED | SequinsDelay.vst3 exists in build/ and ~/Library/Audio/Plug-Ins/VST3/; built via debug binary (target/debug/sequins, built 15:01 post-Phase-4) |

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| LANG-03 | 04-01, 04-02 | Plugin can declare parameters with type, range, default, and unit | SATISFIED | ParamDecl AST node fully implements `param freq: Hz = 440 [20..20000]`; validate_param_decls() enforces constraints; IrParamDecl passes metadata to codegen |
| LANG-04 | 04-01, 04-02 | Signal chain uses `->` operator to route audio | SATISFIED | Token::Arrow in lexer; chain_expr() in parser; ChainExpr/ProcessBlock in AST; lower_with_process() builds SFG edges from `->` chains |
| LANG-07 | 04-01, 04-04 | Parameter declarations are self-documenting | SATISFIED | stereo_delay.sqns demonstrates self-documenting style: `param time: ms = 400 [50..2000]` reads as spec; inline comments explain signal flow; Lex confirmed readability in Logic Pro validation |
| DSP-02 | 04-03 | Built-in biquad filter with mode switch (LP/HP/BP/notch) | SATISFIED | FilterNode with FilterMode enum (Lp/Hp/Bp/Notch); codegen emits RBJ biquad coefficients; simulation uses fundsp lowpass_hz/highpass_hz/bandpass_hz/notch_hz; filter LP and HP reference tests pass |
| DSP-03 | 04-03 | Built-in delay line primitive | SATISFIED | DelayNode with time_param and feedback_param; DelayBuffer ring buffer in interpreter; delay+feedback reference test passes; stereo_delay.sqns uses delay with 400ms/50..2000ms range |
| DSP-04 | 04-03 | Built-in sine oscillator primitive | SATISFIED | OscillatorNode with Waveform enum (Sine/Saw/Square/Triangle); fundsp sine_hz/saw_hz/square_hz/triangle_hz mapping; oscillator_sine reference test passes |
| DSP-05 | 04-03 | Built-in ADSR envelope primitive | SATISFIED | EnvelopeNode with attack/decay/sustain/release params; adsr_live fundsp integration with gate protocol; adsr_envelope reference test passes |
| POC-01 | 04-04 | One complete reference plugin (effect) built in Sequins that loads and runs in a DAW | SATISFIED | examples/stereo_delay.sqns compiles to SequinsDelay.vst3; installed in ~/Library/Audio/Plug-Ins/VST3/; pluginval strictness 5 passed; Logic Pro validation approved by Lex 2026-02-17 |

All 8 requirements: SATISFIED. No orphaned requirements detected.

### Anti-Patterns Found

| File | Pattern | Severity | Impact |
|------|---------|----------|--------|
| `target/release/sequins` | Stale release binary (built 13:29, before Phase 4) | INFO | Release binary rejects param/filter/delay with E0400-E0402; debug binary (built 15:01) works correctly; VST3 was built via debug binary and is valid |

No blocker anti-patterns in source code. No TODO/FIXME/placeholder comments in key files. No empty implementations. No Mutex in generated plugin code (`test_no_mutex_in_generated_code` passes).

### Human Verification Required

#### 1. Logic Pro Plugin Validation

**Test:** Load SequinsDelay as a VST3 insert effect in Logic Pro. Play audio through it. Test all 4 knobs (time, feedback, cutoff, mix). Save project, close, reopen, verify state recall.
**Expected:** Delay effect audible; time changes delay length; feedback controls repeat decay; cutoff controls echo brightness; mix controls level; state restores.
**Why human:** Cannot programmatically verify DAW audio processing, parameter display, or state recall.
**Status:** COMPLETED — Logic Pro validation APPROVED 2026-02-17 by Lex (human checkpoint task in 04-04-PLAN.md).

**Known limitation from Logic Pro session:** The `mix` param does not behave as a true dry/wet knob — at 0% the output is fully muted rather than passing dry signal through. This is by design: `gain(mix)` applies mix as a straight multiplier on the wet chain with no parallel dry path. True dry/wet requires v1.1 split syntax. Documented as v1.1 scope item, not a bug.

### Test Results

| Crate | Tests | Passed | Failed |
|-------|-------|--------|--------|
| sequins-lexer | 21 | 21 | 0 |
| sequins-parser | 24 | 24 | 0 |
| sequins-types | 22 | 22 | 0 |
| sequins-ir | 13 | 13 | 0 |
| sequins-codegen | 12 | 12 | 0 |
| sequins-sim (unit) | 15 | 15 | 0 |
| sequins-sim (dsp_reference) | 6 | 6 | 0 |
| **Total** | **113** | **113** | **0** |

### Commits Verified

| Commit | Plan | Description |
|--------|------|-------------|
| 4a7d5fd | 04-01 Task 1 | feat(04-01): extend lexer with Arrow, DotDot, Dot, parens, and Phase 4 keywords |
| addc9fe | 04-01 Task 2 | feat(04-01): add Phase 4 AST types and parser for params + process blocks |
| b111a7b | 04-02 Task 1 | feat(04-02): type checker — remove reserved errors, extend TypedAst, add param validation |
| 899207f | 04-02 Task 2 | feat(04-02): extend SfgNode, lower(), and SfgGraph for DSP primitives and process blocks |
| 5ac5381 | 04-03 Task 1 | feat(04-03): extend codegen to emit FloatParam decls and DSP process bodies |
| b8ed4ad | 04-03 Task 2 | feat(04-03): extend sim interpreter for all DSP primitives with reference tests |
| 1b54a17 | 04-04 Task 1 | feat(04-04): write SequinsDelay.sqns and build to VST3 |

All 7 commits verified present in git log.

### Notable Deviations (Auto-Fixed)

All deviations from plans were caught and auto-fixed during execution. Key ones:

1. **DspNode::LiteralFloat added** (04-01) — `q: 0.7` in named args requires a float literal DspNode variant; plan omitted this.
2. **Float regex tightened** (04-01) — `[0-9]+\.[0-9]+` (was `[0-9]*`) prevents `20.` consuming first dot of `..` in range syntax.
3. **DspNode::GainParam added** (04-04) — `gain(mix)` where `mix` is a declared param requires separate AST variant from `gain(0.5)`; enables DAW automation.
4. **DSP state fields auto-emitted** (04-04) — Phase 4 plugin struct must auto-emit delay_buf_l/r, biquad state fields based on SFG nodes; plan didn't specify this.
5. **initialize() callback added** (04-04) — sample_rate must be captured from nih-plug's initialize(), not process(); required for delay/filter math.

---

*Verified: 2026-02-17T21:30:00Z*
*Verifier: Claude (gsd-verifier)*
