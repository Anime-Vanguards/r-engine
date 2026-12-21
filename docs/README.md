# r-engine documentation

Reference guides for building, running, embedding, and verifying `r-engine`. For an overview and quick start, see the [README](../README.md).

| Guide | Covers |
|---|---|
| [contributing.md](contributing.md) | Script probes and the cost of batch, server and recording changes |
| [building.md](building.md) | Release binaries, supported platforms, state paths, source builds, Cargo features, mimalloc, and updating Luau |
| [cli.md](cli.md) | `r-engine run`, `r-engine record`, `r-engine serve`, harnesses and `Context`, engine flags, watchdogs, 3D recordings, animation, profiling, profile viewer, what-if comparisons, and env vars |
| [sound.md](sound.md) | Mixing a recording's sound log: groups, copies, the listener, attenuation, panning and pitch, with each rule's source |
| [api.md](api.md) | Embedding `r_engine` in Rust, custom `Layer`/`Extension` hooks, bundles, model plans, and Cargo git dependencies |
| [engine.md](engine.md) | Engine contract: internal architecture, Studio-measured rules, recording formats, and known limitations |
| [verification.md](verification.md) | Unit tests, parity probes, loopback tests, and downstream checks |
| [layout.md](layout.md) | Repository source tree layout |
