# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-02-17)

**Core value:** A music producer with no coding knowledge can direct Claude to build a professional, sellable audio plugin using Sequins — and the result is correct, performant, and production-ready on the first try.
**Current focus:** Milestone v1.1 — Ship-Ready Language

## Current Position

Phase: 10 — Regression Hardening and Reference Plugin
Plan: 1 of 2 complete (10-01 done)
Status: Plan 10-01 complete (snapshot audit + POC-02 reference plugin fixture + codegen snapshot locked)
Last activity: 2026-02-18 — 10-01 complete (snapshot regression audit + reference plugin)

**Progress bar:** Phase 10 of 10 (Phases 1-9 complete, Phase 10 in progress — 1 of 2 plans done)

## Performance Metrics

**Velocity:**
- Total plans completed: 14 (all v1.0)
- Average duration: 7.0 min
- Total execution time: ~1.82 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01-compiler-frontend | 4 | 20 min | 5 min |
| 02-codegen-shippable-slice | 4 | 27 min | 6.8 min |
| 03-signal-flow-graph-dsp-simulation | 3 of 3 | ~34 min | 11.3 min |
| 04-dsp-stdlib-reference-plugin | 4 of 4 | ~53 min | 13.3 min |
| 05-verification-documentation-cleanup | 1 of 1 | 4 min | 4 min |

**Recent Trend:**
- Last 5 plans: 8 min
- Trend: consistent

*Updated after each plan completion*
| Phase 06-ir-foundation-codegen-refactor P01 | 6 | 2 tasks | 4 files |
| Phase 06-ir-foundation-codegen-refactor P02 | 18 | 3 tasks | 7 files |
| Phase 07 P01 | 7 | 2 tasks | 10 files |
| Phase 07 P02 | 11 | 2 tasks | 8 files |
| Phase 07 P04 | 6 | 2 tasks | 5 files |
| Phase 07 P03 | 10 | 2 tasks | 11 files |
| Phase 08-feedback-mechanism P01 | 8 | 2 tasks | 7 files |
| Phase 08-feedback-mechanism P02 | 35 | 2 tasks | 12 files |
| Phase 08-feedback-mechanism P03 | 6 | 2 tasks | 10 files |
| Phase 09-dsp-primitives-raw-dsp-rt-safety-au-latency P02 | 10 | 2 tasks | 9 files |
| Phase 09-dsp-primitives-raw-dsp-rt-safety-au-latency P03 | 8 | 2 tasks | 10 files |
| Phase 09-dsp-primitives-raw-dsp-rt-safety-au-latency P04 | 25 | 3 tasks | 15 files |
| Phase 10 P01 | 4 | 2 tasks | 4 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- [Roadmap]: Shippable slice gate — gain plugin loads in Logic Pro before any DSL feature expands. Phase 2 is the gate; Phase 3+ cannot start until it passes. **GATE CLEARED 2026-02-17.**
- [Roadmap]: SFG IR built twice — a minimal stub in Phase 2 (enough for gain→output), then full implementation in Phase 3. This lets Phase 2 ship without waiting for the full IR.
- [Roadmap]: TDD is enforced at every phase — each crate has snapshot tests covering its input/output contracts before moving to the next plan.
- [01-01]: Severity::Error only — no warnings tier per CONTEXT.md locked decision
- [01-01]: render_text returns String (not stdout side-effect) — enables test assertions without capturing stdout
- [01-01]: Error code scheme: E0001-E0099 lexer, E0100-E0299 parser, E0300-E0399 type checker, E0400-E0449 reserved-not-yet
- [01-01]: render_json wraps diagnostics in DiagnosticsOutput{diagnostics, error_count} — always valid JSON
- [01-01]: CI runs on macos-latest + ubuntu-latest — primary target is macOS, Linux catches platform-specific bugs
- [01-02]: lex() returns impl ValueInput not a named TokenStream type alias — Stream::from_iter().map() returns MappedInput, not Stream; impl trait avoids the mismatch and matches chumsky parser bounds directly
- [01-02]: Line comment skip uses #[logos(skip(r"//[^\n]*", allow_greedy = true))] — logos 0.16 requires allow_greedy for [^\n]* patterns; the tuple form of #[logos(skip)] enables this flag
- [01-02]: lex_vec() separate from lex() — snapshot tests need Vec<(Token, SimpleSpan)>, production parsers need impl ValueInput; two clear-intent functions
- [01-03]: Two-stage parse: parser_raw() returns raw spans, parse() extracts name string from src — avoids threading &str into chumsky map_with closures across 'src lifetime boundary
- [01-03]: RichPattern::Token(maybe_ref) — chumsky 0.12 Rich errors wrap expected tokens in RichPattern enum; must pattern-match on Token variant to extract the token (no .as_ref() method)
- [01-03]: AudioContext::Unknown initialized by parser on all AST nodes — type checker (Plan 04) resolves to AudioPath/NonAudioPath without AST restructuring (LANG-08 design-in-now)
- [01-04]: Parser accepts SnakeIdent as plugin name so wrong-case lowercase names (gain) reach the type checker for E0300 instead of generic E0101
- [01-04]: Reserved keyword pre-scan runs on raw token stream (lex_vec) before parsing — eliminates E0100 generic errors in favor of precise E04xx phase hints
- [01-04]: camelCase names like myGain produce parser-level errors — lexer splits my + Gain into two tokens, known limitation documented, not worth changing locked lexer snapshots
- [02-01]: source_line hardcoded to 1 in Phase 2 SFG stub — lower() lacks raw source string; plugin is always declared at line 1; Phase 3 will thread source through for exact byte-to-line conversion
- [02-01]: crate_name() returns all-lowercase with no separators — "GainPlugin" → "gainplugin" matching Cargo package name convention; bundle display name comes from bundler.toml separately
- [02-01]: GainNode param_name hardcoded to "gain" — .sqns param syntax is Phase 4; gain is implicit for shippable slice
- [02-01]: SfgGraph is a flat struct in Phase 2 — Phase 3 replaces internals with petgraph DAG; public API (plugin_name, crate_name, gain_node) kept stable for codegen
- [02-02]: String template codegen (indoc::formatdoc!) preferred over quote!/syn/prettyplease — formatdoc! preserves // GENERATED: comments which prettyplease strips
- [02-02]: emit_plugin() and write_project() do NOT run rustfmt — separation of concerns; CLI (Plan 02-03) is responsible for formatting
- [02-02]: DefaultHasher two-pass for VST3 class ID (deterministic, no external dep); Phase 3+ should switch to stable hash (FNV-1a/SHA-256)
- [02-03]: cargo xtask alias in .cargo/config.toml is required in generated project — cargo has no built-in xtask subcommand; the alias is `run --package xtask --`
- [02-03]: nih-plug rev updated to verified HEAD 28b149ec — research-phase placeholder 7ec69d0 was not a real commit
- [02-03]: bundler.toml uses [crate_name] table syntax (not [package.metadata.bundler]) — nih_plug_xtask parses it as HashMap<crate_name, PackageConfig>; correct format gives PascalCase bundle name
- [02-03]: nih-plug chdir_workspace_root finds leftmost ancestor with Cargo.toml — generated project must be outside Sequins source tree; this is the natural case for real users
- [02-04]: gen_dir is ~/.sequins/generated/{crate_name}/ — chdir_workspace_root() walked up past .sequins-generated/ into Sequins workspace where gainplugin is unknown; home-dir location is always outside any workspace
- [02-04]: pluginval at strictness level 5 passes GainPlugin.vst3 — all 15 test suites green (audio processing, automation, buses, state, editor, etc.)
- [02-04]: Ad-hoc codesign confirmed sufficient for Logic Pro on Apple Silicon — no security prompt, plugin loads cleanly
- [03-01]: SfgGraph keeps pub(crate) dag/gain_idx/output_idx — encapsulated from external crates; sequins-codegen public API unchanged
- [03-01]: Cycle detection = petgraph::algo::toposort + custom DFS path reconstruction — toposort only gives one offending node, not full cycle path; DFS from that node reconstructs the human-readable "gain -> output -> gain" message
- [03-01]: SfgNode::Gain span is SimpleSpan(0..0) placeholder — Phase 4 will thread byte offsets through TypedAst for exact source mapping
- [03-01]: DefaultHasher→FnvHasher changes class ID values — one-time intentional breaking change; now permanently stable across Rust toolchain versions
- [03-01]: E0500–E0549 range assigned to graph validation errors (Phase::Graph); previously E0500+ was "reserved for future phases"
- [03-02]: fundsp prelude32::mul() takes f32 (not f64) — research doc incorrectly noted f64; prelude32 API is f32 throughout; confirmed from source
- [03-02]: An<X: AudioNode + Sync + Send> implements AudioUnit via blanket impl in audiounit.rs — Box::new(mul(gain)) gives Box<dyn AudioUnit> directly
- [03-02]: schedule_nodes() added to SfgGraph public API — schedule() returns Vec<NodeIndex> (petgraph internal); external crates need SfgNode data in topological order
- [03-02]: output_matches_reference compares up to reference.len() samples — reference is a partial spec; longer output with matching prefix passes
- [03-02]: fundsp features=["std"] required — default-features=false removes std which resample.rs needs for Vec/vec!; files/fft still excluded
- [Phase 03]: Ast changed from enum Ast::Plugin to struct Ast { items: Vec<TopLevelItem> } — enables test blocks alongside plugin at top level
- [Phase 03]: Token::Test no longer reserved (E0407 removed) — test blocks active in Phase 3
- [Phase 03]: TypedAst.tests: Vec<TestDecl> passes test blocks to CLI without type-checking — sequins-sim validates assertion correctness
- [04-01]: Float regex changed from `[0-9]+\.[0-9]*` to `[0-9]+\.[0-9]+` — trailing-dot floats not valid; prevents `20.` consuming first `.` of range `..` in `[20..20000]`
- [04-01]: DspNode::LiteralFloat added — named arg values like `q: 0.7` require a literal float DspNode; plan omitted this variant
- [04-01]: gain_call parser matches any SnakeIdent+(float) structurally; type checker (Plan 04-02) validates ident is "gain"
- [04-01]: Params/Process TopLevelItem variants pass through type checker without validation — Phase 4 type checker is Plan 04-02
- [04-01]: DotDot token `..` added (not two Dot tokens) — simpler range parser, no ambiguity with channel access `.`
- [04-02]: E0400-E0405 reserved keyword scan removed — param/filter/delay/osc/env/route are now active Phase 4 keywords; only Token::Import (E0406) remains reserved
- [04-02]: TypedAst extended with params: Vec<ParamDecl> and process: Option<ProcessBlock> — backward compat via empty vec and None for existing .sqns files
- [04-02]: validate_param_decls() checks E0311 (inverted range) before E0310 (default out of range) — avoids misleading errors on malformed ranges
- [04-02]: IrParamDecl.unit re-uses sequins_parser::ParamUnit directly — sequins-ir adds sequins-parser as direct dep; avoids type duplication/drift
- [04-02]: lower() two-case dispatch: process block present → lower_with_process(); absent → lower_gain_only() (clean separation of backward compat)
- [04-02]: let bindings in process blocks = HashMap<String, NodeIndex> alias — no new SFG node added; purely a name handle for an existing node index
- [04-02]: Synthetic placeholder GainNode in process-block graphs satisfies SfgGraph.gain_idx — real codegen extension for process blocks in 04-03
- [04-03]: schedule_connected_nodes() added to SfgGraph — filters nodes with no edges (synthetic placeholder gain nodes from lower_with_process); prevents spurious code emission in Phase 4 process body
- [04-03]: emit_params_from_decls() generates both #[derive(Params)] struct AND Default impl — single public function per plan spec; Hz/Ms→Skewed{skew_factor(-2.0)}, Db/Linear→Linear
- [04-03]: adsr_live gate protocol: gate=0 first sample initializes release_start to time=0; attack triggers when release_start >= 0 && gate > 0. Without initial gate=0, envelope stays silent
- [04-03]: NodeIndex re-exported from sequins-ir for sequins-sim multi-node routing — avoids direct petgraph dep in sequins-sim
- [04-03]: Multi-node signal routing uses HashMap<NodeIndex, Vec<f32>>; predecessor signals summed; zero-input nodes (osc, adsr) ignore predecessor signal
- [04-04]: gain(param_name) requires DspNode::GainParam — gain_call parser only accepted literal floats; added gain_call_param branch for SnakeIdent in parens
- [04-04]: Phase 4 plugin struct auto-emits DSP state fields based on SFG node presence (delay_buf, biquad state, sample_rate) — these persist across process() calls
- [04-04]: initialize() captures host sample_rate into self.sample_rate — process() has no direct access to buffer_config.sample_rate in nih-plug API
- [04-04]: Output node writes *out_l/*out_r back to buffer — nih-plug in-place processing requires explicit write-back; earlier code had only a comment here
- [Phase 05]: osc_adsr.sqns uses declared params (not literals in named args) — codegen reads self.params.{name}.smoothed.next() so params must be declared in the params block
- [06-01]: QUAL-01 snapshots accepted at plan start — ground truth before any v1.1 codegen changes touch emit.rs; emit_from_fixture() helper drives full .sqns → emit_plugin() pipeline
- [06-01]: schedule_connected_nodes_indexed() reuses filter predicate from schedule_connected_nodes() with .enumerate() — no new filtering logic, position sequencing is correct by construction
- [Phase 06-ir-foundation-codegen-refactor]: run_adsr() changed to static fn taking &mut state refs — avoids borrow checker conflict with indexed struct fields; callers use Self::run_adsr()
- [Phase 06-ir-foundation-codegen-refactor]: signal_l/signal_r replaced by per-node named buses n{pos}_out_l/r — foundation for Phase 7 parallel routing
- [Phase 07]: CLAP_ID format is com.sequins.{plugin_name.to_lowercase()} — deterministic, permanent per FMT-03, no hashing needed
- [Phase 07]: impl ClapPlugin added after nih_export_vst3!() in both Phase 3 and Phase 4 codegen paths — same pattern for both
- [Phase 07]: build.rs CLAP bundle copy is conditional and handles both directory (macOS) and file (Linux) formats
- [Phase 07-02]: FnCall3/FnCall2 generic parser: disambiguate mix/add/multiply by function name span in convert stage, not by named parsers
- [Phase 07-02]: SplitBlock desugars at convert_raw_process_block() level — enables multiple Let statements from single SplitBlock position
- [Phase 07-02]: Mix/Add/Multiply IR nodes use continue to skip chain edge; predecessors from named bindings only
- [Phase 07-02]: node_to_position() and schedule_connected_with_idx() added for Plan 07-03 multi-predecessor codegen lookups
- [Phase 07]: validate_signal_types() takes &mut DiagnosticBag — accumulates E0420 alongside E0500 in same bag for unified error rendering
- [Phase 07]: SignalType enum defined locally in validate.rs — avoids cross-crate coupling; only validation code needs it
- [Phase 07]: Multiply output classified as Audio regardless of modulator type — audio * control = audio (semantically correct for LFO modulation)
- [Phase 07-03]: predecessors() reversed to FIFO order — petgraph StableDiGraph edges_directed(Incoming) is LIFO; preds.reverse() ensures preds[0]=a for mix(a,b,amount) semantics
- [Phase 07-03]: Mix/Add/Multiply handled in simulate() before process_node() — need individual predecessor signals for correct crossfade/add/multiply semantics; process_node() API unchanged
- [Phase 07-03]: emit_process_from_sfg() uses schedule_connected_with_idx() loop — provides NodeIndex for predecessors() calls on all nodes; idx_to_pos map replaces pos-1 assumption for Output and all other nodes
- [Phase 08-feedback-mechanism]: EdgeKind(Signal|Feedback) on StableDiGraph edges; schedule()/predecessors()/graph_validate() use EdgeFiltered signal-only views; feedback_predecessors() is additive; validate_feedback_loops() emits E0321 for algebraic loops (ROUTE-06)
- [Phase 08-02]: Feedback write-back emitted at END of sample loop (after all DSP nodes) — ensures source node output computed before feedback state update; this is the ROUTE-05 1-sample-delay guarantee
- [Phase 08-02]: Token::Feedback conflicts with named arg key in delay(feedback: param) — fixed by accepting Token::Feedback in named_arg_key choice() parser
- [Phase 08-02]: Sample-major loop (outer=sample, inner=nodes) activated only when Feedback nodes present — simulate_node_major() (existing behavior) unchanged for non-feedback graphs
- [Phase 08-03]: Phase 1 "Severity::Error only" decision overridden per COMP-01 — warnings are a first-class requirement for DC blocker auto-insertion; W-prefix codes (W0001) distinguished from E-prefix errors
- [Phase 08-03]: validate_dc_blocker() takes &mut SfgGraph — runs after error validation passes to mutate only structurally-valid graphs; path_has_dc_blocker() uses BFS on Signal-edge successors (outgoing) from Feedback node
- [Phase 08-03]: W0001 warning emitted once per Feedback node lacking downstream DcBlocker; explicit dc_blocker in source suppresses warning
- [Phase 09]: clap-wrapper dep is conditional on --au flag — never added to default VST3/CLAP builds
- [Phase 09]: Info.plist subtype derived from first 4 chars of plugin name (padded to 4) — simple and deterministic without hashing
- [Phase 09]: auval -v aufx Gain Seqn: AU VALIDATION SUCCEEDED — clap-wrapper-rs 0.2.1 + pinned nih-plug rev are compatible
- [Phase 10]: env_follower connected via multiply(shaped, envelope) to ensure it appears in schedule_connected_nodes_indexed() — disconnected nodes are filtered by has_edges predicate
- [Phase 10]: ms (lowercase) used for millisecond params in reference plugin — parser maps 'ms' to ParamUnit::Ms; 'Ms' (PascalIdent) falls through to Linear

### v1.1 Architecture Decisions

- [Roadmap v1.1]: Phase 6 is a hard gate — named-bus codegen model + state field indexing must land before any parallel routing syntax is touched
- [Roadmap v1.1]: Feedback (Phase 8) uses EdgeKind enum (Signal | Feedback) on StableDiGraph edges — feedback edges excluded from toposort to keep DAG acyclic; feedback state crosses process() boundaries via plugin struct fields (same pattern as existing Delay node)
- [Roadmap v1.1]: CLAP (Phase 7) precedes AU (Phase 9) — clap-wrapper-rs reads nih_export_clap!() symbol; CLAP entry must exist before AU wrapping can work
- [Roadmap v1.1]: raw_dsp stable API contract — injection point names are raw_in_l / raw_in_r (immutable across parallel routing bus renames); must be defined in Phase 9 spec before any raw_dsp implementation
- [Roadmap v1.1]: DC blocker coefficient is sample-rate-derived — formula: 1.0 - (2.0 * PI * 5.0 / sample_rate); recomputed in initialize(); hardcoding 0.995 is wrong (produces ~10 Hz cutoff at 96 kHz)
- [Roadmap v1.1]: CLAP_ID is deterministically derived from plugin name (reverse-domain format: com.sequins.{plugin-name}); documented as permanent once shipped — changing it destroys user preset data
- [Roadmap v1.1]: AUv2 bundling via clap-wrapper-rs 0.2.1 — MEDIUM confidence; spike a minimal test plugin early in Phase 9 before committing to full implementation
- [Roadmap v1.1]: RT-safety enforcement uses nih-plug assert_process_allocs feature flag in generated Cargo.toml + static blocklist analysis for raw_dsp blocks in sequins-ir RT-safety validate pass
- [Roadmap v1.1]: Envelope follower uses peak detection (abs(x) > level → attack_coeff, else release_coeff) NOT RMS — RMS misses transients; write transient test before implementing codegen (TDD)
- [Roadmap v1.1]: LFO rates clamped to 100 Hz max in codegen — aliasing risk at audio rate; documented limitation

### Pending Todos

None.

### Blockers/Concerns

- macOS code signing on Apple Silicon: RESOLVED — ad-hoc signing confirmed working in Logic Pro. All 4 DAW checks passed.
- chumsky 1.0-alpha stability: RESOLVED — using chumsky 0.12.0 stable (not alpha). Workspace pinned. No ongoing concern.
- nih-plug git dependency: RESOLVED for Phase 2 — pinned to rev 28b149ec (verified). Update intentionally via template change.
- AUv2 bundling end-to-end: ACTIVE — clap-wrapper-rs 0.2.1 behavior in Logic Pro not yet hands-on validated. Spike early in Phase 9.
- rand 0.9 SmallRng RT-safety: RESOLVED — SmallRng::seed_from_u64 is stack-allocated, confirmed working in noise generator codegen (Phase 9-04).

## Session Continuity

Last session: 2026-02-18
Stopped at: Completed 10-01-PLAN.md (snapshot audit + POC-02 reference plugin fixture + codegen snapshot locked)
Resume file: .planning/phases/10-*/10-02-PLAN.md (Plan 10-02: DAW validation next)
