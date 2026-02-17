# Feature Research

**Domain:** AI-native audio programming language + VST3 compiler (Sequins)
**Researched:** 2026-02-17
**Confidence:** MEDIUM-HIGH (VST3 protocol: HIGH via official docs; language design features: MEDIUM via ecosystem analysis; AI-native patterns: MEDIUM, still emerging)

---

## Context: What Sequins Actually Is

Sequins is not a plugin. It is a **language + compiler** that outputs VST3 plugins. This shapes every feature decision:

- Features split across two surfaces: the **language** (what AI writes) and the **compiled output** (what DAWs consume)
- "Table stakes" means different things on each surface: the language must cover what DSP authors need; the output must satisfy what hosts require
- Many features that feel like table stakes (e.g. preset management) are actually handled by the VST3 spec and nih-plug — Sequins just needs to wire them up correctly, not reinvent them

---

## Feature Landscape

### Table Stakes — Language Layer (What the DSL Must Express)

Features the DSL must support or it cannot author real plugins. Missing these = the language cannot produce working output.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| Signal routing syntax | Core of all DSP — chain processors declaratively (`osc -> filter -> gain -> output`) | MEDIUM | Faust uses `:` for sequential, `,` for parallel. Sequins should use `->` for readability. Signal graph is the program. |
| Numeric parameter declaration | Every plugin has knobs — freq, gain, threshold. Parameters need: name, type, min, max, default, unit | LOW | nih-plug FloatParam/IntParam/BoolParam/EnumParam are the underlying types. DSL declares these in one readable line. |
| Sample rate access | DSP math depends on sample rate (Hz to coefficient conversions, period calculations) | LOW | Must be a first-class value in scope during signal processing, not an imperative call |
| Audio I/O bus declaration | Plugin must declare how many audio inputs/outputs it has | LOW | VST3 requires bus definitions. DSL wraps this in one declarative statement: `inputs: stereo, outputs: stereo` |
| Built-in DSP primitives | Oscillators, filters, delays, envelopes are the vocabulary of audio — without them every plugin starts from scratch | MEDIUM | Faust stdlib has 400+ functions. Start smaller: sine osc, biquad filter, delay line, ADSR. These cover 80% of plugins. |
| Block processing model | Audio arrives in buffers, not sample-by-sample — DSP code must be callable per-buffer | LOW | nih-plug handles this. DSL hides the buffer iteration loop — signal graph is called once per buffer conceptually. |
| Constant-time guarantee (no allocation) | Real-time audio callback cannot allocate memory — this is a hard constraint | HIGH | Rust's type system + borrow checker can enforce no-alloc in audio path. Language design must structurally prevent allocation in the signal path. This is the key differentiator of building on Rust. |
| State persistence (plugin save/load) | DAW must be able to save and restore plugin state across sessions | MEDIUM | VST3 requires `getState`/`setState`. nih-plug handles serialization. DSL must mark which parameters are persisted (default: all named parameters). |
| Bypass support | Every plugin must support being bypassed by the host | LOW | VST3 spec requires bypass. nih-plug provides a bypass parameter. DSL generates this automatically — no author action needed. |
| Plugin metadata | Category (Effect/Instrument), name, vendor, version, unique ID | LOW | VST3 requires this for discovery. DSL provides a `plugin` block with these as first-class fields. |

### Table Stakes — Compiled Output Layer (What the VST3 Must Do)

These are VST3 protocol requirements. The compiler must generate conformant output. Authors never write this — the compiler emits it.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| IComponent + IAudioProcessor implementation | Mandatory VST3 interfaces — without these the plugin won't load | HIGH | nih-plug implements these. Sequins generates nih-plug Rust code. Complexity is in getting the code generation right. |
| Variable buffer size handling | VST3 hosts can send any buffer size including 1 sample — plugin must not assume fixed size | MEDIUM | nih-plug handles this. Sequins codegen must not hardcode buffer sizes. |
| Parameter automation | Host can automate every parameter by ID across time | LOW | nih-plug provides `#[id = "..."]` stable parameter IDs. Sequins generates these from parameter names. |
| `setupProcessing` / `setActive` lifecycle | Host calls these before and after processing — plugin must handle state transitions correctly | MEDIUM | nih-plug handles. Sequins-generated code calls any language-level `prepare` hooks. |
| Latency reporting | Plugin must report processing latency via `getLatencySamples` | LOW | Default 0 for most effects. Sequins provides a `latency:` declaration for lookahead effects. |
| Thread safety (audio vs UI thread) | Parameter changes come from UI thread, processing on audio thread — must not race | HIGH | nih-plug's atomic parameter system handles this. Sequins must not allow shared mutable state between layers. |

### Table Stakes — Developer Experience (What the Language Toolchain Must Provide)

Features authors (AI + humans) need to work with the language. Missing these = the workflow breaks.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| Rich compiler errors | AI iterates on compiler output — vague errors cause hallucinations and circular attempts | MEDIUM | Elm-style errors: "Line 12: `cutoff` is not connected to any output — signal chains must reach `output`". This is Sequins' most important DX feature. |
| Near-instant recompile | AI feedback loop requires <5s compile → load → test cycle. Slow compile breaks the iteration rhythm | LOW | Rust incremental compilation handles this once the compiler caches its own output. Sequins compiler itself must avoid slow operations. |
| DSP simulation mode (no DAW needed) | AI needs to test DSP logic without spinning up a DAW — run `sequins test plugin.sq` to validate signal math | MEDIUM | Render a block of audio to a .wav or check signal values. Enables TDD of DSP algorithms. This is the development inner loop. |
| Single-command build | `sequins build` → produces a loadable .vst3 bundle. No Cargo.toml editing, no cmake, no Xcode | LOW | Wraps `cargo xtask bundle`. Sequins handles all build boilerplate. Author writes .sq file, gets .vst3. |
| Structural error prevention | The language itself should prevent common audio bugs — not report them after compilation | HIGH | Examples: signal chain not connected to output (static check), denormal-prone patterns (warn), allocation in signal path (compile error). The type system is the safety net. |

---

### Differentiators (Competitive Advantage)

Features that make Sequins distinct from Faust, Cmajor, and raw nih-plug. These are where Sequins wins.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| AI-optimized syntax — one canonical form | AI generates more reliable code when there is exactly one way to express each concept. Faust has 5 composition operators + functional style; Cmajor has C-family flexibility; both create choice. Sequins has no choice — one way to declare a parameter, one way to route, one way to structure a plugin. | MEDIUM | Design constraint, not a feature to build. Every syntax decision asks: "Is there only one obvious way to write this?" Validated by having Claude generate 10 variations of a simple plugin — they should be identical. |
| Self-documenting parameter syntax | Parameter declarations read like human-readable specs: `param freq: Hz = 440 [20..20000]`. AI reads this, humans read this, the compiler reads this. No magic constants. | LOW | Medium-high leverage: this single feature makes AI-generated plugins more auditable and self-correcting. |
| Structural real-time safety | The signal path is a type-checked zone — `unsafe` Rust is required to break RT constraints. Allocation, blocking, locks in the signal path are compile errors, not runtime crashes. No other audio language offers this — Faust trusts the author, Cmajor doesn't enforce. | HIGH | This is the most technically difficult differentiator. Requires Rust's ownership + a custom linting pass or type-level constraint. Worth the effort — it's the "correct by construction" promise. |
| Rust escape hatch with defined boundary | `raw_dsp { ... }` block drops to safe Rust with access to nih-plug internals. The boundary is explicit and visible. Faust has no escape hatch. Cmajor has FFI but no clean boundary in the language. | MEDIUM | The escape hatch exists for the 10% of plugins that need custom DSP (waveshaping tables, convolution, ML inference). Language declares the boundary; compiler enforces it. |
| "Prove the plugin" workflow | `sequins test` runs the plugin against a test signal and reports: output is non-zero, no denormals, latency matches declaration, parameters respond in range. One command validates correctness. | MEDIUM | This is the AI feedback loop formalized. No other audio DSL provides a test harness. Cmajor has a runner but no assertion framework. |
| Error messages written for AI | Errors include: what's wrong, which line, what the valid alternatives are, and a correction hint. Not "expected token" — "Parameter `freq` has no output connection. Add `-> output` to the signal chain." | LOW | Implementation cost is low (just write better strings). Value is high — this is what makes Claude reliable at Sequins. |
| Standard library sized for v1 scope | Sequins stdlib covers: 3-4 oscillator types, biquad filter with mode switch (LP/HP/BP/notch), delay line, ADSR envelope, utility gain/mix nodes. That's enough to build 80% of common plugins. Faust's stdlib is 400+ functions — overwhelming for AI first exposure. | MEDIUM | Smaller is better for v1. AI explores fewer options, makes fewer mistakes. Library can grow. |

---

### Anti-Features (Deliberately NOT Building in v1)

Features that seem necessary but should be deferred or avoided entirely.

| Anti-Feature | Why Avoid | What to Do Instead |
|--------------|-----------|-------------------|
| Declarative GUI system | GUI is a separate domain — layout, rendering, platform APIs. Mixing GUI into the language v1 explodes scope. Every existing audio language (Faust, Cmajor, SuperCollider) either omits GUI entirely or delegates to a separate framework. | Use nih-plug's auto-generated parameter UI for v1. It's ugly but functional. The "prove the concept" plugin doesn't need custom UI to demonstrate the language works. |
| MIDI instrument support (note-on/off, polyphony) | Polyphonic instruments require voice management, note stealing, portamento — a complete sub-system. v1 is effects-first (audio in → audio out). | Defer to v2. v1 proves the language with effects. Instruments are a milestone 2 expansion. |
| Modulation routing system | CV/LFO modulation systems require a graph of control signals separate from audio signals — a second signal path. Faust doesn't have this. Cmajor handles it via events. | Defer. v1 parameters are static (host-automated or knob-set). Modulation routing is v2. |
| Multi-bus / sidechain | Plugins with sidechain inputs (e.g. sidechain compressor) require multiple audio buses — significantly more complex routing declarations and host compatibility work. | Declare stereo main I/O only for v1. Sidechain is a v2 feature. |
| LSP / IDE support | Language server protocol requires parsing, type-checking, and symbol tracking incrementally — a separate codebase from the compiler. High value but not blocking the language itself. | Defer explicitly. v1 is CLI-only. AI uses `sequins build` and reads error output. |
| Plugin installer / code signing | Notarization, Gatekeeper, package distribution — this is a build pipeline, not a language feature. | Developer mode only for v1: copy .vst3 to plugin folder manually. Commercial distribution pipeline is milestone 2. |
| Multiple compilation backends (AU, CLAP, LV2) | Each format has a different host model — supporting multiple in v1 multiplies codegen surface area. VST3 alone is enough to prove the language. | VST3 only for v1. Other formats share the same frontend (parser, type checker) and only differ in codegen backend. Add backends one at a time in later milestones. |
| Hot-reload / live-coding | Live coding requires a running DSP engine that swaps code mid-stream — a runtime architecture, not a compiler architecture. This is what SuperCollider and Chuck specialize in. Sequins is a compiler. | Sequins compiles to native plugins loaded by a DAW. Fast recompile achieves a similar workflow without the hot-reload runtime complexity. |
| Plugin preset browser UI | Preset management is handled by the DAW, not the plugin language. VST3 standardizes preset format (.vstpreset). | nih-plug handles preset save/load automatically. No DSL feature needed. |
| Visual / dataflow patching | Max/MSP and Pure Data's visual paradigm is powerful but requires a separate tool. Sequins is text-first because text is what AI generates. | Text DSL only. The declarative `->` routing syntax is the textual equivalent of patch cables. |

---

## Feature Dependencies

```
VST3 Build Output
    └──requires──> Plugin metadata block (name, vendor, ID, category)
    └──requires──> Audio I/O bus declaration
    └──requires──> At least one parameter OR zero-parameter output
    └──requires──> Signal chain connected to output

Signal routing syntax
    └──requires──> Built-in DSP primitives (to route between)
    └──requires──> Audio I/O bus declaration (to connect to)

Built-in DSP primitives
    └──requires──> Sample rate access (filter coefficients depend on it)

Structural real-time safety
    └──requires──> Rust type system (allocation-free zone via types)
    └──enhances──> Signal routing syntax (safety applies to the signal graph)

DSP simulation / test mode
    └──requires──> Signal routing syntax (must be able to run the graph)
    └──requires──> Built-in DSP primitives (must be testable)
    └──enhances──> Structural real-time safety (can assert no denormals in test output)

Rich compiler errors
    └──requires──> Parser + type checker (errors come from analysis passes)
    └──enhances──> All other language features (errors surface violation of any feature contract)

Rust escape hatch
    └──requires──> Signal routing syntax (escape hatch is an opaque node in the graph)
    └──conflicts──> Structural real-time safety (escape hatch code is author's responsibility for RT safety)
```

### Dependency Notes

- **Plugin metadata requires nothing** — it's a declaration block, can be built first. Good starting point for compiler development.
- **Signal routing is the core primitive** — everything else connects to it. Build routing before DSP primitives.
- **DSP primitives require sample rate access** — must solve sample rate injection before building filter primitives.
- **Structural real-time safety requires careful design** — easiest to build into the type system from the start, very hard to add later. This must be designed in before codegen is finalized.
- **Escape hatch conflicts with real-time safety** — the boundary must be explicit: code inside `raw_dsp {}` is marked "author's responsibility" and the compiler stops enforcing RT constraints at that boundary. The conflict is managed by making it visible.

---

## MVP Definition

### Launch With (v1 — Prove the Language)

Minimum needed to build one complete, real plugin that compiles and loads in a DAW.

- [ ] Plugin metadata block (`plugin` declaration with name, vendor, unique ID, category) — enables host to see the plugin
- [ ] Stereo audio I/O declaration — enables audio to flow through the plugin
- [ ] Parameter declaration syntax (Float, Bool, Enum types) — enables at least one knob/switch
- [ ] Signal routing syntax with `->` chain notation — enables wiring processors together
- [ ] 4-6 built-in DSP primitives (gain, biquad filter, delay, sine oscillator, ADSR) — enough to build a real plugin
- [ ] Sample rate access in signal path — enables frequency-correct DSP math
- [ ] `sequins build` single-command build to .vst3 bundle — enables loading in DAW
- [ ] Rich compiler errors with line numbers and correction hints — enables AI iteration
- [ ] Bypass auto-generated by compiler — satisfies VST3 protocol requirement
- [ ] State persistence (all named parameters serialized) — enables DAW project save/load
- [ ] `sequins test` DSP simulation mode — enables TDD of signal algorithms
- [ ] One complete reference plugin built in Sequins (e.g. a parametric EQ band or a simple delay) — proves concept

### Add After Validation (v1.x)

Add when the core language is validated with real plugin authors (AI-directed).

- [ ] Expanded stdlib: waveshaper, more filter modes, chorus/flanger primitives — expands expressible plugin types
- [ ] Rust escape hatch (`raw_dsp {}` block) — enables custom DSP beyond stdlib
- [ ] Structural real-time safety enforcement (compile error on allocation in signal path) — enforces the key safety guarantee
- [ ] Latency declaration (`latency: N samples`) — enables lookahead effects like limiters

### Future Consideration (v2+)

Defer until language is validated and milestone 2 begins.

- [ ] AU format backend — same frontend, new codegen target
- [ ] CLAP format backend — same frontend, new codegen target
- [ ] MIDI instrument support (note events, polyphony) — enables synths
- [ ] Declarative GUI system — enables custom plugin UIs
- [ ] LSP / IDE integration — enables autocomplete and inline errors
- [ ] Windows / Linux targets — cross-platform compilation
- [ ] Modulation routing system — enables CV/LFO connections between parameters
- [ ] Sidechain / multi-bus support — enables dynamics plugins with sidechain inputs

---

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| Plugin metadata block | HIGH | LOW | P1 |
| Audio I/O declaration | HIGH | LOW | P1 |
| Parameter declaration syntax | HIGH | LOW | P1 |
| Signal routing syntax (`->`) | HIGH | MEDIUM | P1 |
| 4-6 built-in DSP primitives | HIGH | MEDIUM | P1 |
| `sequins build` single command | HIGH | LOW | P1 |
| Rich compiler errors | HIGH | LOW | P1 |
| Bypass auto-generation | HIGH | LOW | P1 |
| State persistence | HIGH | LOW | P1 |
| DSP simulation / test mode | HIGH | MEDIUM | P1 |
| One complete reference plugin | HIGH | MEDIUM | P1 |
| Sample rate access in signal path | HIGH | LOW | P1 |
| Structural real-time safety | HIGH | HIGH | P2 (design now, enforce in v1.x) |
| Rust escape hatch | MEDIUM | MEDIUM | P2 |
| Expanded stdlib | MEDIUM | MEDIUM | P2 |
| Latency declaration | LOW | LOW | P2 |
| AU/CLAP backends | HIGH | HIGH | P3 (v2) |
| Declarative GUI system | HIGH | HIGH | P3 (v2) |
| MIDI instrument support | HIGH | HIGH | P3 (v2) |
| LSP / IDE integration | MEDIUM | HIGH | P3 (v2) |

---

## Competitor Feature Analysis

| Feature | Faust | Cmajor | nih-plug (raw) | Sequins (v1) |
|---------|-------|--------|----------------|--------------|
| Signal routing syntax | YES — algebraic composition (`:`/`,`/`~`) — powerful but unfamiliar | YES — C-style with explicit processor types | NO — hand-written process loop | YES — `->` declarative chain |
| Parameter declaration | YES — UI primitives (`hslider`, `vslider`) inline in signal graph | YES — `input` endpoints with value type | YES — `#[derive(Params)]` struct fields | YES — `param name: type = default [range]` |
| Built-in DSP stdlib | YES — 400+ functions (extensive but overwhelming) | YES — standard library with oscillators, filters | NO — author writes everything | YES — ~10 curated primitives for v1 |
| Real-time safety enforcement | PARTIAL — functional style avoids many issues, but no compile-time enforcement | NO — C-family, author's responsibility | NO — Rust safety but no audio-specific enforcement | YES (v1.x) — Rust type system + custom lint |
| AI-optimized design | NO — designed for human experts, multiple ways to express concepts | NO — C-family flexibility creates choice | NO — raw Rust boilerplate | YES — one canonical form, self-documenting syntax |
| Escape hatch to lower level | NO — Faust is closed (can interop via C FFI but not in-language) | PARTIAL — can call C from Cmajor | N/A — it's already the lowest level | YES — `raw_dsp {}` block drops to Rust |
| Test/simulation mode | YES — Web IDE with audio output, no DAW needed | YES — `cmaj` command line runner | NO — must load in DAW | YES — `sequins test` renders to signal/file |
| Single-command build | YES — `faust2vst` scripts | PARTIAL — cmaj generate JUCE project, then build | NO — manual Cargo + bundler setup | YES — `sequins build` |
| Plugin output format | VST2/VST3/AU/LADSPA/LV2 via architecture files | VST/AU/AAX via JUCE project export | VST3 + CLAP | VST3 (v1) |
| Compiler error quality | POOR — functional errors can be cryptic | MEDIUM — C-style errors | POOR — raw Rust compilation | HIGH — errors written for AI comprehension |
| GUI system | PARTIAL — auto-generated from UI primitives (basic sliders) | NO — delegates to JUCE | YES — egui/iced/VIZIA adapters | NO (v1) — host auto-generated UI |

---

## Sources

**HIGH confidence (official docs / primary sources):**
- VST3 Developer Portal: https://steinbergmedia.github.io/vst3_dev_portal/ — VST3 protocol requirements
- nih-plug documentation: https://nih-plug.robbertvanderhelm.nl/ — parameter types, plugin trait
- Faust Documentation: https://faustdoc.grame.fr/manual/syntax/ — language syntax and primitives
- nih-plug GitHub: https://github.com/robbert-vdh/nih-plug — current feature set

**MEDIUM confidence (multiple sources agree):**
- Cmajor website: https://cmajor.dev/ — language features and output targets
- Faust ecosystem overview: https://faust.grame.fr/ — 2024-2025 developments
- KVR Audio developer forums — real-world pain points in plugin development
- Audio File article on Cmajor (Nov 2024): https://audio-file.org/2024/11/06/cmajor-audio-programming-language/

**LOW confidence (single source or analysis-based):**
- Feature comparisons between languages based on synthesis of above sources — primary analysis by researcher

---
*Feature research for: Sequins — AI-native audio programming language + VST3 compiler*
*Researched: 2026-02-17*
