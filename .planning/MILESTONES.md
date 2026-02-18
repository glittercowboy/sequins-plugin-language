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


## v1.1 Ship-Ready Language (Shipped: 2026-02-18)

**Phases:** 5 | **Plans:** 15 | **Requirements:** 25/25
**Lines of code:** 14,528 Rust + 395 Sequins | **v1.1 delta:** +8,297 / -340 lines across 68 files
**Timeline:** 2026-02-17 → 2026-02-18 (2 days)

**Delivered:** Complete effects programming language — parallel routing, feedback, six new DSP primitives, three plugin formats (VST3 + CLAP + AU), raw Rust escape hatch, and RT-safety enforcement.

**Key accomplishments:**
1. Named-bus codegen model with position-indexed state fields — foundation for parallel routing
2. Parallel signal routing (split/merge), signal math (mix/add/multiply), and true dry/wet fix
3. Feedback mechanism with compiler-enforced 1-sample delay and algebraic loop detection (E0321)
4. Six new DSP primitives: LFO (4 waveforms), envelope follower, allpass, waveshaper, DC blocker, noise
5. `raw_dsp {}` escape hatch with static RT-safety analysis (E0600), AUv2 format output, latency declaration
6. CLAP + AU format output — triples DAW coverage (VST3 + CLAP + AUv2)
7. Reference plugin exercising all v1.1 features validated in Logic Pro + Ableton

**Tech debt accepted:**
- `sequins test` missing 3 validation passes present in `sequins build` (test/build parity gap)
- W0001/W0002 warnings only visible in `--verbose` mode
- SAFE-02 provides source-location spans instead of runtime stack traces

---

