# Work-clock parity benchmark (`tools/cost-parity`)

`os.clock` in `r-engine` is a deterministic work clock priced to match a real Roblox client ([docs/engine.md](../../docs/engine.md), `src/cost.rs`). This benchmark suite runs ~400 identical workloads in both `r-engine` and a real Roblox client to measure and calibrate per-operation pricing.

## Files

- **`Corpus.luau`:** Engine-call benchmarks grouped by family (reads, writes, methods, finds, attributes, `Instance.new`, `Clone`, reparenting, `Destroy`, signals, threads, tweens, datatypes, library calls, errors caught by a `pcall`, GC, memory, plus `libsize` and `json` scaling across 10–100,000 elements and 1 KB–1 MB). Uses median of 9 rounds; memory rows keep objects alive across rounds to isolate GC and internal bridge-table growth spikes.
- **`Language.luau`:** Pure Luau microbenchmarks loaded three ways: standard interpreted, `--!native`, and after `getfenv()` (unsafe environment disabling fastcall/import optimizations, running `M.Unsafe` rows).
- **`parity.py`:** Runs either engine, compares results, and prints error tables.
- **`fit.py`:** Computes per-row residuals (`residuals`) and fits pricing models (`luau`, `luau --native`, `library`, `sizes`) strictly on non-held-out rows.
- **`reference/`:** Captured client sessions backing `src/cost.rs` prices and `BENCH_BANDS`.

One-third of workloads are deterministically held out by name hash (`parity.held_out`) so prices cannot overfit; held-out error is reported separately (`parity.py compare --fit-rows` lists fit-eligible rows).

## Commands

```sh
python -I tools/cost-parity/parity.py r-engine --r-engine target/release/r-engine.exe --out r-engine.json
python -I tools/cost-parity/parity.py r-engine --device phone --out r-engine-phone.json
python -I tools/cost-parity/parity.py job > job.luau
python -I tools/cost-parity/parity.py compare r-engine.json engine.json [engine2.json ...]
python -I tools/cost-parity/parity.py compare r-engine.json tools/cost-parity/reference/*.json --fastest

python -I tools/cost-parity/fit.py residuals r-engine.json engine.json --family method
python -I tools/cost-parity/fit.py luau r-engine.json engine.json [--native]
python -I tools/cost-parity/fit.py sizes r-engine.json tools/cost-parity/reference/*.json --fastest
```

For a regular desktop client script (identity 2), use `job --inline` and `r-engine --inline` with matching families and rounds.
This embeds the corpus and the interpreted language workloads in the script. It skips the separate native and unsafe
modules, leaves `ModuleScript.Source` untouched and marks the result with `meta.inline`. The offline profile defaults
to Windows in this mode. Compare like modes because compiling the workloads together can change their bytecode.

Pass `--fastest` to compare against each row's minimum across sessions (slower sessions reflect background scheduling or GC phase noise).

**Native rows:** Roblox compiles `--!native` code for server scripts and for client scripts on Android only ([docs](https://create.roblox.com/docs/luau/native-code-gen)), so r-engine prices it natively there and interpreted on any other client. The kept reference sessions ran native rows natively, so `parity.py r-engine` runs as an Android client (`--platform`).

**Running on a real Roblox client:** Execute `job.luau` in any playtest client with identity 4 (needed to write `ModuleScript.Source` and `require` it) and save the returned JSON. Always run the full corpus per session (realistic heap sizes shift string allocation costs 2–3x), keep `Corpus.Cleanup` active between family groups so leftover parts don't pollute spatial queries, and average/take the fastest across multiple sessions because allocating datatype rows vary 2–3x with GC phase.

## Reference sessions and accuracy

- **Studio 0.744 baseline (`2026-11-08`):** Rendered client running a match place (`cost::REFERENCE_CLIENT`): `client-full-*` (full corpus), `client-sizes-*` (`libsize`, `json`, `gc`, `task`, `method`, `lib`), `client-libsize-*`, and `client-buffers-1` (256 KB / 4 MB buffer rows). After the size fit, median held-out error dropped from **25.2%** (`0.06–1.37x` p10–p90) to **15.2%** (`0.55–1.34x`, 173 priced rows; **16.5%** across all 180 rows including 7 zero-priced `LUAU_BUFFER_FRESH_BYTE` rows). Check bands with `bands.py <r-engine.json> --priced`.
- **Studio 0.747 update (`2026-11-14`):** `client-747-full-*` (3 full-corpus sessions). Matches 0.744 closely (`0.99x` median, `0.77–1.08x` p10–p90) except Luau 0.747's faster `string.split` (5-part split `245 → 71 ns`, fitted via `libsize.string.split.*` 10–10,000 parts). Against all kept sessions, median held-out error is **16.5%** (`0.60–1.38x`, 175 rows; down from 17.6%).

## Paired timings under load

Run `python -I tools/cost-parity/parity.py forecast request.json history.json` before a desktop comparison.
This optional estimate accounts for a PC that was busy on its last independent recording. It leaves the
work clock and the raw comparison intact. It cannot predict a load change, a scheduling delay or the
sign of a small improvement that changes direction between runs.

An example request for two estimates in microseconds, before and after the same change

```json
{"profile":"pc-build-1","family":"navigation","start":200,
 "pairs":[{"name":"open","change":"edit-1","sameStep":true,"before":50,"after":30}]}
```

An example history file with one earlier recording

```json
[{"profile":"pc-build-1","family":"buttons","available":172,"cpu":86,
  "pairs":[{"name":"set","change":"edit-2","sameStep":true,"before":8,"after":4,
            "measuredBefore":16,"measuredAfter":8}]}]
```

Use the same clock in seconds for the request start and when each earlier result became available.
Use one unit throughout for elapsed times. Include the machine, device settings, client version and
estimator build in the profile identifier. Record average host CPU use in percent during each earlier
run. Keep related workloads in the same family. Give each change the same identifier across sizes
and repetitions, with a unique pair name per recording. Mark `sameStep` true only if both intervals
measure local work without waiting across scheduler phases. Supply measurements only in the history.

The command excludes other profiles, the requested family, recordings sharing any requested change
and results unavailable before the start. It uses raw times if the latest remaining recording is
ambiguous, older than 120 seconds or below 47% CPU. These thresholds describe the tested Studio
0.751 desktop sessions. They may miss a busy period or outlast it on another machine.

For earlier busy runs, take the geometric mean of the two measured-to-raw ratios of each positive
same-step pair. Use the median log ratio per change, then the median across changes. Limit the
resulting multiplier to one third through three. Report the raw and scaled times and their signed
differences together. The example predicts 100 and 60 microseconds, a change of −40. Waits retain
their raw estimates. An empty history (`[]`) or no usable ratios also preserves the raw times.

Set `leadSeconds` on the request to reserve processing time. For example, 10 excludes results
available ten seconds or less before the start. The default of zero is useful for a retrospective
check. The 120 seconds still run to the start. The result includes the most recent independent
load reading, its age at launch and the zero-based history indices of the latest recording and
the contributing recordings. Older busy recordings still supply ratios, so use a history that
represents the same operating conditions.

## Scheduler time after a warmup

Use `python -I tools/cost-parity/parity.py schedule request.json warmup.json` to estimate
the median cost of one scheduler invocation in a later phase of the same session.
Use microseconds throughout. Choose the idle phase before recording and keep the same
instrumentation, scheduler, build and device across phases. Use a unique session ID for
each run. Measure the client and server separately.

An example request for the next phase

```json
{"session":"run-1","side":"client","phase":"play","start":80,"rawUs":40}
```

The completed warmup on that client

```json
{"session":"run-1","side":"client","phase":"idle","available":79,
 "samples":30,"rawSamples":20,"measuredUs":25,"rawUs":20}
```

Both `rawUs` values and `rawSamples` come from the simulated phases. Supply only the
warmup's measured median and invocation count. Use one timeline for the availability
of the **complete** measurement and the start of the target. Leave enough time to
compute the estimate. The tool relies on the caller for the timestamps and identity.

The warmup took 1.25 times its simulated time, so this predicts 50 µs and retains the
raw 40 µs. A missing warmup (JSON `null`), a different side or session, the same phase,
a late result, either warmup count below 20 or a zero warmup median preserves the raw
estimate with a reason. The result estimates work per call. Changes in load or in the mix
of callbacks between phases can invalidate the ratio. An earlier loading phase can be
particularly unrepresentative. Record the raw and conditional errors separately.

## Repeated work in one caller

Use `python -I tools/cost-parity/parity.py caller request.json controls.json` for a caller that
makes passes over a variable number of items and sometimes evaluates dependent values.
This optional estimate keeps the work clock unchanged. Calibrate only on a separate earlier
session with the same caller and profile. Use a profile that identifies the machine, build
compatibility, load regime and instrumentation. Choose the calibration before recording the
target. Supply availability and launch times on the same timeline, including the time to
finish processing the controls. The tool relies on the supplied identities and times.

An illustrative request for a before-and-after pair

```json
{"profile":"desktop","caller":"list","session":"next","start":8,"pairs":[[
  {"row":"a1","rawUs":10,"work":"old/3/8","control":{
    "row":"a2","work":"old/3/8","counts":{"passes":2,"calls":8,"evaluations":3}}},
  {"row":"b1","rawUs":7,"work":"new/3/6","control":{
    "row":"b2","work":"new/3/6","counts":{"passes":2,"calls":6,"evaluations":3}}}]]}
```

Take the raw times from a timed simulation. Collect the counts in a separate instrumented
pass over the same inputs. Use distinct source row IDs. Derive each `work` string independently
from the case, phase, side and observable state shared by both passes. A matching string
checks agreement on those fields only. Check workload equivalence before comparing costs.
For example, count passes over a list, calls that enable individual items and evaluations
of a dependent layout. Keep these definitions fixed across all controls and targets.

Example controls with one pair and one triple

```json
{"profile":"desktop","caller":"list","session":"prev","available":7,
 "widths":[[
  {"rawUs":4,"measuredUs":10,"builds":0,"counts":{"passes":2,"calls":2,"evaluations":0}},
  {"rawUs":4,"measuredUs":16,"builds":0,"counts":{"passes":2,"calls":8,"evaluations":0}}]],
 "activity":[[
  {"rawUs":4,"measuredUs":10,"builds":0,"counts":{"passes":2,"calls":2,"evaluations":0}},
  {"rawUs":4,"measuredUs":16,"builds":0,"counts":{"passes":2,"calls":2,"evaluations":4}},
  {"rawUs":4,"measuredUs":20,"builds":0,"counts":{"passes":2,"calls":2,"evaluations":4}}]]}
```

Repeat both contrasts across widths and phases. Exclude object construction from the
controls. Each width pair holds passes fixed and increases calls with evaluations off.
Each activity triple holds passes and calls fixed, first without evaluations, then with
two repetitions of the same evaluation count. Use measured minus simulated microseconds.
The median width slope gives the extra time per call. Subtract that term from each width
observation and take the median remaining cost per pass. The mean of the two active
residuals minus the inactive one, divided by evaluations, gives one slope per triple.
Use its median. Each rate has a floor of zero.

The example adds 2 µs per pass, 1 per call and 2 per evaluation, giving 28 and 23 µs.
The estimated change is −5 µs alongside the raw −3 µs. A missing count pass (`control`
set to JSON `null`), duplicate row IDs, mismatched work or zero passes and calls on
either side preserve both raw times and their difference. JSON `null` in the controls
file, either empty calibration series, a different profile or caller, a shared session
or late results preserve all raw times. Inspect each pair's fallback reason.

Use the change as a diagnostic. Width changes can also change the work per item, and other work
can coincide with a pass. These rates are specific to the measured caller. An improvement
in absolute times can still make a change estimate worse or reverse its sign.

## Use the first count pass

Use `python -I tools/cost-parity/parity.py count-pass target.json counts.json`
when a benchmark runs an instrumented version of the original operation
before timing either revision. This estimates both times from the elapsed
time of that one counting pass. It leaves the engine's work clock unchanged.

The target contains the simulated microseconds for each pair. The case key
identifies an ordered revision pair, operation and phase. Include optional
`fallbackUs` only for estimates you already have before the request.

```json
{"session":"run-2","profile":"desktop","size":32,"start":5,
 "pairs":[{"case":"edit-4/move","synchronous":true,"rawUs":[40,30],"fallbackUs":[32,24]}]}
```

In the control, use only completed counts from the original revision.
Record when the last input reached the caller. Use positive integer clock
ticks or witnessed positions in the same ordered event stream. Require
`available` strictly before `start`. Equal ticks alone cannot prove order.
For a pass covering several phases, freeze all forecasts together before
entering the timed block.

```json
{"session":"run-2","profile":"desktop","size":32,"available":4,
 "counts":[{"case":"edit-4/move","beforeUs":20}]}
```

Here 20 divided by 40 gives a scale of 0.5. The estimated times are 20 and
15 µs, a change of −5 µs. A ratio outside [0.25, 4], including zero, uses
`fallbackUs` if supplied. Otherwise it keeps the original pair. Late,
missing or mismatched controls, a null control, waits and zero simulated
times also keep the original pair. Negative, nonfinite or malformed
inputs are errors. Use the shortest round-trip decimal spelling of each
double. A `beforeUs` count can also use the client's `%.17g` format.
Pass the same workload, width, machine profile and session. Check what
the count pass measures before relying on its duration. It can include
instrumentation or run different work. Do not feed either timed result
or the second revision's count back into the forecast.

Across six desktop client runs, 714 pairs were synchronous. Without an
optional fallback, the following estimates were within 5% of the client.

| Estimate | Times / 1,428 | Changes / 714 | All three / 714 |
|---|---:|---:|---:|
| Simulated | 18 | 12 | 0 |
| Count pass | 364 | 65 | 11 |
| Earlier measurements of the same case | 271 | 64 | 22 |

Scaling both times preserves the simulated direction, even when it is
wrong. Reuse had more correct directions here, 555 versus 538. Prefer
that baseline when the complete pair matters and comparable runs exist.
An independent fallback can change direction. The client trial supplied
forecasts from other workloads for the 21 ratios outside the range and
kept six waits. With those choices, 378 of 1,440 times, 71 of 720 changes
and 15 of 720 complete pairs matched. The default row above replays the
same inputs without those fallback forecasts. The client released each
forecast internally. Check the deadline separately in another process.

## Estimating a repeat from both execution orders

Use `python -I tools/cost-parity/parity.py repeat target.json earlier.json` only for
repeatable work in the same live client. This is a separate estimate. The two
earlier runs cost real time and the first run still needs the work clock.

`target.json` supplies the simulated values, without any current observation.

```json
{"session":"one","profile":"desktop","workload":"layout-32","start":5,
 "pairs":[{"case":"layout","rawUs":[12,4],"synchronous":true}]}
```

`earlier.json` lists completed trials in chronological order. A is the before
revision and B the after revision. Always store durations as [before, after]
in microseconds, even for BA. Set `matched` only when both sides completed the
expected work with the same controls. The caller must verify this, including
the scene, sizes, initial state and revisions. Use a distinct workload name
for every configuration. Set `synchronous` to false for work that includes
a wait. Keep a zero reading as zero.

```json
[
 {"session":"one","profile":"desktop","workload":"layout-32","order":"AB",
  "start":1,"available":2,
  "pairs":[{"case":"layout","measuredUs":[10,7],"matched":true}]},
 {"session":"one","profile":"desktop","workload":"layout-32","order":"BA",
  "start":3,"available":4,
  "pairs":[{"case":"layout","measuredUs":[9,60],"matched":true}]}
]
```

Use positive integer positions on one event sequence. The first run must
finish and its results become available before the second starts. Both
results must be available before the target starts. Include collection
and delivery time in `available` for a live forecast. Ordering by itself
cannot guarantee that a tool has time to issue the estimate. A missing
trial, different context, late reading, wait or unmatched case leaves the
native estimate in place. Pass an empty array when neither run is available.

The median of the two previous readings and the native value bounds each
forecast between the previous readings. The example gives [10,7] and a
change of −3 µs. Always compute the change from those two estimates. This
can change the predicted direction. Keep both forecasts when comparing
individual observations with `replay`.

This is experimental. On a separate desktop test with 2,280 repeated pairs,
both durations and the signed change matched within 5% on 146 pairs, up from
29. That gained 128 complete hits and lost 11. Of 4,560 individual durations,
1,410 matched, up from 463. The two order schedules differed. One lost 13
correct directions and the other increased mean absolute change error by
15 µs. In the development run the two earlier passes occupied about 134
seconds across 236 units. Those were retrospective comparisons using recorded
command positions. They do not measure live prediction latency or improve
first-run estimates.

## Rehearse a smaller workload

Use `python -I tools/cost-parity/parity.py rehearse target.json smaller.json` when you can
measure a smaller version of the same operation before predicting a larger one. Both
measurements must share a client session, machine profile and ordered pair of revisions.
This optional forecast leaves the work clock unchanged.

The target file holds only inputs available before the larger operation starts.

```json
{
  "session":"run-17", "profile":"desktop", "size":32, "start":13,
  "pairs":[{"case":"edit-4/move", "synchronous":true, "rawUs":[40,30]}]
}
```

The smaller file includes the observed times and two checks, one for each side.

```json
{
  "session":"run-17", "profile":"desktop", "size":8, "available":12,
  "pairs":[{"case":"edit-4/move", "synchronous":true, "rawUs":[10,5],
            "measuredUs":[16,14], "expected":[[8,1],[8,0]], "recorded":[[8,1],[8,0]]}]
}
```

Give each real session a unique ID. Use positive integer event positions on one session
timeline for `available` (when the result was ready) and `start` (the first target event).
Use the same unit of work for both positive integer sizes. Identify each case by the
ordered revisions, operation, phase and metric. Include each case once per file. Keep
the same ordering within every before-and-after pair. Use microseconds throughout.

Supply a nonempty vector of work counts and control readings per side. Compare the
simulated values for the smaller work (`expected`) with the corresponding measurements
(`recorded`), in the same order. Include checks from both the separate count pass and
the timed pass. Mark `synchronous` false for waits or frame crossings. Choose the smaller
run before observing the larger one. The tool checks the supplied identities and event
order. It cannot verify how you collected the data.

If you collect controls twice, check that the count and timed passes agree for each
side, in the simulation at both sizes and in the smaller measurement. Equal simulation
and measurement vectors can hide the same inconsistency in both. To check for this,
include `"controlPasses":[[1,0],[1,0]]` in each applicable pair. The first vector holds
the count pass and the second holds the timed pass. In each vector list both sides
in order, including both simulated and measured controls for the smaller pair.
Only include controls expected to stay constant between passes. When this field is
absent you must check agreement yourself and withhold any inconsistent rehearsal.

The example divides 30 measured microseconds by 15 estimated microseconds. The factor
of two gives `forecastUs` of [80,60] and a change of −20 µs. A shared factor preserves
the direction of the estimate. It can miss when setup costs or execution paths change
with size. Record the forecast before starting the target and use `replay` to check it
afterwards. Retain the raw timings as the reference.

A long pause in the smaller run can make the forecast much too high. The tool uses
the ratio only from 0.25 through 4 inclusive. Outside that range it returns the raw
pair. This guard limits extrapolation and can also reject real differences in speed.
In eight busy sessions the guard prevented two large errors. It also lost three
matches within 5% compared with unrestricted scaling. On earlier lower-load samples,
scaling sometimes matched fewer changes than the original estimates. Keep scores
separate by load and include the cost of the smaller run in any speed comparison.

A null smaller file (JSON `null`), a missing case, a different session or profile, a late
or oversized rehearsal, waits, unequal checks or zero times leave the estimate unchanged.
The `fallback` field explains why. Malformed files, negative times and duplicate cases
are errors. This command reproduces the client’s double-precision arithmetic. Use times
that round-trip through a double. It rejects inputs that would lose digits and results
outside the finite range. If rounding would turn a real change into zero, the forecast
falls back to the original pair.

## Replay paired timings

Run `python -I tools/cost-parity/parity.py replay estimates.json recordings.json --by-case`
to check a price change on saved observations. This only reads numbers. Each file holds
a JSON array. Use the same nonempty string identifiers in both files. A case describes one
workload, size, phase and machine profile. Give each repeat a distinct sample identifier.
Keep the raw estimate as the reference when testing a calibration.

An estimates file with two repeats

```json
[
  {"case":"open","sample":"a","reference":[10,10],"trial":[10,10.1]},
  {"case":"open","sample":"b","reference":[10,18],"trial":[10,20.5]}
]
```

The matching recordings file

```json
[
  {"case":"open","sample":"a","observed":[10,10]},
  {"case":"open","sample":"b","observed":[10,20]}
]
```

Times are [before, after] in microseconds. Use nonnegative JSON numbers within the finite
range of a double. The tool joins by case and sample and rejects duplicate fields, duplicate
samples and unmatched entries. Check the build, controls and operation counts before
exporting. A replay cannot establish when the predictions were made.

The report scores each time and the signed change (after minus before) within 5% of the
observed magnitude. It uses the exact decimal values in the files, including both endpoints
of the 5% range. A zero needs an exact zero. A complete sample passes all three tests.
Here the trial gains one complete match and loses one. Direction is scored separately.
Mean absolute errors use every sample, including misses. With `--by-case`, the lowest
complete match rate comes first.

An incompatible case has no single pair of times that can fit every repeat, even if the
two time ranges overlap separately. The feasible changes must also overlap the range of
differences between the feasible times. This diagnostic assumes the same prediction across
repeats. All observations still count. A case with one sample has no compatibility result.

## Reading comparison tables

`compare` prints `r-engine` commit/device and client version/place, then per-row times (`ns`, or `bytes` for `mem` rows), `r-engine / engine` ratio, and cross-session spread. Summaries break down fit rows, held-out rows, and all rows (median/mean/worst absolute error, share within 25% and 50%, and median error per family). Each result's `meta` records the engine version, signal behavior, localization tables, compiler settings and spatial query hit counts it ran with. Nothing compares them: check that both sides' agree before you read a ratio.
