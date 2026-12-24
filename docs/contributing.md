# Reproducing a parity gap or measuring an optimization

Start with the [build instructions](../CONTRIBUTING.md#development-setup) and [allowed sources](../CONTRIBUTING.md#sources).
Run these commands from the repository root with a release build and Node.js 22.
The examples use `target/release/r-engine`. Append `.exe` to the executable path on Windows.

## Pick a case

In [r-engine deployments](https://github.com/Anime-Vanguards/r-engine/deployments), open the latest successful
`github-pages` deployment. On the [parity page](../tools/parity-page/README.md), follow a group down to a case.
Save its link, the result's revision and your local `git rev-parse HEAD`.
For a case that differs, reproduce the first difference. For one that isn't measured, the page says what is missing.
If the test skips locally, check its prerequisites.
Before starting a large change, [agree on the approach in an issue](../CONTRIBUTING.md#before-you-open-a-pr).

## Replay one script

The [source map](layout.md) points to the implementation. For a scheduling change, start with
[task_order.luau](../tools/parity/probes/task_order.luau). The [client](../tools/parity/expected/task_order.txt)
and [server](../tools/parity/expected/server/task_order.txt) expectations identify the reference and execution context.

```sh
node tools/parity/run.mjs task_order --diff --lines ../task-client.json --r-engine target/release/r-engine
node tools/parity/run.mjs task_order --server --diff --lines ../task-server.json --r-engine target/release/r-engine
```

Check the reported probe name and line counts. Read the first differing line with the preceding events.
`known` counts existing exceptions and `diff` counts unexpected differences. Save the two line files, then
use new filenames after the change. Compare both sides even if the original report names only one.
For a client/server interaction, choose a paired probe and use `--loopback`.

To add a case, follow the [probe format](../tools/parity/README.md#authoring-a-probe) and
[expected-line rules](../tools/parity/README.md#where-expected-lines-come-from).
Keep the script deterministic. For ordering bugs, print the event sequence, side and frame.
Record the place settings, signal mode and measured frame intervals on each relevant side if timing matters.
Test a second ordering the patch could break. Run `cargo test --release --test parity` for the wider check.
A newly matching line can retire its precise exception. Never regenerate the known list to hide a failure.

For a timing change, check what the probe observes in the engine before debugging its presentation.
The [r-interface](https://github.com/Anime-Vanguards/r-interface) tests cover UI rendering
and [r-object](https://github.com/Anime-Vanguards/r-object) covers 3D rendering.

## Measure a change

For the runtime cost of one script, use the [CLI profiler](cli.md) to find where time goes.
Measure the end-to-end gain again with profiling off.

Use `batch-cold` and `batch-warm` for module or batch changes, `serve-series` for a long-lived worker,
and `record` for recording overhead. For a smaller trial, add `--workload batch-cold,batch-warm` to both runs.
Check the saved parity lines for behavioral changes, including error text and ordering.

Run the first measurement on the base commit. Rebuild with the change, then run the second measurement
on the same machine. Use fresh output names if you already have results. To select a different release binary,
add `--r-engine <path>` to both measurements with the corresponding path.

```sh
node tools/resources/measure.mjs --list
node tools/resources/measure.mjs --suite ci --repeat 3 --compare none --out ../r-engine-before.json
# Rebuild the changed revision here.
node tools/resources/measure.mjs --suite ci --repeat 3 --compare ../r-engine-before.json --out ../r-engine-after.json
```

Keep the inputs, worker count and cache conditions fixed. Report cold and warm runs separately.
The tool compares medians. For a speed claim, report elapsed times and their range from the JSON runs.
If the ranges overlap, alternate the two builds for more trials. Time and CPU are informational.
Check memory, bytes written and disk space retained for regressions as well.
Keep the [CI resource budgets](../AGENTS.md#resource-budgets) in force.

## What to put in the PR

- Link the case or workload. Give the two commits, commands, OS, hardware and settings so another person can repeat it.
- Show the smallest input, the expected result, both actual results and any remaining differences.
  For a speedup, give jobs per batch and worker count and show that the same jobs completed.
- For new Studio evidence, use a scene you made in unmodified Studio through documented APIs. Give the version,
  settings and repeat results. Follow the [source rules](../CONTRIBUTING.md#sources), including the `Source:` line
  on each commit and in the PR. Only share material you can redistribute.
- List the [checks you ran](../CONTRIBUTING.md#pull-request-guidelines) and explain any skips.
  For a behavior fix, include a regression test that fails on the base build.
  Keep generated runs out of the commit and explain any change to expected output with independent evidence.
