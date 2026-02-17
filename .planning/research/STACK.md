# Stack Research

**Domain:** Programming language compiler targeting audio plugins (VST3/macOS)
**Researched:** 2026-02-17
**Confidence:** HIGH (core stack verified via official docs/releases), MEDIUM (version-specific compatibility)

---

## Recommended Stack

### Core Technologies

| Technology | Version | Purpose | Why Recommended |
|------------|---------|---------|-----------------|
| Rust | 1.82+ (stable) | Implementation language | Required for nih-plug, async tooling, and proc-macro ecosystem. No other language gives you real-time safety + zero-cost abstractions in the same package. |
| logos | 0.16.1 | Lexer / tokenizer | Attribute-macro approach defines your token grammar as an enum. Generates an NFA at compile time. Best DX in the Rust ecosystem for hand-authored lexers. Current as of 2026-01-30. |
| chumsky | 1.0.0-alpha.8 | Parser combinator | From-scratch rewrite (alpha but production-quality). Zero-copy, error recovery built in, Pratt expression parsing, context-sensitive grammars. Sister project of ariadne (same author). The 0.10/0.11 stable track exists but the 1.0 alpha is what the community has moved to for new language projects. |
| ariadne | 0.6.0 | Compiler error reporting | Same author as chumsky. Produces rustc-style multi-span error messages with color, labels, and notes. Non-negotiable for "rich compiler errors" requirement. Chumsky and ariadne are designed to compose directly. |
| quote + syn | quote 1.0 / syn 2.0 | Rust code generation (code emitter) | The correct approach for a "transpile to Rust" compiler: parse Sequins → build a syn AST → emit via quote! → write `.rs` → hand to rustc. Avoids building a full codegen backend. prettyplease makes the emitted code human-readable for debugging. |
| prettyplease | 0.2 | Format generated Rust source | Formats the quote! token stream through syn into clean, readable Rust source. Critical for debuggability when compilation fails in generated code. |
| nih-plug | git (main) | VST3 plugin framework | The dominant Rust VST3/CLAP framework. ISC licensed for the framework itself. **VST3 bindings were previously GPLv3, but VST3 SDK was relicensed to MIT in October 2025 (version 3.8.0) — this changes the licensing picture significantly.** Actively maintained (~2,249 commits). |

### Supporting Libraries

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| assert_no_alloc | 1.1.0 | Runtime real-time safety enforcement | Wrap the generated plugin's audio callback. Aborts (debug) or warns (release) if allocation occurs in real-time context. This is your primary tool for the "real-time safety by design" requirement. |
| fundsp | 0.23.0 | DSP graph evaluation engine | Use as the DSP simulation backend for the test mode (no DAW required). FunDSP's AudioNode/AudioUnit system is a proven Rust audio graph. Sequins can compile to FunDSP nodes for simulation, to nih-plug for VST3. Same signal model — different output target. |
| insta | 1.x | Snapshot testing for compiler output | Snapshot testing is the standard approach for lexer/parser/codegen tests. Parse input → assert the AST or emitted Rust matches a snapshot. Catches regressions without writing manual assertions for every node. |
| logos-chumsky bridge (logosky) | 0.x | Adapter between logos and chumsky | Zero-copy adapter that converts a Logos token stream to chumsky's Input trait. Eliminates boilerplate. Use if you want logos as the lexer and chumsky as the parser (recommended pairing). |
| dasp | 0.11 | Sample type primitives | Provides Sample, Frame, Signal traits used across the Rust audio ecosystem. Use for type-safe sample format handling in the generated plugin's DSP code. |
| serde | 1.0 | Preset/state serialization | nih-plug uses serde for plugin state persistence. Your parameter system needs this for save/load. |

### Development Tools

| Tool | Purpose | Notes |
|------|---------|-------|
| cargo (stable) | Build system | Standard. No alternatives needed. |
| cargo-xtask | Cross-platform build tasks | Standard pattern for nih-plug projects. Handles bundling, signing, and plugin installation. nih-plug's own template uses this. |
| rustfmt | Format generated code | Run on emitted `.rs` files before compilation. Alternative to prettyplease for file-level formatting. |
| cargo-insta | Snapshot test review CLI | Interactive review of snapshot diffs: `cargo insta review`. Required companion to the insta crate. |
| Pluginval (Tracktion) | Headless VST3 validation | CLI tool that validates VST3 plugins against the spec. Run in CI to catch plugin format errors before user testing. |

---

## Installation

```bash
# Core (Cargo.toml for the compiler binary)
cargo add logos@0.16
cargo add chumsky@"1.0.0-alpha.8"
cargo add ariadne@0.6
cargo add quote@1
cargo add syn@2 --features full
cargo add prettyplease@0.2

# Audio plugin runtime (Cargo.toml for generated plugin template)
# nih-plug is git-only (no crates.io release)
# Add to Cargo.toml:
# [dependencies]
# nih-plug = { git = "https://github.com/robbert-vdh/nih-plug.git" }
# fundsp = "0.23"
# dasp = "0.11"
# assert_no_alloc = "1.1"

# Testing (dev-dependencies)
cargo add --dev insta@1
cargo install cargo-insta
```

---

## Alternatives Considered

| Recommended | Alternative | When to Use Alternative |
|-------------|-------------|-------------------------|
| chumsky 1.0-alpha | LALRPOP | If the language grammar is LR-definable and you want guaranteed parser correctness proofs. LALRPOP generates faster parsers for large grammars but has far worse error recovery. For a language where "rich errors" is a first-class requirement, chumsky wins. |
| chumsky 1.0-alpha | pest | If you want a clean PEG grammar file separate from Rust code. Pest is simpler but error recovery is minimal and it's slower to iterate. |
| chumsky 1.0-alpha | nom | If you're parsing binary formats or protocols. nom is byte-oriented and not ergonomic for programming languages with meaningful error messages. |
| quote + syn (transpile to Rust) | Cranelift codegen | If you need to emit native machine code directly (e.g., avoid rustc compile step). Cranelift is ~20% faster than LLVM for codegen but requires implementing your own lowering passes. For "near-instant compilation," transpiling to Rust + invoking rustc in incremental mode is faster to build and easier to maintain. |
| quote + syn (transpile to Rust) | LLVM via llvm-sys | LLVM gives you the best optimization but adds enormous complexity and slow compile times to the compiler itself. Only if Sequins needs AOT optimization of the DSP code that rustc can't handle. |
| nih-plug | coupler / clack | coupler supports VST3+CLAP but has a much smaller community. clack is CLAP-only. Use if nih-plug's opinionated parameter system conflicts with Sequins's declarative parameter model. |
| fundsp (simulation) | portaudio / cpal | cpal is better for live audio I/O (standalone apps). For headless DSP simulation (testing without a DAW), fundsp's graph evaluation is more direct. Use cpal if you add a live preview feature later. |
| ariadne | miette | miette is more widely used in the Rust ecosystem (for crates that report to end users). ariadne has better multi-span rendering and is designed to pair with chumsky. Since Sequins uses chumsky, ariadne is the right choice. |

---

## What NOT to Use

| Avoid | Why | Use Instead |
|-------|-----|-------------|
| vst-rs (RustAudio/vst-rs) | VST2 only. VST2 is a dead format — Steinberg deprecated it and major DAWs are dropping support. | nih-plug (VST3 + CLAP) |
| baseplug | Unmaintained. Last meaningful commit was 2021. | nih-plug |
| nom for language parsing | Byte-oriented combinator. Terrible error messages by default. Requires significant work to produce developer-friendly diagnostics. | chumsky + ariadne |
| LLVM (llvm-sys) for v1 | Adds 30+ minutes to CI compile times and 100MB+ to the build toolchain. Overkill for a transpiler that targets rustc. | quote + syn |
| Pest for Sequins | Grammar files are separate from code (good for simple grammars, bad for complex type system integration). Error recovery is minimal — unacceptable for "rich compiler errors." | chumsky |
| chumsky 0.9 | Pre-rewrite version. The 0.10/1.0-alpha API is a clean break. Starting on 0.9 means a migration you'll regret. | chumsky 1.0.0-alpha.8 |
| proc-macros as the compiler mechanism | Proc macros run inside rustc, which means your language IS Rust macros, not a standalone compiler. You lose standalone tooling, LSP potential, and REPL/simulation mode. | Standalone compiler binary that emits Rust source |

---

## Stack Patterns by Variant

**If the grammar needs left-recursive expressions (e.g., `a + b + c` without right-recursion tricks):**
- Use chumsky's built-in `pratt()` combinator
- It handles operator precedence without grammar refactoring
- Do NOT use LALRPOP for this — the grammar encoding is painful

**If simulation mode needs live audio output (not just offline testing):**
- Add `cpal` for cross-platform audio I/O
- Keep fundsp as the graph evaluation engine
- cpal + fundsp is the standard pairing in the Rust audio community

**If you want LSP support later (language server):**
- chumsky's error recovery produces partial ASTs, which is what language servers need
- The compiler pipeline (lex → parse → type check → codegen) maps directly to what an LSP needs
- Plan for a `sequins-server` binary from the start; don't tangle it with the VST3 output path

**If commercial distribution of generated plugins is needed:**
- VST3 SDK is MIT since October 2025 — no licensing issue
- nih-plug framework itself is ISC — no issue
- The generated plugin code is yours — no viral licenses

---

## Version Compatibility

| Package | Compatible With | Notes |
|---------|-----------------|-------|
| chumsky 1.0.0-alpha.8 | logos 0.16.1 via logosky | Use the logosky crate as the bridge adapter |
| chumsky 1.0.0-alpha.8 | ariadne 0.6.0 | Same author; designed to compose. Span types are compatible. |
| syn 2.0 | quote 1.0 | Standard pairing. proc-macro2 1.0.103 is the shared token type. |
| nih-plug (git) | Rust stable 1.82+ | nih-plug tracks stable Rust. Check its MSRV before locking toolchain. |
| fundsp 0.23 | nih-plug (git) | No direct dependency; you wire them together in the generated plugin template. |
| assert_no_alloc 1.1 | nih-plug audio thread | Wrap `process()` calls. Works with any allocator — no special setup. |

---

## Architecture Implication: Transpile-to-Rust vs. Native Codegen

This is the most important stack decision. Sequins should **emit Rust source code** and invoke `rustc` (via `cargo`), not compile to machine code directly.

**Why:**
1. You get Rust's entire type system, borrow checker, and optimizer for free
2. Real-time safety = Rust's ownership model enforced at the Rust level
3. "Near-instant compilation" = leverage cargo's incremental compilation
4. The generated plugin's audio callback gets full LLVM optimization via rustc
5. Building a native codegen backend (Cranelift/LLVM) adds 6-12 months of work

**The pipeline:**
```
Sequins source (.seq)
  → logos tokenizer
  → chumsky parser
  → Sequins AST + type checker
  → quote! emitter → prettyplease formatter
  → generated Rust source (.rs)
  → cargo build (rustc + nih-plug)
  → VST3 binary (.vst3)
```

The "DSP simulation mode" is a separate output target:
```
Sequins AST
  → fundsp graph nodes (Rust)
  → offline evaluation (no cargo build needed)
  → test output (samples, frequency response)
```

---

## Sources

- [chumsky releases — GitHub](https://github.com/zesterer/chumsky/releases) — version 1.0.0-alpha.8 confirmed
- [docs.rs/crate/logos/latest](https://docs.rs/crate/logos/latest) — version 0.16.1, released 2026-01-30
- [ariadne — crates.io](https://crates.io/crates/ariadne) — version 0.6.0 confirmed
- [nih-plug — GitHub](https://github.com/robbert-vdh/nih-plug) — ISC license, actively maintained
- [Steinberg VST3 MIT announcement](https://www.steinberg.net/press/2025/vst-3-8/) — VST3 SDK 3.8.0 relicensed MIT, October 2025 (HIGH confidence)
- [KVR Audio VST3 MIT news](https://www.kvraudio.com/news/steinberg-moves-vst-3-sdk-to-mit-open-source-license-asio-now-gplv3-65179) — corroborates Steinberg announcement
- [assert_no_alloc — crates.io](https://crates.io/crates/assert_no_alloc/1.1.0) — version 1.1.0
- [fundsp — docs.rs](https://docs.rs/crate/fundsp/latest) — version 0.23.0
- [insta — GitHub](https://github.com/mitsuhiko/insta) — snapshot testing, standard Rust practice
- [Rust for Audio Programming 2025](https://andrewodendaal.com/rust-audio-programming-ecosystem/) — ecosystem overview (MEDIUM confidence, WebSearch)
- [Basedrop real-time Rust](https://micahrj.github.io/posts/basedrop/) — real-time allocation patterns
- [prettyplease pattern — Rust forum](https://users.rust-lang.org/t/rust-crate-for-outputting-rust-code/98724) — quote+syn+prettyplease workflow
- [Faust experience report](https://kdsch.org/post/faust-experience-report/) — prior art lessons for audio DSL design (MEDIUM confidence)
- [Snapshot testing for compilers — Rust Project Primer](https://rustprojectprimer.com/testing/snapshot.html) — insta recommended for compiler output

---
*Stack research for: Sequins — AI-native audio programming language (compiler + VST3 target)*
*Researched: 2026-02-17*
