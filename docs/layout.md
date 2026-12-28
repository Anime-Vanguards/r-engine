# Source layout

Directory and module overview for `r-engine`.

```text
src/
  lib.rs               Engine, Options, State, Hooks, Layer, Extension, compiled-in data
  alloc.rs             Long-lived heap for warm-service shared state, and the allocator controls `r-engine serve` uses (both
                       answered by main.rs's mimalloc; the library calls no allocator itself)
  emulator.rs          High-level Emulator wrapper owning Engine, Lua VM, and mounted project
  launch.rs            CLI engine option parsing -> Options, roots, mounts; Host trait
  mount.rs             Project mount orchestration
  rojo.rs              Rojo project files (`--rojo`): a project's tree read into mounts, shared with r-interface
                       (end-to-end tests in rojo_tests.rs)
  dom.rs               Instance arena/DOM
  reflection.rs        Studio reflection database lookup & property metadata
  reflection/          members.rs: metadata for tools (methods, events, callbacks, permits, display, rbx-dom's tags), the
                       dump's load-time reader
  value.rs             Roblox property Value representation
  signal.rs            Deferred signal queues and connections
  instance.rs          Instance methods and lifecycle
  derived.rs           Derived property views
  output.rs            Structured output & diagnostics log
  scheduler.rs         Virtual clock, task library, RunService frame phases, recorded Studio clocks
  cost.rs              Work-clock instruction and engine-call prices
  services/            Per-class Roblox service and instance behaviors
  gui/                 The GUI layout a client computes (layout/: sizes, AutomaticSize, constraints, list / grid / page /
                       table / flex layouts, scrolling, text bounds, the per-frame pass; tests in layout/tests.rs), the
                       LayerCollectors' order (layers.rs), styled values (styled.rs), Path2D parents (path2d_layout.rs) and
                       the text interface with its default (text.rs, measuring with text_measure.rs)
  text_measure.rs      Text measured with Studio's per-font advances: TextService and the layout's text
  project.rs, project/ Rojo mounting, models, snapshots, Studio placeholders, bundles,
                       ModelPlan & lazy instantiation (plan.rs, plan/codec.rs), JSON models (json_model.rs)
  loopback/            `--run-context loopback`: paired server + client replication and remotes, their C-API copier, lazily
                       paired Studio-only instances (tests in loopback_tests.rs; tests/library/alloc_counts.rs, tests/loopback_bench.rs
                       and tools/bench/loopback/ hold its allocation guard and bench)
  serve/               `r-engine serve` daemon and `--service` client
  fetches.rs           Asset downloads beside a live host's frames, and their replay
  timing.rs, files.rs  `--profile` phase timers and cache file stamps
  watchdog.rs          Script timeout, wall-clock cap, and parent-death watchdog
  hostcall.rs          Context.HostCall: a harness's connection to the program that started the run
  lua/                 Luau-facing API: Instance userdata, datatypes, globals, require, Luau stubs
  world/               3D world transforms, spatial queries and their broadphase, Camera projections, fields of view and moves, Humanoids
  record/              3D scene & timeline recorder (`r-engine record`)
  animation/           AnimationTracks, Animator stepping, KeyframeSequence & CurveAnimation loaders
  meshes.rs            EditableMesh and FileMesh snapshot export
  profile.rs           Simulation profiler (plus microprofile.rs, luau_profile.rs)
  profiler/            Profiling suite (`--profile <kinds>`), HTML/JSON reports, `r-engine profile diff`,
                       and `hw/` hardware-counter service client
  trace.rs             Context.TraceWrites (Luau call sites of Parent/property writes)
  census.rs            Context.Census (live threads, connections, timers, instances by source line)

build.rs               Compiles the C++ half of the program's heap
build/                 What the crates' build scripts share: the digest keying cached `<bundle>.plan` files
data/                  Compiled-in Studio reflection dump (reflection.json; tools/dump-reflection.luau,
                       tools/reflection-diff.mjs), font enums, text metrics, and the canonical normalization table
                       utf8.nfcnormalize / nfdnormalize read (unicode-normalization.rs; tools/unicode-normalization.mjs)
vendor/, patches/      Vendored patched Luau VM, mlua-sys, ustr, and Lune datatypes (rebuilt by tools/vendor.mjs)
tests/animation/       Focused workspace tests for the curve, rotation and sampling files under src/animation/
profile-view/          Separate workspace crate & binary (`r-engine-profile-view`) for terminal UI and
                       PNG/SVG/text profile rendering (bundles JetBrains Mono under fonts/)
tools/
  cost-parity/         Work-clock parity benchmark against real Roblox clients, fits, reference sessions
  luau-cost/           Historical Studio-playtest work-clock fit
  hw-counters/         Separate Windows service crate (`r-engine-hw-counters`) and setup.ps1 for `--profile hw`
  what-if/             Variant benchmark scripts for `r-engine profile try`
  profile-demo/        Intentionally slow demo harness for trying the profiler (see README)
  resources/           Resource budgets: heavy workloads measured for disk writes, disk space, memory and page faults
                       against baseline.json (measure.mjs, history.mjs; AGENTS.md "Resource budgets")
tests/                 Library tests in one binary (`library.rs`: the patched VM, allocation counts), parity runner (`parity.rs`),
                       process guards
docs/engine.md         Public engine contract: architecture, rules, and formats
```

## Crates

The library is 21 crates in `crates/`. Each `Cargo.toml` there points to a root file, `src/crate_<name>.rs`, which names
the crate's modules; the source files themselves stay in the folders above. A crate can use only the ones before it:

```text
r-engine-deps      no code: the outside crates and their features, for all the others
r-engine-base      compiled-in data, reflection, values, costs, file helpers, the watchdog, the profilers' counters
r-engine-luacore   the lowest part of the Luau API: arguments, method tables, raw access to the VM
r-engine-project   Rojo mounting, project files, model plans, model assets
r-engine-solver    physics: collision shapes and the constraint solver
r-engine-kinds     types that the state holds: joints, terrain, GUI layout, tweens, boot packs
r-engine-engine    `Engine`, `State`, the DOM, instances, the scheduler, the physics state
r-engine-script    requires, the VM's threads and actors, datatypes
r-engine-physics   joints, the broadphase, spatial queries
r-engine-world     parts, cameras, frames, sensors
r-engine-sound     sounds, CSG, regions, navigation
r-engine-anim      animations, meshes, images
r-engine-gui       GUI layout, styles, hit tests
r-engine-services  most services and the instances' Luau methods
r-engine-guiserv   audio, input actions, localization, tweens
r-engine-lualib    globals, shared tables, the Luau stubs
r-engine-motion    the physics step, humanoids, gravity
r-engine-sync      loopback replication
r-engine-record    the recorder
r-engine-profiler  the reports' JSON writer
r-engine-top       profile reports, `r-engine serve`, Lune runs
```

- Paths don't change: a crate's root file also passes on the modules of the crates below it, so `crate::world::frame` means the
  same in every crate, and `r_engine::world::frame` the same for a program that uses the library.
- A module can have parts in other crates: what needs more than the module's crate has, and what a crate below it needs.
  Such a part is `in_<crate>.rs` in the module's folder: `src/world/in_services.rs` is what `r-engine-services` holds of `world`.
- What another crate uses has to be `pub`; it carries `#[doc(hidden)]` when it isn't part of the library's API.
- A new module inside an existing one is declared in its parent's file. A new top-level module is declared in the root file of
  its crate and passed on in the root files of the crates above it and in `src/lib.rs`.
- When the compiler doesn't find something that a crate further up has, move the new code up (into that crate's
  `in_<crate>.rs`) or hand the function in from above; a crate can't depend on one above it.
- A small function that other crates call in a hot loop needs `#[inline]`: without it the call isn't inlined across crates.
- Tests are in `crates/r-engine-tests-*`, by the part of the engine they need; their root files are `src/crate_tests_*.rs`.

