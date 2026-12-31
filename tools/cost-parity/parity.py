"""The parity bench: what a workload costs in r-engine's work clock against what it costs in the real engine.

    python -I tools/cost-parity/parity.py r-engine [--r-engine target/release/r-engine.exe] [--families a,b] [--device phone] [--out r-engine.json]
    python -I tools/cost-parity/parity.py job [--families a,b] > job.luau        the engine side's job text, to run in a client
    python -I tools/cost-parity/parity.py compare r-engine.json engine.json [engine2.json ...] [--family x] [--all]
    python -I tools/cost-parity/parity.py forecast request.json history.json
    python -I tools/cost-parity/parity.py schedule request.json warmup.json
    python -I tools/cost-parity/parity.py caller request.json controls.json
    python -I tools/cost-parity/parity.py replay estimates.json recordings.json [--by-case]
    python -I tools/cost-parity/parity.py rehearse target.json smaller.json
    python -I tools/cost-parity/parity.py count-pass target.json counts.json
    python -I tools/cost-parity/parity.py repeat target.json earlier.json
    python -I tools/cost-parity/parity.py --selftest

Corpus.luau holds the workloads (engine calls by family, GC and memory) and Language.luau the language-level ones, which
run twice: interpreted and as a `--!native` module. One job text runs on both sides: it makes the three ModuleScripts
from their sources, requires them and returns every workload's rounds. In the engine os.clock is the real time; in r-engine
it is the work clock (src/cost.rs), so a row's ratio r-engine / engine is how far r-engine's price of that workload is off.
With --inline a regular client script can run the interpreted corpus directly. Otherwise the engine side is any client
that can set ModuleScript.Source (a plugin-level command bar in a playtest client, or a job at identity 4) and returns
the job's value as JSON; `compare` takes one or more such files (several engine runs give
the noise: each row's spread between runs is printed beside its error).

A third of the workloads, chosen by a hash of their names, is held out: `compare` reports it apart, and a price fitted
on these rows (src/cost.rs) must be fitted on the other two thirds only (`--fit-rows` lists them).
Standard library only.
"""
import argparse
import hashlib
import json
import math
import os
import statistics
import subprocess
import sys
import tempfile
import time
from decimal import Decimal, InvalidOperation
from fractions import Fraction
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FAMILIES = ["loop", "read", "write", "method", "find", "attr", "create", "clone", "parent", "destroy", "signal", "task", "tween",
            "datatype", "lib", "libsize", "json", "gc", "mem", "lang", "native", "error"]


def held_out(name):
    """A third of the workloads, by a hash of the name: never used to set a price."""
    return int(hashlib.sha1(name.encode()).hexdigest(), 16) % 3 == 0


def long_string(text):
    """`text` as a Luau long string whose level no line of it closes."""
    level = 1
    while ("]" + "=" * level + "]") in text:
        level += 1
    return "[" + "=" * level + "[\n" + text + "]" + "=" * level + "]"


def job_text(families, rounds=9, printer="print", *, inline=False):
    """Run the same workload sources on both sides, either inline or as separately compiled modules."""
    corpus = (HERE / "Corpus.luau").read_text(encoding="utf-8")
    language = (HERE / "Language.luau").read_text(encoding="utf-8")
    family_list = "{" + ", ".join(f'"{f}"' for f in families) + "}"
    run = f"local Result = Corpus.Run({{ Families = {family_list}, Rounds = {rounds}, Language = Language, Print = {printer} }})"
    if inline:
        if "native" in families:
            raise ValueError("the inline job cannot compile a separate native module")
        # A regular client cannot assign Source. Keep each module's locals in its own function.
        return f"""local function loadCorpus()
{corpus}
end
local function loadLanguage()
{language}
end
local Corpus = loadCorpus()
local Language = {{ interp = loadLanguage() }}
task.wait()
{run}
Corpus.Cleanup()
Result.meta.inline = true
return Result
"""
    return f"""local Sources = {{ Corpus = {long_string(corpus)}, Language = {long_string(language)} }}
local Folder = Instance.new("Folder")
Folder.Name = "ParityBench"
Folder.Parent = game:GetService("ReplicatedStorage")
local function Module(Name, Source)
	local M = Instance.new("ModuleScript")
	M.Name = Name
	M.Source = Source
	M.Parent = Folder
	return M
end
local Corpus = require(Module("Corpus", Sources.Corpus))
local Language = {{ interp = require(Module("Language", Sources.Language)), native = require(Module("LanguageNative", "--!native\\n" .. Sources.Language)),
	unsafe = require(Module("LanguageUnsafe", "local _ = getfenv()\\n" .. Sources.Language)) }}
task.wait()
{run}
-- (a client runs each group of families as a job of one session: each job takes its scene out again)
Corpus.Cleanup()
Folder:Destroy()
return Result
"""


def r_engine_harness(families, rounds, *, inline=False):
    """The job as an r-engine harness: it prints the result as one line and ends the run (`@done`)."""
    body = job_text(families, rounds, inline=inline)
    body = body.replace("\nreturn Result\n", '\nprint("PARITY-RESULT " .. game:GetService("HttpService"):JSONEncode(Result))\nprint("@done")\n')
    return "return function(Context)\n" + body + "end\n"


def git_head(path):
    try:
        out = subprocess.run(["git", "-C", str(path), "rev-parse", "--short", "HEAD"], capture_output=True, text=True, timeout=30)
        dirty = subprocess.run(["git", "-C", str(path), "status", "--porcelain", "--untracked-files=no"], capture_output=True, text=True, timeout=30)
        return out.stdout.strip() + ("-dirty" if dirty.stdout.strip() else "")
    except OSError:
        return None


def selected_families(args):
    if args.families:
        families = args.families.split(",")
        if args.inline and "native" in families:
            sys.exit("parity: --inline only supports interpreted workloads")
        return families
    return [f for f in FAMILIES if not (args.inline and f == "native")]


def run_r_engine(args):
    r_engine = Path(args.r_engine or ROOT / "target" / "release" / ("r-engine.exe" if os.name == "nt" else "r-engine"))
    families = selected_families(args)
    with tempfile.TemporaryDirectory(prefix="parity-") as folder:
        harness = Path(folder) / "Parity.luau"
        harness.write_text(r_engine_harness(families, args.rounds, inline=args.inline), encoding="utf-8")
        empty = Path(folder) / "roots"
        empty.mkdir()
        env = dict(os.environ)
        env["R_ENGINE_WORK_COUNTERS"] = "1"  # each row also gets the VM's counts of one round (fit.py)
        if args.device:
            env["R_ENGINE_DEVICE"] = args.device
        # Only the module job needs permission to write Source.
        platform = args.platform or ("Windows" if args.inline else "Android")
        command = [str(r_engine), "run", "--harness", str(harness), "--roots", str(empty), "--seconds", "3600", "--identity", "2" if args.inline else "4",
                   # (the kept reference sessions ran `--!native` code natively, as a server and an Android client do)
                   "--client-profile", json.dumps({"device": {"platform": platform}})]
        started = time.time()
        done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", env=env)
    try:
        summary = json.loads(done.stdout)
    except ValueError:
        summary = None
    # (a run whose status is "error" exits 1 with its summary: its output says what failed)
    ended = done.returncode == 0 or (done.returncode == 1 and isinstance(summary, dict) and summary.get("status") == "error")
    if not ended or not isinstance(summary, dict):
        sys.exit(f"parity: r-engine exited {done.returncode}\n{done.stderr[-3000:]}")
    result = None
    for line in summary.get("output", []):
        message = line.get("message", "")
        if message.startswith("PARITY-RESULT "):
            result = json.loads(message[len("PARITY-RESULT "):])
        elif line.get("kind") in ("error", "warning") or message.startswith("ERROR"):
            print("r-engine:", message[:400], file=sys.stderr)
    if result is None:
        sys.exit("parity: the r-engine run printed no result\n" + done.stdout[-3000:])
    result["side"] = "r-engine"
    result["r_engine"] = {"exe": str(r_engine), "commit": git_head(ROOT), "device": args.device or "desktop", "hostSeconds": round(time.time() - started, 2)}
    return result




def by_name(result):
    return {row["name"]: row for row in result["rows"] if "median" in row}


def value(row):
    """A row's figure: the median round (as the corpus sets `value`)."""
    return row.get("value", row["median"])


def compare(r_engine, engines, family=None, fastest=False):
    """Rows of (name, r-engine value, engine value, ratio, spread of the engine runs, held out). The engine's value is the median of its
    runs, or with `fastest` their least: whatever else runs on the machine only ever slows a client's session (two sessions on a
    loaded PC read most rows 1.3-1.9x apart, nearly all of it one session slower throughout)."""
    r_engine_rows = by_name(r_engine)
    engine_rows = [by_name(e) for e in engines]
    out = []
    for name, row in r_engine_rows.items():
        if family and row["family"] != family:
            continue
        seen = [value(e[name]) for e in engine_rows if name in e]
        if not seen:
            continue
        engine_value = min(seen) if fastest else statistics.median(seen)
        spread = (max(seen) - min(seen)) / engine_value if len(seen) > 1 and engine_value else None
        ratio = value(row) / engine_value if engine_value else None
        out.append({"name": name, "family": row["family"], "unit": row.get("unit", "ns"), "r_engine": value(row), "engine": engine_value,
                    "ratio": ratio, "spread": spread, "heldOut": held_out(name), "work": row.get("work")})
    return out


def error_stats(rows):
    errors = [abs(r["ratio"] - 1) * 100 for r in rows if r["ratio"] is not None]
    if not errors:
        return None
    worst = max(rows, key=lambda r: abs(r["ratio"] - 1) if r["ratio"] is not None else -1)
    return {"n": len(errors), "median": statistics.median(errors), "mean": statistics.fmean(errors), "worst": max(errors), "worstName": worst["name"],
            "within25": sum(e <= 25 for e in errors), "within50": sum(e <= 50 for e in errors)}


def print_table(rows, r_engine, engines, show_all):
    print(f"r-engine {r_engine.get('r_engine', {}).get('commit')} ({r_engine.get('r_engine', {}).get('device', 'desktop')}) against "
          + ", ".join(f"engine {e.get('engine', {}).get('version') or e.get('meta', {}).get('version')} ({e.get('engine', {}).get('place', '?')})" for e in engines))
    print(f"{'workload':52s} {'unit':5s} {'engine':>10s} {'r-engine':>10s} {'r-engine/eng':>8s} {'noise':>6s}")
    for r in sorted(rows, key=lambda r: (r["family"], r["name"])):
        if not show_all and r["ratio"] is not None and abs(r["ratio"] - 1) < 0.25:
            continue
        noise = f"{r['spread'] * 100:5.0f}%" if r["spread"] is not None else "     -"
        mark = " (held out)" if r["heldOut"] else ""
        print(f"{r['name']:52s} {r['unit'][:5]:5s} {r['engine']:10.1f} {r['r_engine']:10.1f} {r['ratio']:8.2f} {noise}{mark}")
    for label, subset in (("fit rows", [r for r in rows if not r["heldOut"]]), ("held out", [r for r in rows if r["heldOut"]]), ("all", rows)):
        stats = error_stats(subset)
        if stats:
            print(f"{label:9s} n={stats['n']:3d}  |error| median {stats['median']:6.1f} %  mean {stats['mean']:6.1f} %  worst {stats['worst']:7.1f} % ({stats['worstName']})"
                  f"  within 25 %: {stats['within25']}, within 50 %: {stats['within50']}")
    families = sorted({r["family"] for r in rows})
    print("by family (median |error| %, n):", ", ".join(f"{f} {error_stats([r for r in rows if r['family'] == f])['median']:.0f} ({len([r for r in rows if r['family'] == f])})" for f in families))


def load(path):
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    return data if isinstance(data, list) else [data]


def number(x):
    if type(x) not in (int, float) or not math.isfinite(x) or x < 0:
        raise ValueError(f"expected a finite nonnegative number, got {x!r}")
    return x


def label(x):
    if not isinstance(x, str) or not x.strip():
        raise ValueError("expected a nonempty identifier")
    return x


def schedule(request, warmup):
    """Estimate median scheduler time per invocation from one preselected earlier phase."""
    if not isinstance(request, dict) or set(request) != {"session", "side", "phase", "start", "rawUs"}:
        raise ValueError("expected only session, side, phase, start and rawUs")
    session, phase = label(request["session"]), label(request["phase"])
    side, start, raw = request["side"], number(request["start"]), number(request["rawUs"])
    if side not in ("client", "server"):
        raise ValueError("expected client or server")

    def result(reason, scale=1, source=None):
        return dict(**request, forecastUs=number(raw * scale), factor=scale, warmup=source, fallback=reason)

    if warmup is None:
        return result("no warmup")
    if not isinstance(warmup, dict):
        raise ValueError("expected a warmup object or null")
    if label(warmup["session"]) != session or label(warmup["side"]) != side:
        return result("different session or side")
    if label(warmup["phase"]) == phase or number(warmup["available"]) >= start:
        return result("need a different phase completed before the target")
    for key in ("samples", "rawSamples"):
        if type(warmup[key]) is not int or warmup[key] < 0:
            raise ValueError(f"expected a nonnegative integer for {key}")
        if warmup[key] < 20:
            return result("fewer than 20 warmup calls")
    observed, modeled = number(warmup["measuredUs"]), number(warmup["rawUs"])
    if not observed or not modeled:
        return result("zero warmup time")
    factor = number(observed / modeled)
    if not factor or (raw and not raw * factor):
        raise ValueError("warmup estimate underflow")
    return result(None, factor, warmup["phase"])


def caller_counts(counts):
    if not isinstance(counts, dict) or set(counts) != {"passes", "calls", "evaluations"}:
        raise ValueError("expected passes, calls and evaluations")
    if any(type(x) is not int or x < 0 for x in counts.values()):
        raise ValueError("counts must be nonnegative integers")
    return counts["passes"], counts["calls"], counts["evaluations"]


def caller_rates(widths, activity):
    """Estimate residual costs per pass, repeated call and evaluation within one caller."""
    def control(row):
        if not isinstance(row, dict) or set(row) != {"rawUs", "measuredUs", "counts", "builds"}:
            raise ValueError("expected rawUs, measuredUs, counts and builds on controls")
        raw, measured = number(row["rawUs"]), number(row["measuredUs"])
        if not raw or not measured or type(row["builds"]) is not int or row["builds"] != 0:
            raise ValueError("controls require positive timings and no object builds")
        return (*caller_counts(row["counts"]), measured - raw)

    calls, static, evaluations = [], [], []
    for pair in widths:
        if not isinstance(pair, list) or len(pair) != 2:
            raise ValueError("expected narrow and wide controls")
        p, a, e, left = control(pair[0])
        q, b, f, right = control(pair[1])
        if not p or p != q or b <= a or e or f:
            raise ValueError("width controls require equal positive passes, increasing calls and no evaluations")
        calls.append((right - left) / (b - a))
        static.extend(((p, a, left), (q, b, right)))
    for group in activity:
        if not isinstance(group, list) or len(group) != 3:
            raise ValueError("expected inactive, active and repeat controls")
        p, a, e, off = control(group[0])
        q, b, f, on = control(group[1])
        r, c, g, repeat = control(group[2])
        if not p or not (p == q == r and a == b == c and e == 0 and f == g > 0):
            raise ValueError("activity controls require matched passes and calls, then equal positive evaluations")
        evaluations.append(((on + repeat) * 0.5 - off) / f)

    def rate(values):
        return number(max(statistics.median(values), 0))

    call = rate(calls)
    per_pass = rate([(residual - n * call) / p for p, n, residual in static])
    return dict(passes=per_pass, calls=call, evaluations=rate(evaluations))


def caller(request, controls):
    """Apply a prior calibration to the raw times of one caller. Keep the original estimates."""
    identity = {"profile", "caller", "session"}
    if not isinstance(request, dict) or set(request) != identity | {"start", "pairs"}:
        raise ValueError("expected profile, caller, session, start and pairs")
    for key in identity:
        label(request[key])
    start = number(request["start"])
    if not isinstance(request["pairs"], list) or not request["pairs"]:
        raise ValueError("expected a nonempty list of interval pairs")
    rates, reason = None, "missing controls"
    if controls is not None:
        if not isinstance(controls, dict) or set(controls) != identity | {"available", "widths", "activity"}:
            raise ValueError("expected profile, caller, session, available, widths and activity")
        for key in identity:
            label(controls[key])
        widths, activity = controls["widths"], controls["activity"]
        if not isinstance(widths, list) or not isinstance(activity, list):
            raise ValueError("control groups must be lists")
        if controls["profile"] != request["profile"] or controls["caller"] != request["caller"]:
            reason = "unrelated controls"
        elif controls["session"] == request["session"] or number(controls["available"]) >= start:
            reason = "controls must come from a different session and be available before launch"
        elif widths and activity:
            rates, reason = caller_rates(widths, activity), None
    # Counts from the timed pass can be zero even when the caller did work.
    # Require the same workload in a separate instrumented pass for both sides.
    def interval(row):
        if not isinstance(row, dict) or set(row) != {"rawUs", "row", "work", "control"}:
            raise ValueError("expected only rawUs, row, work and control on target intervals")
        raw, timed, work = number(row["rawUs"]), label(row["row"]), label(row["work"])
        witness = row["control"]
        if witness is None:
            return raw, None
        if not isinstance(witness, dict) or set(witness) != {"row", "work", "counts"}:
            raise ValueError("expected row, work and counts from a separate count pass")
        counts = caller_counts(witness["counts"])
        if label(witness["row"]) == timed or label(witness["work"]) != work or not any(counts[:2]):
            return raw, None
        return raw, counts

    estimates = []
    for pair in request["pairs"]:
        if not isinstance(pair, list) or len(pair) != 2:
            raise ValueError("expected before and after intervals")
        values = [interval(row) for row in pair]
        fallback = reason
        if any(counts is None for _, counts in values):
            fallback = "missing or unmatched count pass"
        elif len({entry["row"] for row in pair for entry in (row, row["control"])}) != 4:
            fallback = "repeated row"
        raw = [v for v, _ in values]
        estimate = raw.copy()
        if not fallback:
            for i, (v, (passes, calls, evaluations)) in enumerate(values):
                work = passes * rates["passes"] + calls * rates["calls"]
                estimate[i] = number(v + work + evaluations * rates["evaluations"])
        estimates.append(dict(rawUs=raw, forecastUs=estimate, rawChangeUs=raw[1] - raw[0],
                              forecastChangeUs=estimate[1] - estimate[0], fallback=fallback))
    return dict(**{k: request[k] for k in ("profile", "caller", "session", "start")}, ratesUs=rates,
                source=controls["session"] if rates else None, fallback=reason, pairs=estimates)


def forecast(request, history):
    """Estimate paired elapsed times under sustained CPU load. See README for the receipt format.

    Only earlier, independent recordings supply measurements. Weight each change once, even
    when it has many more sample sizes or repetitions than the others. Never scale a wait.
    """
    def pairs(run, measured):
        names = set()
        for row in run["pairs"]:
            name = label(row["name"])
            if name in names or type(row["sameStep"]) is not bool:
                raise ValueError(f"{name}: duplicate pair or invalid sameStep")
            names.add(name)
            for key in ("before", "after"):
                number(row[key])
            if measured:
                number(row["measuredBefore"])
                number(row["measuredAfter"])
            elif "measuredBefore" in row or "measuredAfter" in row:
                raise ValueError("the forecast request must omit observations")
            yield label(row["change"]), row
        if not names:
            raise ValueError("empty comparison")

    start = number(request["start"])
    lead = number(request.get("leadSeconds", 0))
    family, profile = label(request["family"]), label(request["profile"])
    targets = list(pairs(request, False))
    excluded = {change for change, _ in targets}
    earlier = []
    for index, run in enumerate(history):
        available = number(run["available"])
        if available >= start - lead or label(run["profile"]) != profile or label(run["family"]) == family:
            continue
        if number(run["cpu"]) > 100:
            raise ValueError("CPU load must be a percentage")
        samples = list(pairs(run, True))
        if not any(change in excluded for change, _ in samples):
            earlier.append((available, run["cpu"], index, samples))
    earlier.sort(key=lambda t: t[0])

    # Studio 0.751 paired desktop runs. These are calibration limits for this optional
    # forecast, not load measurements made by the emulator or a change to the work clock.
    age = start - earlier[-1][0] if earlier else None
    reason = None
    ratios = {}
    donors = []
    if not earlier:
        reason = "no earlier independent recording"
    elif len(earlier) > 1 and earlier[-1][0] == earlier[-2][0]:
        reason = "ambiguous last recording"
    elif age > 120:
        reason = "last load reading older than 120 seconds"
    elif earlier[-1][1] < 47:
        reason = "last load reading below 47 percent"
    else:
        for _, cpu, index, samples in earlier:
            if cpu < 47:
                continue
            used = False
            for change, row in samples:
                a, b = row["before"], row["after"]
                u, v = row["measuredBefore"], row["measuredAfter"]
                if row["sameStep"] and min(a, b, u, v) > 0:
                    ratios.setdefault(change, []).append((math.log(u) - math.log(a) + math.log(v) - math.log(b)) / 2)
                    used = True
            if used:
                donors.append(index)
        if not ratios:
            reason = "no positive same-step comparisons"

    factor = 1.0
    if ratios:
        typical = statistics.median(statistics.median(xs) for xs in ratios.values())
        factor = max(1/3, min(3.0, math.exp(min(math.log(3), typical))))
    output = []
    for change, row in targets:
        scale = factor if row["sameStep"] else 1.0
        a, b = row["before"], row["after"]
        before, after = number(scale * a), number(scale * b)
        output.append(dict(name=row["name"], change=change, factor=scale,
                           rawBefore=a, rawAfter=b, rawChange=b-a,
                           before=before, after=after, difference=after-before))
    last = earlier[-1] if earlier and (len(earlier) == 1 or earlier[-2][0] != earlier[-1][0]) else None
    return dict(factor=factor, fallback=reason, ageSeconds=age, leadSeconds=lead,
                lastIndex=last[2] if last else None, lastCpu=last[1] if last else None,
                donorIndices=donors, changes=len(ratios),
                samples=sum(map(len, ratios.values())), pairs=output)


def load_samples(path):
    def unique(items):
        row = dict(items)
        if len(row) != len(items):
            raise ValueError("duplicate field in sample")
        return row

    return json.loads(Path(path).read_text(encoding="utf-8"), parse_float=Decimal, object_pairs_hook=unique)


def duration_us(value, *, client_count=False):
    if type(value) not in (int, float, Decimal) or not math.isfinite(value) or value < 0:
        raise ValueError("expected a finite nonnegative duration in microseconds")
    # Clients also serialize os.clock differences with %.17g. Only accept that
    # alternate spelling for a count reading, never a pair or a rehearsal.
    elapsed = float(value)
    exact = Decimal(str(value))
    if exact != Decimal(str(elapsed)) and not (client_count and exact == Decimal(format(elapsed, ".17g"))):
        raise ValueError("timings must round-trip through a double")
    return elapsed


def paired_us(values):
    if not isinstance(values, list) or len(values) != 2:
        raise ValueError("expected [before, after] times in microseconds")
    return tuple(map(duration_us, values))


def count_pass(target, control):
    """Forecast both revisions before either timed run, using the first revision's count pass."""
    def batch(doc, field, event):
        if not isinstance(doc, dict) or set(doc) != {"session", "profile", "size", event, field}:
            raise ValueError(f"expected session, profile, size, {event} and {field}")
        label(doc["session"])
        label(doc["profile"])
        if any(type(doc[k]) is not int or doc[k] <= 0 for k in ("size", event)):
            raise ValueError(f"size and {event} must be positive integers")
        if not isinstance(doc[field], list) or not doc[field]:
            raise ValueError(f"expected a nonempty list of {field}")
        rows = {}
        for row in doc[field]:
            if not isinstance(row, dict) or "case" not in row:
                raise ValueError(f"expected a case in each {field} entry")
            key = label(row["case"])
            if key in rows:
                raise ValueError(f"duplicate case {key}")
            if field == "counts":
                if set(row) != {"case", "beforeUs"}:
                    raise ValueError("only the before count pass is available")
                rows[key] = duration_us(row["beforeUs"], client_count=True)
            else:
                if set(row) - {"fallbackUs"} != {"case", "rawUs", "synchronous"} or type(row["synchronous"]) is not bool:
                    raise ValueError("expected case, rawUs, synchronous and optional fallbackUs")
                rows[key] = row
        return rows

    targets = batch(target, "pairs", "start")
    counts, reason = {}, "no count pass"
    if control is not None:
        counts = batch(control, "counts", "available")
        if any(target[k] != control[k] for k in ("session", "profile", "size")):
            reason = "different session, profile or size"
        elif control["available"] >= target["start"]:
            reason = "count pass unavailable before the target"
        else:
            reason = None
    result = []
    for key, row in targets.items():
        raw = paired_us(row["rawUs"])
        prior = paired_us(row["fallbackUs"]) if "fallbackUs" in row else raw
        forecast, factor, fallback = raw, None, reason
        if not fallback:
            if not row["synchronous"]:
                fallback = "work includes a wait"
            elif key not in counts:
                fallback = "no matching count pass"
            elif min(raw) <= 0:
                fallback = "nonpositive simulated timing"
            else:
                scale = counts[key] / raw[0]
                if not 0.25 <= scale <= 4:
                    fallback, forecast = "count ratio outside [0.25, 4]", prior
                else:
                    adjusted = tuple(number(x * scale) for x in raw)
                    if min(adjusted) == 0 or (raw[0] != raw[1] and adjusted[0] == adjusted[1]):
                        fallback = "rounding would erase a timing or change"
                    else:
                        forecast, factor = adjusted, scale
        result.append(dict(case=key, factor=factor, rawUs=list(raw), forecastUs=list(forecast), fallback=fallback,
                           rawChangeUs=raw[1] - raw[0], forecastChangeUs=forecast[1] - forecast[0]))
    return dict(session=target["session"], profile=target["profile"], start=target["start"],
                size=target["size"], pairs=result)


def repeat_pairs(target, earlier):
    """Bound each native duration by two earlier runs in opposite execution orders."""
    identity = {"profile", "session", "workload"}

    def validate(doc, keys):
        if not isinstance(doc, dict) or set(doc) != keys:
            raise ValueError("expected " + ", ".join(sorted(keys)))

    def batch(doc, measured):
        times = {"start", "available"} if measured else {"start"}
        fields = {"order"} if measured else set()
        validate(doc, identity | times | fields | {"pairs"})
        for key in identity:
            label(doc[key])
        if any(type(doc[k]) is not int or doc[k] <= 0 for k in times):
            raise ValueError("expected positive integer event positions")
        if not isinstance(doc["pairs"], list) or not doc["pairs"]:
            raise ValueError("expected cases in pairs")
        rows = {}
        for row in doc["pairs"]:
            if not measured:
                validate(row, {"case", "rawUs", "synchronous"})
                flag, values = "synchronous", "rawUs"
            else:
                validate(row, {"case", "measuredUs", "matched"})
                flag, values = "matched", "measuredUs"
            key = label(row["case"])
            if key in rows or type(row[flag]) is not bool:
                raise ValueError(f"{key}: duplicate case or invalid {flag}")
            rows[key] = paired_us(row[values]), row[flag]
        return rows

    targets = batch(target, measured=False)
    reason = "need both earlier orders"
    if not isinstance(earlier, list) or len(earlier) > 2:
        raise ValueError("expected at most two prior runs")
    priors, orders, end = [], set(), 0
    for run in earlier:
        if not isinstance(run, dict) or run.get("order") not in ("AB", "BA") or run["order"] in orders:
            raise ValueError("expected distinct AB and BA runs")
        orders.add(run["order"])
        priors.append(batch(run, measured=True))
        if not end < run["start"] <= run["available"]:
            raise ValueError("expected ordered, non-overlapping earlier runs")
        end = run["available"]
    if len(priors) == 2:
        if any(run[k] != target[k] for run in earlier for k in identity):
            reason = "different profile, session or workload"
        elif end >= target["start"]:
            reason = "earlier readings unavailable before target"
        else:
            reason = None
    result = []
    for key, (raw, synchronous) in targets.items():
        fallback, forecast = reason, raw
        if not fallback:
            if not synchronous:
                fallback = "work includes a wait"
            elif any(key not in p or not p[key][1] for p in priors):
                fallback = "missing case or unmatched work"
            else:
                times = (p[key][0] for p in priors)
                forecast = tuple(statistics.median(arm) for arm in zip(raw, *times))
        result.append(dict(case=key, rawUs=list(raw), forecastUs=list(forecast), fallback=fallback,
                           rawChangeUs=raw[1] - raw[0], forecastChangeUs=forecast[1] - forecast[0]))
    return dict(session=target["session"], profile=target["profile"], workload=target["workload"],
                start=target["start"], pairs=result)


def rehearse(target, smaller):
    """Scale both sides of a synchronous estimate from one earlier, smaller run."""
    def vector(v):
        if not isinstance(v, list) or not v:
            raise ValueError("expected a nonempty array of measurements")
        for x in v:
            if type(x) not in (int, float, Decimal) or not math.isfinite(x) or (x and not float(x)):
                raise ValueError("expected finite measurements")
        return v

    def batch(doc, event):
        source = event == "available"
        if not isinstance(doc, dict) or set(doc) != {"session", "profile", event, "size", "pairs"}:
            raise ValueError(f"expected session, profile, {event}, size and pairs")
        label(doc["session"])
        label(doc["profile"])
        if any(type(doc[k]) is not int or doc[k] <= 0 for k in (event, "size")):
            raise ValueError(f"{event} and size must be positive integers")
        if not isinstance(doc["pairs"], list) or not doc["pairs"]:
            raise ValueError("expected a nonempty list of paired estimates")
        fields = {"case", "rawUs", "synchronous"}
        if source:
            fields.update(("measuredUs", "expected", "recorded"))
        rows = {}
        for row in doc["pairs"]:
            if not isinstance(row, dict) or set(row) - {"controlPasses"} != fields or type(row["synchronous"]) is not bool:
                raise ValueError("expected " + ", ".join(sorted(fields)) + " with a boolean synchronous flag")
            key = label(row["case"])
            if key in rows:
                raise ValueError(f"duplicate case {key}")
            paired_us(row["rawUs"])
            if "controlPasses" in row:
                passes = row["controlPasses"]
                if not isinstance(passes, list) or len(passes) != 2:
                    raise ValueError("expected count and timed control vectors")
                for values in passes:
                    vector(values)
            if source:
                paired_us(row["measuredUs"])
                for k in ("expected", "recorded"):
                    if not isinstance(row[k], list) or len(row[k]) != 2:
                        raise ValueError("expected one measurement vector for each side")
                    for side in row[k]:
                        vector(side)
            rows[key] = row
        return rows

    targets = batch(target, "start")
    donors, reason = {}, "no rehearsal"
    if smaller is not None:
        donors = batch(smaller, "available")
        if any(target[k] != smaller[k] for k in ("session", "profile")):
            reason = "different session or profile"
        elif smaller["available"] >= target["start"]:
            reason = "rehearsal unavailable before the target"
        elif smaller["size"] >= target["size"]:
            reason = "rehearsal must be smaller"
        else:
            reason = None

    result = []
    for key, row in targets.items():
        raw = paired_us(row["rawUs"])
        donor = donors.get(key)
        factor, fallback = 1.0, reason
        if not fallback:
            if donor is None:
                fallback = "no matching case"
            elif not row["synchronous"] or not donor["synchronous"]:
                fallback = "work includes a wait"
            elif any(r["controlPasses"][0] != r["controlPasses"][1] for r in (row, donor) if "controlPasses" in r):
                fallback = "count and timed controls differ"
            elif donor["expected"] != donor["recorded"]:
                fallback = "work or controls differ"
            else:
                estimate, observed = paired_us(donor["rawUs"]), paired_us(donor["measuredUs"])
                if min(*raw, *estimate, *observed) <= 0:
                    fallback = "nonpositive timing"
                else:
                    factor = number(number(sum(observed)) / number(sum(estimate)))
                    if not factor:
                        raise ValueError("rehearsal ratio underflow")
                    # A pause in a small run can dwarf the work being timed.
                    if not 0.25 <= factor <= 4:
                        fallback, factor = "rehearsal ratio outside [0.25, 4]", 1.0
        forecast = [number(t * factor) for t in raw]
        if not fallback and not min(forecast):
            raise ValueError("forecast underflow")
        if raw[0] != raw[1] and forecast[0] == forecast[1]:
            fallback = "rounding would erase the change"
            forecast, factor = list(raw), 1.0
        result.append(dict(case=key, factor=factor, rawUs=list(raw), forecastUs=forecast, fallback=fallback,
                           rawChangeUs=raw[1] - raw[0], forecastChangeUs=forecast[1] - forecast[0]))
    return dict(session=target["session"], profile=target["profile"], start=target["start"],
                size=target["size"], pairs=result)


def replay(estimates, recordings, details=False):
    """Compare two saved predictions on exactly the same observations, including signed changes."""
    def duration(x):
        # Keep the written decimal through subtraction and both inclusive threshold tests.
        if type(x) not in (int, float, Decimal) or not math.isfinite(x) or x < 0 or (x and not float(x)):
            raise ValueError(f"expected a finite nonnegative duration, got {x!r}")
        return Fraction(str(x)) if type(x) is float else Fraction(x)

    def triple(arms):
        if not isinstance(arms, list) or len(arms) != 2:
            raise ValueError("expected [before, after] in microseconds")
        a, b = map(duration, arms)
        return a, b, b - a

    def index(rows, columns):
        if not isinstance(rows, list) or not rows:
            raise ValueError("expected a nonempty list of samples")
        result = {}
        for row in rows:
            if not isinstance(row, dict) or set(row) != {"case", "sample", *columns}:
                raise ValueError(f"expected case, sample and {', '.join(columns)}")
            key = label(row["case"]), label(row["sample"])
            if key in result:
                raise ValueError(f"duplicate sample {key}")
            result[key] = tuple(triple(row[c]) for c in columns)
        return result

    trials = index(estimates, ("reference", "trial"))
    actual = index(recordings, ("observed",))
    if trials.keys() != actual.keys():
        raise ValueError("unmatched samples in estimates and recordings")

    def hits(x, y):
        return [20 * abs(a - b) <= abs(b) for a, b in zip(x, y)]

    def tally(pairs):
        return dict(total=len(pairs), reference=sum(a for a, _ in pairs), trial=sum(b for _, b in pairs),
                    gained=sum(b > a for a, b in pairs), lost=sum(a > b for a, b in pairs))

    def direction(x):
        return (x > 0) - (x < 0)

    def report(keys):
        levels, changes, complete, signs = [], [], [], []
        errors = [0, 0, 0, 0]
        for k in keys:
            old, new = trials[k]
            y, = actual[k]
            a, b = hits(old, y), hits(new, y)
            levels.extend(zip(a[:2], b[:2]))
            changes.append((a[2], b[2]))
            complete.append((all(a), all(b)))
            signs.append((direction(old[2]) == direction(y[2]), direction(new[2]) == direction(y[2])))
            for i, x in enumerate((old, new)):
                errors[i] += abs(x[0] - y[0]) + abs(x[1] - y[1])
                errors[i + 2] += abs(x[2] - y[2])
        scores = dict(levels=tally(levels), changes=tally(changes), complete=tally(complete), direction=tally(signs))
        for i, metric in enumerate(("levels", "changes")):
            count = scores[metric]["total"]
            scores[metric].update(referenceMaeUs=float(errors[2*i] / count), trialMaeUs=float(errors[2*i+1] / count))
        return scores

    def compatible(keys):
        # A fixed prediction must fit both arms and their difference at once.
        samples = [actual[k][0] for k in keys]
        windows = []
        for values in zip(*samples):
            lo = max(20 * x - abs(x) for x in values)
            hi = min(20 * x + abs(x) for x in values)
            if lo > hi:
                return False
            windows.append((lo, hi))
        (a, b), (c, d), (e, f) = windows
        return max(c - b, e) <= min(d - a, f)

    groups = {}
    for key in sorted(trials):
        groups.setdefault(key[0], []).append(key)
    repeated = {name: compatible(keys) for name, keys in groups.items() if len(keys) > 1}
    result = report(trials)
    result["cases"] = len(groups)
    result["repeated"] = len(repeated)
    result["incompatible"] = sum(not ok for ok in repeated.values())
    if details:
        cases = [dict(case=name, compatible=repeated.get(name), **report(keys)) for name, keys in groups.items()]
        result["byCase"] = sorted(cases, key=lambda row: row["complete"]["trial"] / row["complete"]["total"])
    return result


def selftest():
    names = [f"w{i}" for i in range(300)]
    share = sum(held_out(n) for n in names) / len(names)
    assert 0.25 < share < 0.42, share
    text = job_text(["read"])
    assert "Corpus.Run" in text and '"--!native\\n" .. Sources.Language' in text
    assert "Corpus.Cleanup()" in text
    inline = r_engine_harness(["read", "lang"], 3, inline=True)
    assert "M.Source =" not in inline and "loadCorpus()" in inline and "loadLanguage()" in inline
    assert "Rounds = 3" in inline and "Corpus.Cleanup()" in inline and "PARITY-RESULT" in inline
    assert "Result.meta.inline = true" in inline and "LanguageUnsafe" not in inline
    assert "native" not in selected_families(argparse.Namespace(families=None, inline=True))
    assert long_string("a ]] b ]=] c").startswith("[==[")
    harness = r_engine_harness(["read"], 3)
    assert harness.startswith("return function(Context)") and "PARITY-RESULT" in harness and "@done" in harness
    rows = compare({"rows": [{"name": "a", "family": "f", "median": 2.0}, {"name": "b", "family": "f", "median": 1.0}]},
                   [{"rows": [{"name": "a", "family": "f", "median": 1.0}, {"name": "b", "family": "f", "median": 1.0}]},
                    {"rows": [{"name": "a", "family": "f", "median": 3.0}]}])
    assert rows[0]["ratio"] == 1.0 and rows[0]["spread"] == 1.0 and rows[1]["ratio"] == 1.0, rows
    task = dict(name="test", change="new", sameStep=True, before=5, after=2)
    request = dict(profile="pc", start=200, family="one", pairs=[task, dict(task, name="wait", sameStep=False)])
    sample = dict(task, change="old", measuredBefore=10, measuredAfter=4)
    source = dict(profile="pc", family="two", available=80, cpu=47, pairs=[sample])
    prediction = forecast(request, [source])
    assert prediction["fallback"] is None and prediction["changes"] == prediction["samples"] == 1
    local, wait = prediction["pairs"]
    assert math.isclose(local["difference"], -6) and local["rawChange"] == wait["difference"] == -3
    for bad in [dict(family="one"), dict(profile="phone"), dict(available=79), dict(available=200),
                dict(cpu=46), dict(pairs=[dict(sample, change="new")]), dict(pairs=[dict(sample, before=0)]),
                dict(pairs=[dict(sample, sameStep=False)])]:
        unchanged = forecast(request, [dict(source, **bad)])
        assert unchanged["fallback"] and unchanged["factor"] == 1
    assert forecast(request, [source, source])["fallback"]
    assert forecast(request, [source, dict(source, available=199, cpu=35)])["fallback"]
    assert forecast(request, [source, dict(source, available=200, cpu=35)]) == prediction
    recent = dict(source, available=198, cpu=16)
    delayed = forecast(dict(request, leadSeconds=2), [recent, source])
    assert delayed["lastCpu"] == 47 and delayed["lastIndex"] == 1 and delayed["donorIndices"] == [1]
    assert forecast(dict(request, leadSeconds=1), [source, recent])["fallback"]
    try:
        forecast(dict(request, pairs=[sample]), [])
    except ValueError:
        pass
    else:
        raise AssertionError("target measurements were accepted")
    target = dict(session="run", side="client", phase="play", start=80, rawUs=40)
    warmup = dict(session="run", side="client", phase="idle", available=79,
                  samples=30, rawSamples=20, measuredUs=25, rawUs=20)
    assert schedule(target, warmup)["forecastUs"] == 50
    assert schedule(target, None)["forecastUs"] == 40
    for bad in (dict(session="other"), dict(side="server"), dict(phase="play"), dict(available=80),
                dict(samples=19), dict(rawSamples=19), dict(rawUs=0), dict(measuredUs=0)):
        unchanged = schedule(target, dict(warmup, **bad))
        assert unchanged["fallback"] and unchanged["forecastUs"] == 40
    def control(n, e, time):
        return dict(counts=dict(passes=2, calls=n, evaluations=e), rawUs=4, measuredUs=time, builds=0)

    def interval(name, time, n):
        counts = dict(passes=2, calls=n, evaluations=3)
        return dict(rawUs=time, row=name, work=name, control=dict(row=name+"-count", work=name, counts=counts))

    before, after = interval("a", 10, 8), interval("b", 7, 6)
    target = dict(profile="desktop", caller="list", session="next", start=8, pairs=[[before, after]])
    prior = dict(profile="desktop", caller="list", session="prev", available=7,
                 widths=[[control(2, 0, 10), control(8, 0, 16)]],
                 activity=[[control(2, 0, 10), control(2, 4, 16), control(2, 4, 20)]])
    result = caller(target, prior)
    assert result["ratesUs"] == dict(passes=2, calls=1, evaluations=2)
    assert result["pairs"][0]["forecastUs"] == [28, 23] and result["pairs"][0]["forecastChangeUs"] == -5
    for bad in (None, dict(prior, session="next"), dict(prior, available=8), dict(prior, caller="other")):
        assert caller(target, bad)["pairs"][0]["forecastUs"] == [10, 7]
    for bad in (dict(after, control=None), dict(after, row="a"), dict(after, work="other")):
        unchanged = caller(dict(target, pairs=[[before, bad]]), prior)["pairs"][0]
        assert unchanged["fallback"] and unchanged["forecastUs"] == [10, 7] and unchanged["forecastChangeUs"] == -3
    observed = [dict(case="open", sample="1", observed=[10, 10]),
                dict(case="open", sample="2", observed=[10, 20])]
    estimates = [dict(case="open", sample="1", reference=[10, 10], trial=[10, 10.1]),
                 dict(case="open", sample="2", reference=[10, 18], trial=[10, 20.5])]
    paired = replay(estimates, list(reversed(observed)), True)
    assert paired["complete"] == dict(total=2, reference=1, trial=1, gained=1, lost=1)
    assert paired["levels"]["trial"] == 4 and paired["changes"]["trial"] == 1
    assert paired["incompatible"] == paired["repeated"] == 1 and not paired["byCase"][0]["compatible"]
    touching = [dict(row, observed=[x, x]) for row, x in zip(observed, (1.9, 2.1))]
    assert replay(estimates, touching)["incompatible"] == 0
    boundary = replay([dict(estimates[0], trial=[1.05, 2.1])], [dict(observed[0], observed=[1, 2])])
    assert boundary["complete"]["trial"] == 1
    conflicting = [dict(row, observed=[1, x]) for row, x in zip(observed, (1.1, 1.09))]
    assert replay(estimates, conflicting)["incompatible"] == 1
    for invalid in ([], observed[:1], observed * 2, [dict(observed[0], observed=[True, 1]), observed[1]]):
        try:
            replay(estimates, invalid)
        except ValueError:
            pass
        else:
            raise AssertionError("invalid paired recording accepted")
    arm = dict(case="move", synchronous=True, rawUs=[40, 30])
    target = dict(session="batch", profile="desktop", start=3, size=32, pairs=[arm])
    earlier = dict(arm, rawUs=[10, 5], measuredUs=[16, 14], expected=[[2], [1]], recorded=[[2], [1]])
    source = dict(session="batch", profile="desktop", available=2, size=8, pairs=[earlier])
    quote = rehearse(target, source)["pairs"][0]
    assert quote["forecastUs"] == [80, 60] and quote["forecastChangeUs"] == -20 and not quote["fallback"]
    bad_passes = [[1, 0], [1, 1]]
    for large, small in ((dict(arm, controlPasses=bad_passes), earlier),
                         (arm, dict(earlier, controlPasses=bad_passes))):
        quote = rehearse(dict(target, pairs=[large]), dict(source, pairs=[small]))["pairs"][0]
        assert quote["fallback"] == "count and timed controls differ" and quote["forecastUs"] == arm["rawUs"]
    for level, applied in ((0.24, False), (0.25, True), (4, True), (4.01, False), (141, False)):
        control = dict(earlier, rawUs=[1, 1], measuredUs=[level, level])
        quote = rehearse(target, dict(source, pairs=[control]))["pairs"][0]
        assert quote["factor"] == (level if applied else 1.0)
        assert (quote["fallback"] is None) == applied
    rounded = dict(target, pairs=[dict(arm, rawUs=[0.7, 0.7000000000000001])])
    control = dict(earlier, rawUs=[50, 50], measuredUs=[36, 36])
    quote = rehearse(rounded, dict(source, pairs=[control]))["pairs"][0]
    assert quote["fallback"] and quote["rawUs"] == quote["forecastUs"] and quote["forecastChangeUs"] > 0
    for bad in ([1, Decimal("1.00000000000000001")], [2**54, 2**54 + 1], [1e308, 1], [1, Decimal("1e-330")]):
        try:
            rehearse(dict(target, pairs=[dict(arm, rawUs=bad)]), source)
        except (ValueError, OverflowError):
            pass
        else:
            raise AssertionError("unrepresentable timing accepted")
    for bad in (None, dict(source, available=3), dict(source, size=32), dict(source, profile="mobile"),
                dict(source, pairs=[dict(earlier, synchronous=False)]),
                dict(source, pairs=[dict(earlier, recorded=[[2], [2]])])):
        quote = rehearse(target, bad)["pairs"][0]
        assert quote["fallback"] and quote["forecastUs"] == quote["rawUs"] == [40, 30]
    task = dict(session="batch", profile="desktop", start=3, size=32,
                pairs=[dict(case="move", synchronous=True, rawUs=[40, 30], fallbackUs=[32, 24])])
    count = dict(session="batch", profile="desktop", available=2, size=32, counts=[dict(case="move", beforeUs=20)])
    witness = Decimal("6305.2999903447926")
    assert duration_us(witness, client_count=True) == float(witness)
    try:
        paired_us([witness, 1])
    except ValueError:
        pass
    else:
        raise AssertionError("count transport leaked into pair validation")
    for us in (10, 20, 160):
        response = count_pass(task, dict(count, counts=[dict(case="move", beforeUs=us)]))["pairs"][0]
        assert not response["fallback"] and response["forecastUs"] == [us, us * .75]
        assert response["forecastChangeUs"] == -us / 4 and response["rawChangeUs"] == -10
    for us in (0, 9.99, 160.01):
        response = count_pass(task, dict(count, counts=[dict(case="move", beforeUs=us)]))["pairs"][0]
        assert response["fallback"] and response["forecastUs"] == [32, 24]
    for other in (None, dict(count, size=8), dict(count, profile="phone"), dict(count, session="other"),
                  dict(count, available=3), dict(count, counts=[dict(case="show", beforeUs=5)])):
        response = count_pass(task, other)["pairs"][0]
        assert response["fallback"] and response["forecastUs"] == [40, 30]
    waiting = dict(task, pairs=[dict(task["pairs"][0], synchronous=False)])
    assert count_pass(waiting, count)["pairs"][0]["forecastUs"] == [40, 30]
    for invalid in (count["counts"] * 2, [dict(case="move", beforeUs=True)], [dict(case="move", beforeUs=-1)],
                    [dict(case="move", beforeUs=Decimal("6305.29999034479261"))],
                    [dict(case="move", beforeUs=1, afterUs=2)]):
        try:
            count_pass(task, dict(count, counts=invalid))
        except ValueError:
            pass
        else:
            raise AssertionError("invalid count control accepted")
    context = dict(profile="desktop", session="one", workload="layout-32")
    plain = dict(case="layout", rawUs=[12, 4], synchronous=True)
    again = dict(context, start=6, pairs=[plain, dict(plain, case="wait", synchronous=False)])
    early = dict(case="layout", matched=True, measuredUs=[10, 7])
    delayed = dict(early, measuredUs=[9, 60])
    first = dict(context, start=1, available=2, order="AB", pairs=[early, dict(early, case="wait")])
    second = dict(context, start=3, available=5, order="BA", pairs=[delayed, dict(delayed, case="wait")])
    quoted, waiting = repeat_pairs(again, [first, second])["pairs"]
    assert quoted["forecastUs"] == [10, 7] and quoted["forecastChangeUs"] == -3 and not quoted["fallback"]
    assert waiting["forecastUs"] == [12, 4] and waiting["fallback"]
    reversed_runs = [dict(first, order="BA"), dict(second, order="AB")]
    assert repeat_pairs(again, reversed_runs)["pairs"][0] == quoted
    zeros = [dict(run, pairs=[dict(early, measuredUs=[0, 0])]) for run in (first, second)]
    assert repeat_pairs(again, zeros)["pairs"][0]["forecastUs"] == [0, 0]
    for history in ([], [first], [first, dict(second, available=6)], [dict(first, profile="phone"), second],
                    [first, dict(second, workload="layout-64")], [dict(first, session="two"), second],
                    [dict(first, pairs=[dict(early, matched=False)]), second],
                    [first, dict(second, pairs=[dict(delayed, case="different")])]):
        skipped = repeat_pairs(again, history)["pairs"][0]
        assert skipped["forecastUs"] == [12, 4] and skipped["fallback"]
    for request, history in (
        (dict(again, pairs=[dict(plain, measuredUs=[10, 8])]), [first, second]),
        (dict(again, pairs=[plain, plain]), [first, second]),
        (again, [first, dict(second, order="AB")]), (again, [first, dict(second, start=2)]),
        (again, [dict(first, available=True), second]), (again, [first, dict(second, available=1)]),
        (again, [second, first]), (again, [first, second, first]),
        (again, [dict(first, pairs=[dict(early, measuredUs=[-1, 0])]), second]),
        (again, [dict(first, pairs=[dict(early, matched=1)]), second]),
        (again, [first, dict(second, pairs=[early, delayed])]),
    ):
        try:
            repeat_pairs(request, history)
        except ValueError:
            pass
        else:
            raise AssertionError("invalid repeat data accepted")
    print("parity selftest ok")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--selftest", action="store_true")
    sub = parser.add_subparsers(dest="command")
    replay_parser = sub.add_parser("replay", help="compare two estimates against saved before and after timings")
    replay_parser.add_argument("estimates")
    replay_parser.add_argument("recordings")
    replay_parser.add_argument("--by-case", action="store_true")
    h = sub.add_parser("rehearse", help="forecast from an earlier smaller run of the same workload")
    h.add_argument("target")
    h.add_argument("smaller")
    k = sub.add_parser("count-pass", help="estimate both revisions from a preceding before-side count pass")
    k.add_argument("target")
    k.add_argument("counts")
    t = sub.add_parser("repeat", help="estimate a repeated pair using both earlier execution orders")
    t.add_argument("target")
    t.add_argument("earlier")
    f = sub.add_parser("forecast", help="estimate paired timings using earlier independent desktop recordings")
    f.add_argument("request")
    f.add_argument("history")
    s = sub.add_parser("schedule", help="estimate scheduler time from an earlier phase of this session")
    s.add_argument("request")
    s.add_argument("warmup")
    a = sub.add_parser("caller", help="estimate repeated work using prior controls for the same caller")
    a.add_argument("request")
    a.add_argument("controls")
    r = sub.add_parser("r-engine")
    r.add_argument("--r-engine")
    r.add_argument("--families")
    r.add_argument("--rounds", type=int, default=9)
    r.add_argument("--device")
    r.add_argument("--platform", help="device.platform (Windows for --inline, otherwise Android for native reference sessions)")
    r.add_argument("--out")
    j = sub.add_parser("job")
    j.add_argument("--families")
    j.add_argument("--rounds", type=int, default=9)
    for command in (r, j):
        command.add_argument("--inline", action="store_true", help="run interpreted workloads at identity 2 without writing ModuleScript.Source")
    c = sub.add_parser("compare")
    c.add_argument("r_engine", metavar="r-engine")
    c.add_argument("engine", nargs="+")
    c.add_argument("--family")
    c.add_argument("--all", action="store_true")
    c.add_argument("--json")
    c.add_argument("--fastest", action="store_true", help="each row's fastest engine run instead of their median")
    c.add_argument("--fit-rows", action="store_true", help="list the rows a price may be fitted on (not held out)")
    args = parser.parse_args()
    if args.selftest:
        return selftest()
    if args.command in ("replay", "rehearse", "count-pass", "repeat"):
        try:
            if args.command == "repeat":
                result = repeat_pairs(load_samples(args.target), load_samples(args.earlier))
            elif args.command == "count-pass":
                result = count_pass(load_samples(args.target), load_samples(args.counts))
            elif args.command == "rehearse":
                result = rehearse(load_samples(args.target), load_samples(args.smaller))
            else:
                result = replay(load_samples(args.estimates), load_samples(args.recordings), args.by_case)
            print(json.dumps(result, indent=1, allow_nan=False))
        except (TypeError, ValueError, OSError, OverflowError, InvalidOperation) as error:
            parser.error(f"{args.command} input: {error}")
        return 0
    if args.command in ("forecast", "schedule", "caller"):
        try:
            request = json.loads(Path(args.request).read_text(encoding="utf-8"))
            if args.command == "caller":
                result = caller(request, json.loads(Path(args.controls).read_text(encoding="utf-8")))
            elif args.command == "schedule":
                result = schedule(request, json.loads(Path(args.warmup).read_text(encoding="utf-8")))
            else:
                result = forecast(request, load(args.history))
            print(json.dumps(result, indent=1, allow_nan=False))
        except (KeyError, TypeError, ValueError, OSError, OverflowError) as error:
            parser.error(f"{args.command} input: {error}")
        return 0
    if args.command == "r-engine":
        result = run_r_engine(args)
        text = json.dumps(result, indent=1)
        if args.out:
            Path(args.out).write_text(text, encoding="utf-8")
        else:
            print(text)
        return 0
    if args.command == "job":
        print(job_text(selected_families(args), args.rounds, inline=args.inline))
        return 0
    if args.command == "compare":
        r_engine = load(args.r_engine)[0]
        engines = [run for path in args.engine for run in load(path)]
        rows = compare(r_engine, engines, args.family, fastest=args.fastest)
        if args.fit_rows:
            for row in rows:
                if not row["heldOut"]:
                    print(row["name"])
            return 0
        print_table(rows, r_engine, engines, args.all)
        if args.json:
            Path(args.json).write_text(json.dumps(rows, indent=1), encoding="utf-8")
        return 0
    parser.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
