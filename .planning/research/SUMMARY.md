# Project Research Summary

**Project:** Sequins — AI-native audio programming language + VST3 compiler
**Domain:** Programming language / DSL compiler targeting real-time audio plugins (VST3/macOS)
**Researched:** 2026-02-17
**Confidence:** HIGH (compiler pipeline, stack, VST3 protocol), MEDIUM (RT-safety enforcement, AI-native language design patterns)

## Executive Summary

Sequins is a transpile-to-Rust compiler: it reads `.sqns` source files, emits nih-plug Rust code, and invokes cargo to produce loadable `.vst3` bundles. This architecture is correct and well-precedented — it gives Sequins Rust's ownership model, LLVM optimization, and incremental compilation for free, while avoiding the 6-12 month investment of a native codegen backend. The dominant stack is clear: logos (lexer) + chumsky 1.0-alpha (parser) + ariadne (diagnostics) + quote/syn (code emission) + nih-plug (VST3 framework). All components are actively maintained as of early 2026, and the VST3 SDK's October 2025 relicense to MIT removes what was previously a licensing concern. The compiler must be structured as a 7-crate workspace (one crate per phase) with a Signal Flow Graph as the intermediate representation — this enables independent testing of every phase and reuse of the SFG by both the codegen backend and the DSP simulation mode.

The most important design constraint is that Sequins exists to serve an AI-directed workflow. This shapes every decision: syntax must have exactly one canonical form so AI-generated code is deterministic and auditable; compiler errors must be written in the style of Elm diagnostics (what's wrong, where, what's valid, correction hint); and a `sequins test` simulation mode is required so AI can validate DSP logic in milliseconds without a cargo round-trip or a running DAW. The language's v1 scope is deliberately narrow — stereo effects only, no MIDI instruments, no GUI system, no CLAP/AU backends — because proving the end-to-end pipe with one complete reference plugin matters more than breadth.

The critical risks are all in the real-time audio domain: heap allocation or mutex use inside the `process()` callback will cause audio dropouts, and these are structurally impossible to catch at runtime in a reliable way. The Sequins type checker must reject these patterns at compile time — not as a lint suggestion, but as a hard error. This constraint must be designed into the compiler from Phase 1; it cannot be retrofitted. A secondary risk is scope creep: the language design is intellectually engaging and it is easy to keep expanding the DSL surface before verifying that even the simplest Sequins program compiles to a plugin that loads in Logic Pro. The roadmap must enforce a "shippable slice" gate before any feature additions.

## Key Findings

### Recommended Stack

The recommended stack has been verified against official releases and is not speculative. The logos → chumsky → ariadne toolchain is the established choice in the Rust language-building community for new DSLs that require high-quality error messages. chumsky 1.0.0-alpha.8 is production-quality despite the alpha label — the community has moved to the 1.x API for new projects; 0.9 is the version to avoid. The `quote + syn + prettyplease` combination is the correct approach for emitting formatted, human-readable Rust source — `quote!` is not a proc-macro here but an AST-to-token-stream builder used by an external code generator. nih-plug (git main, ISC licensed) is the only serious choice for VST3 in Rust: it handles the VST3 dual-component model, atomic parameter synchronization, and FTZ/DAZ flags at the framework level, which eliminates entire categories of pitfalls from Sequins's surface.

**Core technologies:**
- Rust 1.82+ (stable): Implementation language — required by nih-plug, real-time safety via ownership model
- logos 0.16.1: Lexer — attribute-macro NFA generation, best DX for hand-authored token grammar
- chumsky 1.0.0-alpha.8: Parser combinator — zero-copy, error recovery, Pratt expressions built in; designed to pair with ariadne
- ariadne 0.6.0: Diagnostics — rustc-style multi-span errors with color and notes; same author as chumsky, spans are compatible
- quote 1.0 + syn 2.0 + prettyplease 0.2: Code emission — parse Sequins AST, build syn AST, emit via quote!, format with prettyplease; avoids LLVM entirely
- nih-plug (git main): VST3 framework — handles IComponent/IAudioProcessor, atomic params, state serialization; ISC licensed, actively maintained
- assert_no_alloc 1.1.0: RT safety testing — wraps audio callback in tests to verify no heap allocation occurs
- fundsp 0.23.0: DSP simulation backend — `sequins test` evaluates the SFG with real f32 math without a cargo round-trip
- insta 1.x: Snapshot testing — standard approach for lexer/parser/codegen regression tests

### Expected Features

The feature set splits across two surfaces: the DSL (what AI writes) and the compiled output (what DAWs consume). VST3 protocol requirements on the output side are entirely handled by nih-plug — Sequins just needs correct code generation. The DSL surface for v1 is minimal: plugin metadata, stereo I/O declaration, parameter syntax, `->` signal routing, 4-6 built-in DSP primitives, and `sequins build` / `sequins test` CLI commands. That is sufficient to build a real parametric EQ or delay plugin.

**Must have (table stakes for v1):**
- Plugin metadata block (`plugin` declaration with name, vendor, unique ID, category)
- Stereo audio I/O declaration
- Parameter declaration syntax — `param freq: Hz = 440 [20..20000]` self-documenting form
- Signal routing with `->` chain notation — the core primitive; everything connects to it
- 4-6 built-in DSP primitives: gain, biquad filter (LP/HP/BP/notch), delay line, sine oscillator, ADSR
- Sample rate as a first-class value in signal path scope
- `sequins build` — single command to .vst3 bundle (wraps cargo xtask)
- `sequins test` — DSP simulation mode, validates signal math without DAW or cargo build
- Rich compiler errors: line numbers, what's wrong, what's valid, correction hint (written for AI comprehension)
- Bypass auto-generated by compiler (VST3 protocol requirement)
- State persistence: all named parameters serialized automatically via nih-plug
- One complete reference plugin (parametric EQ band or simple delay) — proves the end-to-end pipe

**Should have (differentiators, v1.x after core validation):**
- Structural real-time safety enforcement: compile error on allocation/lock/IO in signal path (design now, enforce in v1.x)
- Rust escape hatch (`raw_dsp {}` block) with explicit RT-safety opt-out boundary
- Expanded stdlib: waveshaper, more filter modes, chorus/flanger primitives
- Latency declaration (`latency: N samples`) for lookahead effects

**Defer (v2+):**
- AU and CLAP backend codegen — same frontend, new codegen target; share everything before SFG
- MIDI instrument support (note events, voice management, polyphony)
- Declarative GUI system
- LSP / IDE integration
- Windows and Linux targets
- Modulation routing system (CV/LFO between parameters)
- Sidechain / multi-bus support

### Architecture Approach

The compiler is a 7-phase pipeline: Lexer → Parser → AST → Type Checker → Signal Flow Graph (SFG) → {Rust Codegen | DSP Simulation}. Each phase lives in its own crate for independent testability. The SFG is the semantic pivot of the architecture — it is a typed directed acyclic graph where nodes are DSP units (Oscillator, Filter, Param, Output, RustEscape, Delay) and edges are typed signal paths. The SFG enables: static scheduling via topological sort (no runtime dispatch overhead in generated audio callback), detection of illegal cycles, reuse by both the Rust codegen backend and the DSP simulation interpreter, and future codegen backends (AU, CLAP) by adding crates without touching the frontend. Real-time safety is enforced in the Type Checker phase via a rule registry — not via Rust marker traits on generated code, which is an anti-pattern that conflicts with nih-plug's use of std.

**Major components:**
1. `sequins-diagnostics` — shared DiagnosticBag used by all phases; errors accumulate, never abort early; renders Elm-quality output at the end
2. `sequins-lexer` — logos-backed tokenizer; every token carries byte-range Spans that flow through all subsequent phases
3. `sequins-parser` — chumsky-backed; recursive descent for declarations, Pratt for expressions (handles `->` routing operator)
4. `sequins-types` — type checker and RT-safety rule registry; rejects allocation/lock/IO in audio-path context
5. `sequins-ir` — Signal Flow Graph: petgraph-backed DAG, topological scheduler, lowering from TypedAst
6. `sequins-codegen` — emits formatted nih-plug Rust source from SFG; uses string templates (not quote! proc-macros); runs rustfmt on output
7. `sequins-sim` — DSP interpreter: walks SFG with real f32 math, feeds test buffers, captures output; no cargo round-trip
8. `sequins-cli` — entry point; orchestrates pipeline, watch mode for AI feedback loops, renders diagnostics

### Critical Pitfalls

1. **Memory allocation in the audio thread** — The process() callback has a hard real-time deadline. Any heap allocation (Vec, Box, String, HashMap, move closures) causes OS lock contention and non-deterministic latency. Prevention: Sequins type checker must reject allocation in audio-path context as a hard error from Phase 1. This cannot be retrofitted; build it first.

2. **Mutex / lock use on the audio thread** — Arc<Mutex<T>> for parameter sharing causes priority inversion (audio thread blocks on UI thread lock). Prevention: all parameters declared in Sequins DSL must compile to nih-plug's atomic FloatParam/IntParam/BoolParam — never to Mutex-wrapped state. nih-plug handles this correctly; do not work around it.

3. **VST3 dual-state serialization failure** — VST3 requires separate serialization for IComponent (DSP state) and IEditController (UI state). Implementing only one causes parameters to reset to defaults on project reload. Prevention: always use nih-plug's parameter system; never manage parameter IDs or storage manually; write preset round-trip tests (save → close → reopen → verify) before shipping any plugin.

4. **Scope creep before end-to-end validation** — Language design is engaging; DSL features accumulate before anyone verifies that a Sequins file compiles to a plugin that loads in Logic Pro. Prevention: define "shippable slice" (gain plugin in Logic Pro) as the gate that must pass before any DSL feature can be added.

5. **Denormal floating-point values in feedback paths** — IIR filters and reverbs decay toward zero; near-zero values become denormals (subnormal floats) that process 10-100x slower. Prevention: nih-plug sets FTZ/DAZ CPU flags automatically (verify and rely on it); add DC offset (1e-25) in generated feedback paths; test 10,000 silent samples for CPU flatness.

6. **Unreadable generated Rust code** — Code generators optimize for syntactic correctness, not readability. When generated plugins misbehave, unreadable output is a debugging dead end (especially critical when Claude Code must debug its own output). Prevention: always run rustfmt on generated files; use meaningful names from DSL identifiers; add `// GENERATED: [context]` comments; establish human-readability as a first-class requirement.

## Implications for Roadmap

Research from all four files converges on the same build order: the architecture's Phase 1-4 "compiler spine" must exist before simulation or codegen can work, and a working end-to-end pipe (even for a trivial plugin) must exist before the language surface area expands. The suggested phase structure maps directly to the architecture's build order recommendation.

### Phase 1: Compiler Foundation + Shippable Slice
**Rationale:** The most dangerous pitfall (scope creep without validation) is prevented by making the shippable slice the definition of Phase 1 completion. This phase builds the minimal compiler spine (lexer → parser → type checker → codegen) and the minimal DSL surface needed to produce one loadable plugin. No feature is added until a gain plugin loads in Logic Pro and processes audio.
**Delivers:** Working compiler that takes a hardcoded-minimal `.sqns` file and produces a .vst3 bundle loadable in Logic Pro; `sequins build` command; rich error messages from ariadne; DiagnosticBag infrastructure; Span propagation from lexer through codegen
**Addresses:** Plugin metadata block, stereo I/O declaration, one DSP primitive (gain), single-command build, bypass auto-generation, state persistence
**Avoids:** Scope creep (gate: gain plugin in Logic Pro before anything else), unreadable generated code (establish rustfmt + naming conventions now), mutex in audio path (codegen template never emits Mutex)
**Research flag:** Standard patterns — compiler pipelines are well-documented; no deeper research needed

### Phase 2: VST3 Correctness + DSP Simulation
**Rationale:** Once the pipe exists, it must be validated against the VST3 spec and real DAW behavior before the language expands. This phase adds the SFG IR (enabling DSP sim), adds preset round-trip tests, and adds the `sequins test` simulation mode. The SFG must exist before Phase 3 adds more DSP primitives, because the sim validates those primitives without cargo compile times.
**Delivers:** Signal Flow Graph IR with topological scheduler; `sequins-sim` crate with DSP interpreter; `sequins test` CLI command (renders audio, validates signal math); preset round-trip test suite; pluginval integration in CI; DAZ/FTZ verification
**Addresses:** DSP simulation mode, sample rate access in signal path, state persistence validation, VST3 dual-state serialization
**Avoids:** VST3 dual-state serialization failure (round-trip tests before any DSP), denormal pitfall (FTZ/DAZ verified now), AI-generated DSP correctness (sim validates stdlib before shipping)
**Research flag:** Needs deeper research — VST3 preset serialization edge cases across DAWs (Logic Pro vs. Reaper), pluginval CI integration specifics

### Phase 3: DSP Standard Library + Reference Plugin
**Rationale:** With a validated pipe and a sim harness, it is safe to expand the DSL's DSP primitives because each one can be immediately validated against known-correct reference outputs. This phase completes the v1 feature set and builds the reference plugin that proves the language.
**Delivers:** Complete stdlib (biquad filter LP/HP/BP/notch, delay line, sine oscillator, ADSR); parameter declaration syntax for all types (Float, Bool, Enum); signal routing fully operational with type checking; one reference plugin (parametric EQ band or simple delay) built and documented in Sequins; reference impulse/frequency response tests for every stdlib primitive
**Addresses:** Built-in DSP primitives, parameter declaration syntax, signal routing, reference plugin
**Avoids:** AI-generated DSP correctness bugs (reference test suite validates every primitive before release), scope creep (reference plugin is the scope gate)
**Research flag:** Standard patterns — biquad filter formulas are well-documented (Audio EQ Cookbook); no research needed beyond implementation

### Phase 4: Real-Time Safety Enforcement + Rust Escape Hatch
**Rationale:** Structural RT safety is a differentiator that must be designed into the type system before it is too late to add cleanly. Now that the compiler is working and the feature set is validated, the type checker can be extended with the RT rule registry without risk of scope entanglement. The escape hatch is added simultaneously because it requires defining the RT boundary explicitly.
**Delivers:** RT-safety lint pass in sequins-types (allocation/lock/IO rejected as compile errors in audio-path context); RtRuleSet implementation; `raw_dsp {}` escape hatch syntax with explicit RT-safety opt-out documentation; assert_no_alloc integration in test harness; updated error messages for RT violations
**Addresses:** Structural real-time safety enforcement, Rust escape hatch
**Avoids:** Memory allocation in audio thread (now a compile error), mutex on audio thread (now detected)
**Research flag:** Needs research — how to represent the RT-safety zone boundary cleanly in the type system; what operations to include in the initial RtRuleSet; how to handle closures in DSL context

### Phase 5: AI Feedback Loop + Developer Experience Polish
**Rationale:** The core language is validated. This phase closes the loop for the AI-native workflow: watch mode for instant recompile feedback, error message quality review and tuning, expanded CLI surface, and the full `sequins test` assertion framework.
**Delivers:** `sequins watch` file-watch mode (sub-100ms recompile on .sqns change); AI-optimized error messages reviewed and tuned with real Claude Code usage; `sequins test` expanded with assertion DSL (signal is non-zero, no denormals, latency matches declaration); expanded reference examples; single-command dev setup
**Addresses:** Near-instant recompile, rich compiler errors written for AI comprehension, DSP simulation test assertions
**Avoids:** AI feedback loop bottlenecks, error messages that cause Claude to hallucinate corrections
**Research flag:** Standard patterns — file watching is well-documented; no research needed

### Phase Ordering Rationale

- Phases 1-2 are the non-negotiable foundation. No DSP primitive or language feature can be validated until the SFG exists and the sim harness can run it.
- Phase 3 (stdlib) comes after Phase 2 (sim) explicitly because the sim is the validation tool for stdlib correctness. Building stdlib without the sim means shipping unverified DSP primitives.
- Phase 4 (RT safety) is deliberately deferred until after the core is working. The architecture research confirms that RT safety should be enforced in the type checker (not via Rust marker traits in generated code), and the type checker must be stable before adding enforcement rules.
- Phase 5 (DX polish) is last because it optimizes the workflow — it depends on the full pipeline existing and working.
- The v2 features (AU/CLAP backends, MIDI, GUI, LSP) are not in scope for this roadmap. They share the frontend (Phases 1-4) and only differ in the codegen backend — a clean addition when the time comes.

### Research Flags

Phases likely needing deeper research during planning:
- **Phase 2:** VST3 preset serialization edge cases across DAWs (Logic Pro and Reaper behave differently); pluginval CI integration setup on macOS; macOS code signing requirements for Apple Silicon (unsigned plugins may silently fail to load)
- **Phase 4:** RT-safety type system boundary design — how to model the "audio-path context" zone in the Sequins type system cleanly; which operations to include in the initial forbidden set; closure capture semantics in DSL context

Phases with standard patterns (skip research-phase):
- **Phase 1:** Compiler pipeline (logos + chumsky + ariadne) is thoroughly documented; nih-plug codegen template is straightforward
- **Phase 3:** Biquad filter formulas and delay line implementation are documented in Audio EQ Cookbook and DAFX textbook; no research needed
- **Phase 5:** File watching (notify crate) is standard Rust practice; no research needed

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | All library versions verified via official sources as of 2026-01-30. VST3 MIT relicense confirmed via Steinberg announcement and KVR corroboration. nih-plug actively maintained. chumsky 1.0-alpha is production-quality per community consensus. |
| Features | MEDIUM-HIGH | VST3 protocol requirements are HIGH (official spec). DSL feature decisions are MEDIUM — no prior AI-native audio language exists at this scale; Faust/Cmajor provide partial analogues but the AI-native design constraint is novel. |
| Architecture | HIGH | Compiler pipeline architecture is well-established (rustc-dev-guide, Faust precedent). SFG IR for audio DSLs is supported by published SDF scheduling theory and multiple working implementations (Faust, SOUL). RT safety via type checker is the correct pattern confirmed by anti-pattern analysis. |
| Pitfalls | MEDIUM-HIGH | Audio thread rules (allocation, mutex, denormals) are HIGH confidence — canonical references (Ross Bencina, EarLevel Engineering). VST3 serialization bugs are MEDIUM — community-reported, corroborated by KVR forums. AI-generated DSP correctness pitfall is MEDIUM — inferred from general LLM accuracy data, no direct measurements for DSP code. |

**Overall confidence:** HIGH for the core approach; MEDIUM for AI-native language design specifics that have limited prior art.

### Gaps to Address

- **AI-generated code quality validation:** The claim that "one canonical form reduces AI errors" needs empirical validation early. Suggested approach: during Phase 1, generate 10 variations of a simple plugin with Claude Code and compare for consistency. Use this to inform syntax decisions before Phase 3 freezes the language surface.
- **macOS code signing in dev mode:** Logic Pro on Apple Silicon enforces sandboxing; unsigned plugins may fail to load silently. Research the exact signing requirements for developer-mode builds (ad-hoc signing vs. development certificate) before Phase 2 delivers VST3 loading.
- **chumsky 1.0-alpha stability:** The library is labeled alpha. Monitor the chumsky repository for breaking changes between alpha.8 and any subsequent releases during development. Pin the exact version in Cargo.toml.
- **nih-plug git dependency:** nih-plug has no crates.io release — it is a git dependency. This means no semver pinning. Lock the exact commit SHA in Cargo.lock and update intentionally, not automatically.

## Sources

### Primary (HIGH confidence)
- Steinberg VST3 Developer Portal — VST3 protocol requirements, IComponent/IAudioProcessor interfaces
- nih-plug GitHub (robbert-vdh/nih-plug) — plugin trait, parameter system, state serialization, FTZ/DAZ behavior
- chumsky GitHub releases — version 1.0.0-alpha.8 confirmed
- docs.rs/logos — version 0.16.1, released 2026-01-30
- ariadne crates.io — version 0.6.0
- Steinberg VST3 MIT license announcement (October 2025, VST3 SDK 3.8.0)
- rustc-dev-guide — compiler pipeline reference (parser, type checker, IR)
- SDF static scheduling theory (Ptolemy Berkeley) — topological evaluation in synchronous dataflow

### Secondary (MEDIUM confidence)
- Ross Bencina — Real-time audio programming 101 (canonical audio thread rules)
- EarLevel Engineering — Floating point denormals (denormal handling reference)
- Faust compiler documentation and GitHub — SFG-based DSL compiler reference implementation
- Pratt parsing (matklad.github.io) — widely cited, author is core rustc contributor
- KVR Audio forums — VST3 serialization bugs (community-reported)
- Andrew Odendaal — Rust audio ecosystem 2025 (single comprehensive source)
- Microsoft DevBlogs — AI coding agents and DSLs (AI accuracy on domain-specific code)

### Tertiary (LOW confidence)
- AI-native language design patterns — inferred from general LLM research; no direct prior art for AI-native audio DSLs at this scope
- Feature comparison analysis (Faust vs. Cmajor vs. Sequins) — synthesized by researcher from primary sources, not independently verified

---
*Research completed: 2026-02-17*
*Ready for roadmap: yes*
