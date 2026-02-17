# Milestones

## v1.0 Sequins (Shipped: 2026-02-17)

**Phases:** 5 | **Plans:** 16 | **Requirements:** 20/20
**Lines of code:** 9,100 Rust + 71 Sequins | **Files:** 184
**Timeline:** 2026-02-17 (07:53 → 16:18, ~8.5 hours)
**Execution time:** ~2 hours across 16 plans (avg 7 min/plan)

**Delivered:** The first AI-native audio programming language — a complete compiler pipeline from `.sqns` source to working VST3 plugins, validated in Logic Pro on Apple Silicon.

**Key accomplishments:**
1. Complete compiler frontend — lexer (logos), parser (chumsky), type checker with Elm-quality error messages
2. Code generation producing human-readable nih-plug Rust with auto-bypass and parameter serialization
3. `sequins build` → `.vst3` end-to-end pipeline, validated by pluginval (strictness 5) and Logic Pro
4. Signal Flow Graph IR with petgraph DAG, topological scheduling, and cycle detection
5. `sequins test` — DSP simulation via fundsp, validates signal math in <2s without a DAW
6. Full v1 DSL surface — 5 DSP primitives (gain, biquad, delay, oscillator, ADSR), parameter declarations, `->` signal routing
7. SequinsDelay reference plugin — stereo delay with filter, validated in Logic Pro on Apple Silicon

**Known limitations (v1.1 scope):**
- mix param doesn't behave as true dry/wet (no parallel dry path)
- RT-safety zones reserved in AST but not enforced
- VST3 only (no AU/CLAP)

---

