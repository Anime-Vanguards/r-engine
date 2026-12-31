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
  cost.rs              Work-clock instruction and shared engine-call prices
  cost/                Work-clock prices specific to one part of the engine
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
vendor/, patches/      Vendored patched Luau VM, ustr, and Lune datatypes (rebuilt by tools/vendor.mjs)
tests/animation/       Focused workspace tests for the curve, rotation and sampling files under src/animation/
tests/base/            Work clock, client profile and value tests against Base, Project and VM
tests/solver/          Focused collision, pivot and clock tests against Solver and Support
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

The public crate `r-engine` wires together 26 library crates. Each has a manifest in `crates/`.
The direct Luau binding owns its Rust and C++ sources under `crates/r-engine-luau/src/`. Each other library has a
root file `src/crate_<name>.rs` that names the modules it compiles from the folders above.
`r-engine-deps` is an empty crate for building the full set of outside libraries with the same features as the public crate.
The individual library crates can build without it.

```text
r-engine-luau      Luau ABI, compiler, VM ownership, values, callbacks and cancellation
r-engine-support   IDs, process paths, allocation controls, job environment tracking, test mode and sorting
r-engine-base      compiled-in data, reflection metadata and dump reader, decoded values, phase timers
r-engine-io        files, stamps, host calls and the Lune JSON codec
r-engine-vm        stored values, reflection defaults, shared clock, Luau counters, signal queues, scheduler, watchdog and live profiling
r-engine-luacore   the lowest part of the Luau API: arguments, method tables, raw access to the VM
r-engine-project   Rojo mounting, client profiles, project files, model plans and model assets
r-engine-run-api   run arguments and the lazy frame schedule shared by Sync and Record
r-engine-solver    physics: collision shapes and the constraint solver
r-engine-kinds     options, Lune colour and rotation conversions, joints, terrain, GUI layout, tweens and boot packs
r-engine-engine    Engine and State, the DOM, shared Luau dispatch, spatial queries, joints, assets and scheduler operations
r-engine-script    builtin functions, datatype registration and user and secret bindings
r-engine-physics   collision groups, joint registration, motor stepping and joint index checks
r-engine-world     camera movement, terrain tools, regions, navigation, CSG and interaction
r-engine-sound     sound methods and playback loudness
r-engine-anim      animation tracks, poses and clips
r-engine-assets    image fetching and decoding
r-engine-gui       GUI layout, hit tests, style resolution and frame scheduling
r-engine-services  service registration, project mounting, reflection, encoding, text filtering and JSON
r-engine-guiserv   input actions, localization and tweens
r-engine-lualib    Luau instance access, shared tables and rig helpers
r-engine-motion    the physics step, sensors, humanoids, gravity and ownership
r-engine-sync      remote events and calls, message encoding and copying
r-engine-record    the recorder
r-engine-profiler  the reports' JSON writer
r-engine-top       profile reports, `r-engine serve`, Lune runs
```

Cargo can build these parts independently once their shared inputs are ready.

- Base, IO, Solver, Profiler and the test switch share only Support. None needs Luau. Project uses Base and IO, so
  `cargo check --locked -p r-engine-run-api` checks project loading and run arguments without building Luau either.
- VM depends on Base and the Luau binding. It builds alongside Project. Both use the same reflection database. Base decodes model data
  in `value/in_base.rs`, and VM materializes the runtime `Value` in `value.rs`. Its `Reflection` adds defaults to
  the metadata lookups. The modules named `in_base` in earlier releases retain those paths for callers.
- Luacore and Kinds both feed Engine. Project and Solver provide types for Kinds. Kinds combines project data
  with VM types and owns the Lune conversions for received models. The GUI colour conversion lives in Lualib.
- The fourteen subsystems (Script through Record and Top), can build in parallel once Engine and
  their other shared inputs are ready. Keep operations called by several of them with the data they use in Engine.
  Services mounts project trees and snapshots. Engine keeps lazy instance lookups and project state for other subsystems.
  GUI runs the frame phases that apply styles, release render signals and decide when idle frames can be skipped.
  Engine keeps the queues, clocks and immediate dispatch shared by instance handlers.
  The public crate combines the installers, wires up Luau globals and runs the frame and loopback sessions.
  Run API depends only on Project inside the workspace. The public crate connects the recorder to the session driver.
  Session startup embeds the scripts it loads. Warmup and the boot pack use those same strings.
  The selector parser in Kinds and typed comparisons in Luacore serve both Lune and Services.

The production graph starts at `r-engine` and includes internal build and normal dependencies, including optional ones.
`split.json` sets the limits for direct edges, the longest path and the depth of the lower crates. Test crates are counted separately.

Use these rules when adding code.

- Keep the library's public paths in `src/lib.rs`. Inside the library, import the modules each crate actually uses.
  For example, `crate::world::frame` and the public `r_engine::world::frame` can name the same module.
- A module can have parts in other crates: what needs more than the module's crate has, and what a crate below it needs.
  Keep existing `in_*` module names stable for callers. For example, `src/world/in_motion.rs` installs operations
  from multiple subsystems and now belongs to the public crate. The `#[path]` modules at the end of `src/lib.rs`
  and `src/crate_engine.rs` group related imports and module declarations under their owning crate.
- What another crate uses has to be `pub`; it carries `#[doc(hidden)]` when it isn't part of the library's API.
- A new module inside an existing one is declared in its parent's file. Declare a new top-level module in the root file of
  its owning crate and pass it on where needed. A re-export creates a dependency even when no function calls into that crate.
- Put a shared operation with the data it works on. Put code that needs both branches where they meet, or pass a callback
  down from there. `node --test tools/ci/test.mjs` checks the independent paths, including indirect dependencies.
- Keep prices that only one crate uses with that crate in `src/cost/in_<crate>.rs`. The library exports them at
  `r_engine::cost`. Editing one of these prices leaves Base and unrelated crates fresh.
- A small function that other crates call in a hot loop needs `#[inline]`: without it the call isn't inlined across crates.
- Tests are in `crates/r-engine-tests-*`, by the part of the engine they need; their root files are `src/crate_tests_*.rs`.
  The in-world suite exercises geometry and the solver without Luau. The in-rest suite covers project data, costs
  and VM primitives without Engine. The other five suites link the full library and its session test helpers.

