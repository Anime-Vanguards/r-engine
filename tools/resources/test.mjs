// Tests of the resource-budget tools: the budget arithmetic, the folder accounting, the report, the history table, the
// baseline file, and (on Windows and Linux) a real measurement of a small process tree.
//
//   node --test tools/resources/test.mjs

import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { check, entryFrom, readBaseline, tooNoisy, verdict, writeBaseline } from "./lib/budget.mjs";
import { compare, watch } from "./lib/dirs.mjs";
import { METRIC, METRICS, format } from "./lib/metrics.mjs";
import { markdown, text } from "./lib/report.mjs";
import { measure, outlasting } from "./lib/tree.mjs";
import { SUITES, sampled, workloads } from "./suite.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const temp = prefix => fs.mkdtempSync(path.join(os.tmpdir(), `resources-test-${prefix}-`));

const result = metrics => ({ exitCode: 0, metrics });

test("a gated metric fails over baseline * ratio + slack, and is flagged better under (baseline - slack) / ratio", () => {
	const base = { metrics: { ioWriteBytes: 100 << 20, wallMs: 1000 } };
	const row = value => check(result({ ioWriteBytes: value, wallMs: 5000 }), base).find(entry => entry.key === "ioWriteBytes");
	const limit = (100 << 20) * METRIC.ioWriteBytes.ratio + METRIC.ioWriteBytes.slack;
	assert.equal(row(limit).verdict, "ok");
	assert.equal(row(limit + 1).verdict, "over");
	assert.equal(row(200 << 20).verdict, "over", "a doubling always fails");
	assert.equal(row(10 << 20).verdict, "better");
	// times are shown, never gated, whatever they do
	const wall = check(result({ ioWriteBytes: 100 << 20, wallMs: 50000 }), base).find(entry => entry.key === "wallMs");
	assert.equal(wall.verdict, "report");
	assert.equal(check(result({ ioWriteBytes: 1 }), null).find(entry => entry.key === "ioWriteBytes").verdict, "new");
	assert.equal(check(result({}), base).find(entry => entry.key === "ioWriteBytes").verdict, "missing");
});

test("every gated metric's ratio is under 2, so a doubling of any baseline over twice its slack fails", () => {
	for (const metric of METRICS.filter(entry => entry.gate)) {
		assert.ok(metric.ratio < 2 || metric.slack === 0, metric.key);
		assert.ok(metric.meaning.length > 40 && /\.$/.test(metric.meaning), `${metric.key} says what it means in a sentence`);
	}
});

test("baseline tolerances override the defaults, a workload's own over the file's", () => {
	const base = { metrics: { ioWriteBytes: 100 }, tolerances: { ioWriteBytes: { ratio: 1.1, slack: 0 } } };
	assert.equal(check(result({ ioWriteBytes: 115 }), base, { ioWriteBytes: { ratio: 3, slack: 0 } }).find(entry => entry.key === "ioWriteBytes").verdict, "over");
	assert.equal(check(result({ ioWriteBytes: 115 }), { metrics: { ioWriteBytes: 100 } }, { ioWriteBytes: { ratio: 1.2, slack: 0 } }).find(entry => entry.key === "ioWriteBytes").verdict, "ok");
	assert.equal(check(result({ ioWriteBytes: 115 }), { metrics: { ioWriteBytes: 100 } }, { ioWriteBytes: { gate: false } }).find(entry => entry.key === "ioWriteBytes").verdict, "report");
});

test("a workload fails when its command fails, whatever its figures", () => {
	const rows = check(result({ ioWriteBytes: 1 }), { metrics: { ioWriteBytes: 1 } });
	assert.equal(verdict(rows, { exitCode: 0 }), "ok");
	assert.equal(verdict(rows, { exitCode: 3 }), "fail");
});

test("a baseline entry holds the medians and the spread of its runs, and a rewrite keeps other entries", () => {
	const entry = entryFrom([result({ ioWriteBytes: 100, pageFaults: 10 }), result({ ioWriteBytes: 130, pageFaults: 10 }), result({ ioWriteBytes: 110, pageFaults: 10 })], { commit: "abc", date: "2026-01-01", where: "here" });
	assert.equal(entry.metrics.ioWriteBytes, 110);
	assert.equal(entry.spread.ioWriteBytes, 1.3);
	assert.equal(entry.recorded.runs, 3);
	assert.deepEqual(tooNoisy({ ...entry, metrics: { ioWriteBytes: 100 << 20 }, spread: { ioWriteBytes: 1.9 } }).map(noisy => noisy.key), ["ioWriteBytes"]);

	const dir = temp("baseline");
	const file = path.join(dir, "baseline.json");
	writeBaseline(file, "linux-x64", { keep: { metrics: { ioWriteBytes: 5 }, tolerances: { ioWriteBytes: { ratio: 1.2 } } } });
	writeBaseline(file, "win32-x64", { other: { metrics: { ioWriteBytes: 7 } } });
	writeBaseline(file, "linux-x64", { keep: { metrics: { ioWriteBytes: 6 } }, added: { metrics: { ioWriteBytes: 1 } } });
	const written = readBaseline(file);
	assert.deepEqual(written.platforms["linux-x64"].keep, { metrics: { ioWriteBytes: 6 }, tolerances: { ioWriteBytes: { ratio: 1.2 } } });
	assert.equal(written.platforms["win32-x64"].other.metrics.ioWriteBytes, 7);
	assert.deepEqual(Object.keys(written.platforms["linux-x64"]), ["added", "keep"]);
	fs.rmSync(dir, { recursive: true, force: true });
});

test("folder accounting counts new, changed and deleted files, and what a run left behind", () => {
	const before = new Map([["keep.bin", 10], ["gone.bin", 5], ["old.tmp", 1]]);
	const after = new Map([["keep.bin", 12], ["new.bin", 100], ["stale.tmp", 3], ["old.tmp", 1]]);
	const state = compare(before, after, "state");
	assert.deepEqual({ created: state.created, deleted: state.deleted, changed: state.changed, left: state.left, growth: state.growth }, { created: 2, deleted: 1, changed: 1, left: 1, growth: 100 });
	assert.deepEqual(state.leftNames, ["stale.tmp"]);
	// in a temp folder every new file is left behind
	assert.equal(compare(before, after, "temp").left, 2);

	const dir = temp("folders");
	const folders = watch([{ label: "state", dir, kind: "state" }]);
	folders.start();
	fs.writeFileSync(path.join(dir, "a.bin"), Buffer.alloc(4096));
	folders.sample();
	fs.rmSync(path.join(dir, "a.bin"));
	fs.writeFileSync(path.join(dir, "b.tmp"), "x");
	const { totals } = folders.finish();
	assert.equal(totals.diskGrowth, 1);
	assert.equal(totals.peakDiskGrowth, 4096, "the sampled peak keeps the file deleted before the end");
	assert.equal(totals.filesLeft, 1);
	fs.rmSync(dir, { recursive: true, force: true });
});

test("a hard link takes no space of its own: a file's bytes count once, and not at all in a folder that only links to it", () => {
	const dir = temp("links");
	const [outside, state] = [path.join(dir, "outside"), path.join(dir, "state")];
	for (const folder of [outside, state]) fs.mkdirSync(folder);
	fs.writeFileSync(path.join(outside, "binary"), Buffer.alloc(8192));
	const folders = watch([{ label: "state", dir: state, kind: "state" }]);
	folders.start();
	// a name of a file kept outside the folder (a service's link to its binary), and a file of the folder's own with two names
	fs.linkSync(path.join(outside, "binary"), path.join(state, "service"));
	fs.writeFileSync(path.join(state, "pack"), Buffer.alloc(1000));
	fs.linkSync(path.join(state, "pack"), path.join(state, "pack-again"));
	folders.sample();
	const { totals, perFolder } = folders.finish();
	assert.equal(totals.filesCreated, 3, "each name is a file of the folder");
	assert.equal(totals.diskGrowth, 1000, "the linked binary takes nothing here, the folder's own file its bytes once");
	assert.equal(totals.peakDiskGrowth, 1000);
	assert.equal(perFolder[0].bytesAfter, 1000);
	// a copy is a file of its own
	fs.copyFileSync(path.join(outside, "binary"), path.join(state, "copy"));
	assert.equal(folders.finish().totals.diskGrowth, 1000 + 8192);
	fs.rmSync(dir, { recursive: true, force: true });
});

test("hard links split across watched roots count once over their union and still report logical size changes", () => {
	const dir = temp("multi-root-links");
	const [outside, state, out] = [path.join(dir, "outside"), path.join(dir, "state"), path.join(dir, "out")];
	for (const folder of [outside, state, out]) fs.mkdirSync(folder);
	fs.writeFileSync(path.join(outside, "ext.bin"), Buffer.alloc(4096));
	fs.writeFileSync(path.join(state, "existing.bin"), Buffer.alloc(1024));
	fs.linkSync(path.join(state, "existing.bin"), path.join(out, "existing.bin"));

	const folders = watch([
		{ label: "state", dir: state, kind: "state" },
		{ label: "out", dir: out, kind: "out" },
	]);
	folders.start();
	// A new 8,192-byte file with one link in `state` and one link in `out` must count as 8,192 bytes (not 0).
	fs.writeFileSync(path.join(state, "shared.bin"), Buffer.alloc(8192));
	fs.linkSync(path.join(state, "shared.bin"), path.join(out, "shared.bin"));
	// A file linked outside both watched roots still counts as 0 bytes across the watched union.
	fs.linkSync(path.join(outside, "ext.bin"), path.join(state, "ext.bin"));
	fs.linkSync(path.join(outside, "ext.bin"), path.join(out, "ext.bin"));
	// Editing a pre-existing hard-linked file must register as changed on both paths via logical sizes.
	fs.appendFileSync(path.join(state, "existing.bin"), Buffer.alloc(512));
	folders.sample();
	const { totals, perFolder } = folders.finish();
	assert.equal(totals.filesCreated, 4, "two links of shared.bin plus two links of ext.bin");
	assert.equal(totals.diskGrowth, 8192 + 512, "shared.bin counts once (8192) plus 512-byte growth of existing.bin");
	assert.equal(totals.peakDiskGrowth, 8192 + 512);
	assert.equal(perFolder[0].changed, 1, "state/existing.bin detected logical size change");
	assert.equal(perFolder[1].changed, 1, "out/existing.bin detected logical size change");
	fs.rmSync(dir, { recursive: true, force: true });
});

test("a file reached through two watched folders, or two spellings of one, takes its bytes once", () => {
	const dir = temp("overlap");
	const [outside, state, inner] = [path.join(dir, "outside"), path.join(dir, "state"), path.join(dir, "state", "inner")];
	for (const folder of [outside, state, inner]) fs.mkdirSync(folder);
	fs.writeFileSync(path.join(outside, "binary"), Buffer.alloc(8192));
	// (the same folder in another case, where the file system folds case: one folder, spelled twice)
	const shouted = path.join(dir, "STATE");
	const folds = fs.existsSync(shouted);
	const watched = [
		{ label: "state", dir: state, kind: "state" },
		// one folder inside another
		{ label: "inner", dir: inner, kind: "out" },
		// and the same folder once more
		{ label: "again", dir: folds ? shouted : state, kind: "state" },
	];
	const folders = watch(watched);
	folders.start();
	fs.writeFileSync(path.join(state, "pack"), Buffer.alloc(1000));
	fs.writeFileSync(path.join(inner, "result"), Buffer.alloc(300));
	// a file of the folders' own with two names, both inside
	fs.linkSync(path.join(inner, "result"), path.join(state, "result-again"));
	// a name of a file kept outside: reached three times here, it is still one name of two
	fs.linkSync(path.join(outside, "binary"), path.join(inner, "service"));
	folders.sample();
	const { totals, perFolder } = folders.finish();
	assert.equal(totals.diskGrowth, 1000 + 300, "each file once, the linked binary not at all");
	assert.equal(totals.peakDiskGrowth, 1000 + 300);
	assert.deepEqual(perFolder.map(folder => folder.bytesAfter), [1300, 0, 0], "at the first folder that holds it");
	// (each folder still lists every name it reaches: what was created is told per folder)
	assert.deepEqual(perFolder.map(folder => folder.created), [4, 2, 4]);
	// the folder inside alone: its own file's second name is outside it now, and so is the binary's
	const alone = watch([watched[1]]);
	alone.start();
	fs.writeFileSync(path.join(inner, "more"), Buffer.alloc(50));
	assert.equal(alone.finish().totals.diskGrowth, 50);
	fs.rmSync(dir, { recursive: true, force: true });
});

test("the report says what each figure means, the budget it broke and how to raise a baseline", () => {
	const workload = { id: "w", title: "A workload", about: "Does a thing." };
	const res = { exitCode: 0, metrics: { ioWriteBytes: 3 * 2 ** 30, pageFaults: 10 }, folders: [{ label: "State folder", growth: 1 << 20, created: 3, deleted: 0, left: 1, leftNames: ["x.tmp"] }] };
	const rows = check(res, { metrics: { ioWriteBytes: 100 << 20, pageFaults: 10 } });
	const report = { suite: "ci", platform: "win32-x64", against: "the baseline", checked: [{ workload, rows, result: res, verdict: verdict(rows, res) }] };
	const md = markdown(report);
	assert.match(md, /❌ 1 of 1 workloads went over their budget/);
	assert.match(md, /data written 3\.00 GB against a baseline of 100 MB \(30\.7x\); the budget is 158 MB/);
	assert.match(md, /Large amounts wear the SSD/);
	assert.match(md, /--write-baseline/);
	assert.match(md, /1 left behind \(x\.tmp\)/);
	assert.match(text(report), /Data written\s+100 MB ->\s+3\.00 GB/);
});

test("figures read as people read them", () => {
	assert.equal(format("ioWriteBytes", 24.8 * 1024 ** 3), "24.8 GB");
	assert.equal(format("ioWriteBytes", 1500), "1.46 KB");
	assert.equal(format("pageFaults", 1234567), "1,234,567");
	assert.equal(format("wallMs", 61500), "61.5 s");
	assert.equal(format("wallMs", 250), "250 ms");
});

test("history prints a table per workload, oldest first, marking steps of more than a quarter", () => {
	const dir = temp("history");
	const file = path.join(dir, "history.jsonl");
	fs.writeFileSync(file, [
		{ date: "2026-01-02T00:00:00Z", commit: "bbbbbbbbb", platform: "win32-x64", workloads: { cold: { ioWriteBytes: 300 << 20 } } },
		{ date: "2026-01-01T00:00:00Z", commit: "aaaaaaaaa", platform: "win32-x64", workloads: { cold: { ioWriteBytes: 100 << 20 } } },
	].map(line => JSON.stringify(line)).join("\n"));
	const printed = spawnSync(process.execPath, [path.join(HERE, "history.mjs"), file, "--metric", "ioWriteBytes"], { encoding: "utf8" });
	assert.equal(printed.status, 0, printed.stderr);
	const lines = printed.stdout.trim().split("\n");
	assert.equal(lines[0], "cold");
	assert.match(lines[2], /^2026-01-01 00:00\s+aaaaaaa .* 100 MB$/);
	assert.match(lines[3], /^2026-01-02 00:00\s+bbbbbbb .* 300 MB ↑$/);
	fs.rmSync(dir, { recursive: true, force: true });
});

test("history reads the folders inside a folder, and a run kept both as a file and as a history line once", () => {
	const dir = temp("history-folders");
	const run = (day, commit, bytes) => ({ date: `2026-01-0${day}T00:00:00.000Z`, commit, platform: "win32-x64", workloads: { cold: { ioWriteBytes: bytes } } });
	for (const [name, record] of [["1", run(1, "aaaaaaaaa", 100 << 20)], ["2", run(2, "bbbbbbbbb", 110 << 20)]]) {
		fs.mkdirSync(path.join(dir, name));
		fs.writeFileSync(path.join(dir, name, "history.jsonl"), `${JSON.stringify(record)}\n`);
		fs.writeFileSync(path.join(dir, name, "run.json"), JSON.stringify({ ...record, workloads: { cold: { metrics: record.workloads.cold, runs: [] } } }));
	}
	const printed = spawnSync(process.execPath, [path.join(HERE, "history.mjs"), dir, "--metric", "ioWriteBytes"], { encoding: "utf8" });
	assert.equal(printed.status, 0, printed.stderr);
	const rows = printed.stdout.trim().split("\n").slice(2);
	assert.deepEqual(rows.map(row => row.slice(18, 25)), ["aaaaaaa", "bbbbbbb"]);
	fs.rmSync(dir, { recursive: true, force: true });
});

test("baseline.json names only workloads and metrics that exist, and covers the ci suite on Windows", () => {
	const baseline = readBaseline(path.join(HERE, "baseline.json"));
	const ids = new Set(workloads({ args: {} }).map(workload => workload.id));
	for (const key of Object.keys(baseline.tolerances || {})) assert.ok(METRIC[key], `tolerance for unknown metric ${key}`);
	for (const [platform, entries] of Object.entries(baseline.platforms || {})) {
		for (const [id, entry] of Object.entries(entries)) {
			assert.ok(ids.has(id), `${platform}: unknown workload ${id}`);
			for (const key of [...Object.keys(entry.metrics), ...Object.keys(entry.tolerances || {})]) assert.ok(METRIC[key], `${platform} ${id}: unknown metric ${key}`);
		}
	}
	for (const id of SUITES.ci.workloads) assert.ok(baseline.platforms?.["win32-x64"]?.[id], `win32-x64 has no baseline for ${id}`);
});

test("the parity sample keeps its size as probes are added: a new probe moves at most itself in and one other out", () => {
	const names = Array.from({ length: 150 }, (_, index) => `probe_${index}`);
	let sample = sampled(names, 23);
	assert.equal(sample.length, 23);
	assert.deepEqual(sample, [...sample].sort(), "in name order");
	assert.deepEqual(sampled([...names].reverse(), 23), sample, "the list's order does not matter");
	for (let index = 0; index < 100; index++) {
		const added = `added_${index}`;
		names.push(added);
		const next = sampled(names, 23);
		const into = next.filter(name => !sample.includes(name));
		const out = sample.filter(name => !next.includes(name));
		assert.equal(next.length, 23);
		assert.ok(into.length === out.length && (into.length === 0 || (into.length === 1 && into[0] === added)), `${added}: in ${into}, out ${out}`);
		sample = next;
	}
	assert.deepEqual(sampled(["b", "a"], 23), ["a", "b"], "fewer probes than the size: all of them");
});

test("--r-engine names the build that is measured, and an option the tool does not have is an error", () => {
	const dir = temp("options");
	const exe = path.join(dir, "another-build.exe");
	const measured = (...args) => spawnSync(process.execPath, [path.join(HERE, "measure.mjs"), ...args], { encoding: "utf8", windowsHide: true });
	const files = ["--out", path.join(dir, "run.json"), "--work", path.join(dir, "work")];
	try {
		// (no such file: the run stops at the build it was to measure, whatever target/release holds)
		for (const args of [
			["--suite", "ci", "--r-engine", exe, ...files, "--history", path.join(dir, "history.jsonl"), "--summary", path.join(dir, "summary.md")],
			["--suite", "ci", "--r-engine", exe, "--compare", "none", "--repeat", "3", ...files, "--keep"],
			["--workload", "parity-sample", `--r-engine=${exe}`, ...files],
		]) {
			const run = measured(...args);
			assert.equal(run.status, 1, run.stderr);
			assert.ok(run.stderr.includes(`no r-engine at ${exe} `), run.stderr);
		}
		for (const option of ["--rEngine", "--engine", "--repeats"]) {
			const run = measured("--suite", "ci", option, exe, ...files);
			assert.equal(run.status, 2, run.stderr);
			assert.ok(run.stderr.startsWith(`unknown option ${option}\n`), run.stderr);
		}
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a probe's answer fails the parity workload against the baseline, not where two builds are compared; a probe that did not run always does", () => {
	const dir = temp("parity");
	const repo = path.resolve(HERE, "..", "..");
	const parity = workloads().find(workload => workload.id === "parity-sample");
	const prepared = compare => parity.prepare({ repo, work: dir, node: process.execPath, args: { "r-engine": process.execPath, compare } });
	try {
		assert.deepEqual([undefined, "baseline", "none", "../before.json"].map(compare => prepared(compare).acceptExit), [[0], [0], [0, 1], [0, 1]]);
		// what run.mjs prints of the sample's first probe with an engine that does not run (node, here), and the same table of one
		// whose answer differs
		const run = prepared("none");
		const [, script, probe] = run.argv;
		const table = spawnSync(process.execPath, [script, probe, "--r-engine", process.execPath], { encoding: "utf8", windowsHide: true });
		assert.equal(table.status, 1, table.stderr);
		fs.mkdirSync(path.dirname(run.log), { recursive: true });
		const verdict = text => {
			fs.writeFileSync(run.log, text);
			return parity.verify(run);
		};
		assert.equal(verdict(table.stdout), "1 probes did not run to their end");
		assert.equal(verdict(table.stdout.replace(/^(\S+ +)error /m, "$1diff  ")), null);
		assert.equal(verdict(table.stdout.replace(/^total[^]*/m, "")), "the probes did not run to the end");
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a measured process tree reports its processes, the data they wrote and their memory", { skip: !["win32", "linux"].includes(process.platform) }, async () => {
	const dir = temp("tree");
	const script = path.join(dir, "tree.mjs");
	fs.writeFileSync(script, [
		"import fs from 'node:fs';",
		"import { spawnSync } from 'node:child_process';",
		"const [dir, role] = process.argv.slice(2);",
		"fs.writeFileSync(`${dir}/${role || 'root'}.bin`, Buffer.alloc((role ? 1 : 3) << 20, 1));",
		"if (!role) { const child = spawnSync(process.execPath, [process.argv[1], dir, 'child']); process.exit(child.status === 0 ? 7 : 1); }",
	].join("\n"));
	const measured = await measure({ argv: [process.execPath, script, dir], cwd: dir, env: process.env, log: path.join(dir, "log.txt"), toolsDir: path.join(dir, "tools") });
	assert.equal(measured.exitCode, 7, "the command's exit code comes through");
	assert.ok(measured.ioWriteBytes >= 4 << 20, `wrote ${measured.ioWriteBytes}`);
	assert.ok(measured.processes >= 2, `${measured.processes} processes`);
	assert.ok(measured.peakWorkingSetMax > 10 << 20, `peak ${measured.peakWorkingSetMax}`);
	assert.ok(measured.pageFaults > 0 && measured.cpuMs > 0);
	assert.equal(measured.leftRunning, 0);
	fs.rmSync(dir, { recursive: true, force: true });
});

test("a tree measured in its own folder keeps its figures under a relative TMPDIR, and a missing TMPDIR stops the run", { skip: process.platform !== "linux" }, async () => {
	const dir = temp("relative-tmpdir");
	const command = path.join(dir, "command");
	for (const folder of [command, path.join(dir, "tmp")]) fs.mkdirSync(folder);
	const script = path.join(dir, "write.mjs");
	fs.writeFileSync(script, "import fs from 'node:fs';\nfs.writeFileSync('out.bin', Buffer.alloc(1 << 20, 1));\n");
	const run = () => measure({ argv: [process.execPath, script], cwd: command, env: process.env, log: path.join(dir, "log.txt"), toolsDir: path.join(dir, "tools") });
	const [cwd, tmpdir] = [process.cwd(), process.env.TMPDIR];
	try {
		// tmp/ is beside the command's folder, not in it: only a path resolved from here finds it
		process.chdir(dir);
		process.env.TMPDIR = "tmp";
		const measured = await run();
		assert.equal(measured.exitCode, 0);
		assert.ok(measured.ioWriteBytes >= 1 << 20 && measured.pageFaults > 0 && measured.cpuMs > 0, `wrote ${measured.ioWriteBytes}, ${measured.pageFaults} faults, ${measured.cpuMs} ms`);
		process.env.TMPDIR = path.join(dir, "missing");
		await assert.rejects(run(), { code: "ENOENT" });
	} finally {
		process.chdir(cwd);
		if (tmpdir === undefined) delete process.env.TMPDIR;
		else process.env.TMPDIR = tmpdir;
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a process asked to stop gets its time to end before it counts as left running", async () => {
	const until = performance.now() + 150;
	const started = performance.now();
	assert.deepEqual(await outlasting(["stopping", "service"], name => name === "service" || performance.now() < until, 400), ["service"]);
	assert.ok(performance.now() - started >= 390, "the one that stays is waited for");
	assert.deepEqual(await outlasting(["stopping"], () => performance.now() < until, 5000), []);
	assert.ok(performance.now() - started < 3000, "nothing is waited for once all have ended");
	assert.deepEqual(await outlasting(["running"], () => true, 0), ["running"]);
});

test("a run file is checked and recorded as its own platform's, without its failed workloads", () => {
	const dir = temp("from"), tools = path.join(dir, "resources"), baseline = path.join(tools, "baseline.json");
	try {
		fs.cpSync(HERE, tools, { recursive: true });
		const [slow, crashed] = SUITES.ci.workloads;
		const metrics = value => ({ wallMs: value, ioWriteBytes: value });
		const file = (name, platform, value, exitCode = 0) => {
			const workload = { metrics: metrics(value), runs: [{ metrics: metrics(value), exitCode: 0 }] };
			const run = { suite: "ci", platform, commit: "abcdef0", date: "2026-12-28T10:11:12.000Z", where: "a runner", workloads: { [slow]: workload, [crashed]: { ...workload, runs: [{ metrics: metrics(value), exitCode }] } } };
			fs.writeFileSync(path.join(dir, name), JSON.stringify(run));
			return path.join(dir, name);
		};
		const tool = (...args) => spawnSync(process.execPath, [path.join(tools, "measure.mjs"), ...args], { encoding: "utf8", windowsHide: true });
		const recorded = () => readBaseline(baseline).platforms;
		fs.writeFileSync(baseline, JSON.stringify({ version: 1, tolerances: {}, platforms: {} }));
		const first = tool("--write-baseline", "--from", file("ci.json", "other-x64", 100 << 20, 3));
		assert.equal(first.status, 1, first.stdout + first.stderr);
		assert.ok(first.stderr.includes(`${crashed}: not recorded, its command failed`), first.stderr);
		assert.deepEqual(Object.keys(recorded()), ["other-x64"]);
		assert.deepEqual(Object.keys(recorded()["other-x64"]), [slow]);
		assert.equal(recorded()["other-x64"][slow].recorded.date, "2026-12-28");
		// (over that platform's budget, whatever machine checks it)
		const over = tool("--check", file("over.json", "other-x64", 1000 << 20), "--workload", slow);
		assert.equal(over.status, 1, over.stdout + over.stderr);
		assert.ok(over.stdout.includes("other-x64"), over.stdout);
		const checked = tool("--check", file("good.json", "other-x64", 90 << 20), "--write-baseline");
		assert.equal(checked.status, 0, checked.stdout + checked.stderr);
		assert.deepEqual(Object.keys(recorded()), ["other-x64"]);
		assert.equal(recorded()["other-x64"][crashed].metrics.ioWriteBytes, 90 << 20);
		assert.equal(tool("--write-baseline", "--from", `${file("a.json", "other-x64", 1)},${file("b.json", "win32-x64", 1)}`).status, 2);
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a measurement leaves the work parent and its files alone", t => {
	const parent = temp("parent");
	t.after(() => fs.rmSync(parent, { recursive: true, force: true }));
	const marker = path.join(parent, "marker");
	fs.writeFileSync(marker, "first");
	const result = spawnSync(process.execPath, [path.join(HERE, "measure.mjs"), "--work", parent, "--run", "--", process.execPath, "-e", ""], { encoding: "utf8" });
	assert.equal(result.status, 0, result.stderr);
	assert.deepEqual(fs.readdirSync(parent), ["marker"]);
	assert.equal(fs.readFileSync(marker, "utf8"), "first");
});
