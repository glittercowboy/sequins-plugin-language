# Roadmap: Sequins

## Milestones

- [x] **v1.0 Sequins** — Phases 1-5 (shipped 2026-02-17)
- [ ] **v1.1 Ship-Ready Language** — Phases 6-10 (active)

## Phases

<details>
<summary>✅ v1.0 Sequins (Phases 1-5) — SHIPPED 2026-02-17</summary>

- [x] Phase 1: Compiler Frontend (4/4 plans) — completed 2026-02-17
- [x] Phase 2: Codegen + Shippable Slice (4/4 plans) — completed 2026-02-17
- [x] Phase 3: Signal Flow Graph + DSP Simulation (3/3 plans) — completed 2026-02-17
- [x] Phase 4: DSP Stdlib + Reference Plugin (4/4 plans) — completed 2026-02-17
- [x] Phase 5: Verification + Documentation Cleanup (1/1 plan) — completed 2026-02-17

</details>

### v1.1 Ship-Ready Language

- [ ] **Phase 6: IR Foundation and Codegen Refactor** - Named-bus codegen model, state field indexing, regression guard for existing fixtures
- [ ] **Phase 7: Parallel Routing and Signal Math** - split/merge syntax, signal math operations, true dry/wet fix, CLAP format output
- [ ] **Phase 8: Feedback Mechanism** - Feedback path syntax with enforced 1-sample delay, algebraic loop compile error
- [ ] **Phase 9: DSP Primitives, raw_dsp, RT-Safety, AU, Latency** - Six new DSP nodes, escape hatch, RT-safety enforcement, AUv2 format, latency declaration
- [x] **Phase 10: Regression Hardening and Reference Plugin** - Full DAW validation, snapshot review, POC plugin exercising all v1.1 features

## Phase Details

### Phase 6: IR Foundation and Codegen Refactor
**Goal**: The codegen and IR layers are structurally sound for parallel signal paths — named-bus model replaces single-bus assumption, state fields are indexed by schedule position, and existing fixtures are protected by a byte-identical regression guard.
**Depends on**: Nothing (first v1.1 phase)
**Requirements**: QUAL-01
**Success Criteria** (what must be TRUE):
  1. `sequins build` on existing `gain.sqns` and `osc_adsr.sqns` produces byte-identical output after all IR refactor changes (QUAL-01 regression guard is live)
  2. A plugin with two filters of the same type in one process block compiles without state field name collision (state fields are `n0_biquad_x1_l`, `n1_biquad_x1_l`, not flat `biquad_x1_l`)
  3. All existing snapshot tests pass green after the named-bus codegen refactor with no accepted diffs
**Plans:** 2 plans
Plans:
- [ ] 06-01-PLAN.md — Regression guard (QUAL-01 fixture snapshots) + indexed schedule API
- [ ] 06-02-PLAN.md — State field indexing, named-bus signal variables, two-filter collision test

### Phase 7: Parallel Routing and Signal Math
**Goal**: Users can split an audio signal into parallel paths, merge them back, apply signal math operations, and get correct dry/wet behavior at 0% and 100%. CLAP format is produced alongside VST3 on every build.
**Depends on**: Phase 6
**Requirements**: ROUTE-01, ROUTE-02, ROUTE-03, ROUTE-04, FMT-01, FMT-03, LANG-09, TYPE-01, TYPE-02
**Success Criteria** (what must be TRUE):
  1. A `.sqns` plugin using `split`/`merge` with a filter on one path and dry pass on the other compiles to a working CLAP plugin that passes pluginval
  2. A dry/wet parameter at 0% passes the original signal through unchanged (fully dry); at 100% the wet signal is the only output — no silent muting
  3. `mix(dry, wet, 0.5)`, `add(a, b)`, and `multiply(signal, 0.5)` are valid signal math expressions that compile and produce correct DSP output in `sequins test`
  4. A plugin using two `biquad` nodes simultaneously compiles and both nodes operate independently without signal crosstalk
  5. Routing an LFO control signal directly to the audio output produces a type error with a fix hint (TYPE-02 control signal protection active)
**Plans:** 4 plans
Plans:
- [ ] 07-01-PLAN.md — CLAP format emission (FMT-01, FMT-03)
- [ ] 07-02-PLAN.md — Parser and IR for signal math: mix/add/multiply (ROUTE-01, ROUTE-02, ROUTE-03)
- [ ] 07-03-PLAN.md — Codegen + routing fixture + simulation (ROUTE-01-04, LANG-09)
- [ ] 07-04-PLAN.md — Signal type enforcement: control vs audio (TYPE-01, TYPE-02)

### Phase 8: Feedback Mechanism
**Goal**: Users can create feedback paths in a plugin. The compiler enforces the 1-sample delay requirement and rejects algebraic loops at compile time.
**Depends on**: Phase 7
**Requirements**: ROUTE-05, ROUTE-06, COMP-01
**Success Criteria** (what must be TRUE):
  1. A delay-with-feedback plugin compiles and produces the expected decaying echo output in `sequins test`
  2. Writing a feedback path without a delay node inside it produces compile error E0321 (algebraic loop) with a message pointing to the cycle
  3. A plugin with a waveshaper or feedback path that lacks an explicit `dc_blocker` node receives a compiler warning that one was auto-inserted
**Plans:** 3 plans
Plans:
- [ ] 08-01-PLAN.md — EdgeKind IR change + ROUTE-06 algebraic loop validation (E0321)
- [ ] 08-02-PLAN.md — Feedback parser/lowering/codegen/simulation + decaying echo fixture (ROUTE-05)
- [ ] 08-03-PLAN.md — Severity::Warning + COMP-01 DC blocker auto-insertion

### Phase 9: DSP Primitives, raw_dsp, RT-Safety, AU, Latency
**Goal**: Users have access to six new DSP primitives (LFO, envelope follower, allpass, waveshaper, DC blocker, noise), a `raw_dsp {}` escape hatch for custom Rust DSP, RT-safety enforcement that catches allocations during `sequins test`, AUv2 output that loads in Logic Pro, and a static latency declaration.
**Depends on**: Phase 8 (DSP primitives that combine with feedback are fully expressive only after feedback exists), Phase 7 (AU wraps CLAP via clap-wrapper-rs)
**Requirements**: DSP-06, DSP-07, DSP-08, DSP-09, DSP-10, DSP-11, SAFE-01, SAFE-02, SAFE-03, FMT-02, TOOL-07
**Success Criteria** (what must be TRUE):
  1. An LFO node (sine, triangle, square, sawtooth waveforms) modulating a gain parameter compiles to a working plugin and the modulation is audible
  2. An envelope follower node tracking input amplitude compiles to a working plugin; `sequins test` confirms output amplitude correlates with input amplitude
  3. A `raw_dsp {}` block with inline Rust DSP compiles and the generated plugin processes audio correctly; a compiler warning is emitted that RT-safety is the author's responsibility
  4. Running `sequins test` on a plugin whose `raw_dsp {}` block contains a heap allocation (`Vec::new()`) reports an RT-safety violation with a stack trace
  5. `sequins build --au` produces a `.component` bundle that loads in Logic Pro and passes its AU validation
  6. A plugin with `latency: 512` in its plugin block reports 512 samples of latency to the DAW (verified via pluginval latency test)
**Plans:** 4 plans
Plans:
- [ ] 09-01-PLAN.md — Latency declaration (TOOL-07) + LFO primitive (DSP-06)
- [ ] 09-02-PLAN.md — AUv2 format output via clap-wrapper-rs (FMT-02)
- [ ] 09-03-PLAN.md — Envelope follower (DSP-07) + Allpass (DSP-08) + Waveshaper/COMP-01 (DSP-09) + DC blocker verify (DSP-10)
- [ ] 09-04-PLAN.md — Noise generator (DSP-11) + raw_dsp escape hatch (SAFE-01) + RT-safety (SAFE-02, SAFE-03)

### Phase 10: Regression Hardening and Reference Plugin
**Goal**: All v1.1 features are validated end-to-end in a real DAW, snapshot regressions are individually reviewed and clean, and a complete reference plugin demonstrates parallel routing, feedback, and at least two v1.1 primitives working together.
**Depends on**: Phase 9
**Requirements**: POC-02
**Success Criteria** (what must be TRUE):
  1. A reference plugin using parallel routing (`split`/`merge`), a feedback path, an LFO modulating a parameter, and an envelope follower loads in Logic Pro (AU) or Bitwig (CLAP) and processes audio without crashes or silent output
  2. CLAP preset save and recall round-trips correctly in Bitwig or Reaper (parameter values survive a session reload)
  3. AUv2 preset save and recall round-trips correctly in Logic Pro
  4. All snapshot diffs from v1.1 phases have been individually reviewed and accepted — no batch-accepted diffs remain
**Plans:** 2/2 plans executed
Plans:
- [x] 10-01-PLAN.md — Snapshot audit + reference plugin fixture + codegen snapshot
- [x] 10-02-PLAN.md — DAW build (AU + CLAP) + auval + Lex verification + preset round-trip

## Progress

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 1. Compiler Frontend | v1.0 | 4/4 | Complete | 2026-02-17 |
| 2. Codegen + Shippable Slice | v1.0 | 4/4 | Complete | 2026-02-17 |
| 3. Signal Flow Graph + DSP Simulation | v1.0 | 3/3 | Complete | 2026-02-17 |
| 4. DSP Stdlib + Reference Plugin | v1.0 | 4/4 | Complete | 2026-02-17 |
| 5. Verification + Documentation Cleanup | v1.0 | 1/1 | Complete | 2026-02-17 |
| 6. IR Foundation and Codegen Refactor | v1.1 | 0/2 | Planned | - |
| 7. Parallel Routing and Signal Math | v1.1 | 0/4 | Planned | - |
| 8. Feedback Mechanism | v1.1 | 0/? | Not started | - |
| 9. DSP Primitives, raw_dsp, RT-Safety, AU, Latency | v1.1 | 0/? | Not started | - |
| 10. Regression Hardening and Reference Plugin | v1.1 | 2/2 | Complete | 2026-02-18 |
