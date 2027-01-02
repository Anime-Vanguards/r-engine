// Tests of the parity runner (run.mjs): its line diff against the table over every line that it replaced, and what it
// reads from one `r-engine run --batch` against an `r-engine run` process for each probe.
//
//   R_ENGINE_TEST_BINARY=<r-engine> node --test tools/parity/test.mjs     (tests/standalone.rs runs it with the build's r-engine)

import { RENDERED_NO_TOPBAR_PROFILE, RENDERED_PROFILE, recordedWorldPhase, runEnvironment } from "./run.mjs";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { aloneTimeoutMs, asRecorded, batchWorkers, diffLines, ERROR_IS_THE_ANSWER, playPrint, probeNames, probeOptions, recordingFault, rEngineRun, rEngineRunLoopback, loopbackWords, runBatch, longestFirst, runInREngine, SOURCES_PROJECT, STUDIO_PLAY_FPS, STUDIO_PLAY_PROFILE, TOPBAR_GAMEPAD_PROFILE, workerCap, unknownField, withoutFields } from "./run.mjs";
import { sourcesProbes, sourcesProject } from "./sources.mjs";

// (tests/parity.rs a_probes_own_frames_are_named_as_its_capture_names_them: the same lines)
test("only r-engine's frames of the probe itself take the capture's script and line", () => {
	const own = line => `Script 'ReplicatedStorage.RInterfaceFixtures.p', Line ${line}`;
	const lines = [`a ${own(130)} - function try|${own(262)}|Script 'Workspace.S', Line 262`, "Script 'ReplicatedStorage.RInterfaceFixtures.pq', Line 12"];
	assert.deepEqual(asRecorded(lines, "p", "X.P001"), ["a Script 'X.P001', Line 121 - function try|Script 'X.P001', Line 253|Script 'Workspace.S', Line 262", lines[1]]);
	assert.equal(asRecorded(lines, "p", null), lines);
});

const runnerModules = ["../release/script.mjs", "../release/bytes.mjs"];

// The diff as it was: the table over all the lines of both
function tableDiff(expected, actual) {
	const n = expected.length, m = actual.length;
	const table = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
	for (let i = n - 1; i >= 0; i--) {
		for (let j = m - 1; j >= 0; j--) {
			table[i][j] = expected[i] === actual[j] ? table[i + 1][j + 1] + 1 : Math.max(table[i + 1][j], table[i][j + 1]);
		}
	}
	const out = [];
	let i = 0, j = 0;
	while (i < n || j < m) {
		if (i < n && j < m && expected[i] === actual[j]) out.push([" ", i++, j++]);
		else if (j < m && (i === n || table[i][j + 1] >= table[i + 1][j])) out.push(["+", null, j++]);
		else out.push(["-", i++, null]);
	}
	return out;
}

test("the line diff is the one a table over every line gives, and equal outputs need no table", () => {
	// (a fixed sequence: few distinct lines, so that most pairs of outputs have several longest common subsequences)
	let seed = 0x2f6e2b1;
	const next = bound => {
		seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
		return (seed >>> 8) % bound;
	};
	const lines = (length, letters) => Array.from({ length }, () => "abcdef"[next(letters)]);
	for (let round = 0; round < 4000; round++) {
		const letters = 1 + next(5);
		const expected = lines(next(11), letters);
		// (now and then the same lines, with a line changed, added or dropped at one place)
		const actual = next(3) === 0 ? lines(next(11), letters) : expected.slice();
		if (next(3) > 0 && actual.length) actual.splice(next(actual.length), next(2), ...lines(next(3), letters));
		assert.deepEqual(diffLines(expected, actual), tableDiff(expected, actual), `${expected.join("")} against ${actual.join("")}`);
	}
	// 200,000 equal lines: the table would be 160 GB
	const many = Array.from({ length: 200_000 }, (_, index) => `line ${index}`);
	const same = diffLines(many, many.slice());
	assert.equal(same.length, many.length);
	assert.deepEqual(same[199_999], [" ", 199_999, 199_999]);
	assert.deepEqual(diffLines([], []), []);
});

test("a run in a process of its own is given its own cap and half a minute, and always some cap", () => {
	const run = (...args) => ({ seconds: 300, args });
	assert.equal(aloneTimeoutMs(run(), {}), (600 + 20 * 300) * 1000 + 30_000, "the process's default cap");
	assert.equal(aloneTimeoutMs({ seconds: 120, args: [] }, {}), (600 + 20 * 120) * 1000 + 30_000);
	assert.equal(aloneTimeoutMs(run("--max-wall-seconds", "0.35"), {}), 350 + 30_000, "the run's own");
	assert.equal(aloneTimeoutMs(run(), { R_ENGINE_MAX_WALL_SECONDS: "40" }), 40_000 + 30_000, "the environment's");
	assert.equal(aloneTimeoutMs(run("--max-wall-seconds", "7"), { R_ENGINE_MAX_WALL_SECONDS: "40" }), 7_000 + 30_000, "the run's own first");
	// (no cap of its own: this process still has one)
	assert.equal(aloneTimeoutMs(run("--max-wall-seconds", "0"), {}), (600 + 20 * 300) * 1000 + 30_000);
	assert.equal(aloneTimeoutMs(run(), { R_ENGINE_MAX_WALL_SECONDS: "0" }), (600 + 20 * 300) * 1000 + 30_000);
	assert.equal(aloneTimeoutMs(run(), { R_ENGINE_RUN_TIMEOUT_MS: "150" }), 150, "an override");
	assert.equal(aloneTimeoutMs(run(), { R_ENGINE_RUN_TIMEOUT_MS: "0" }), (600 + 20 * 300) * 1000 + 30_000, "0 is no override");
	assert.equal(aloneTimeoutMs(run("--max-wall-seconds", "1e12"), {}), 2_147_483_647, "what a timer takes at most");
});

test("a batch gets a worker for every twelve runs, twelve at most and no more than the processors", () => {
	assert.deepEqual([2, 12, 13, 23, 36, 37, 228].map(runs => batchWorkers(runs, 4, workerCap(undefined))), [1, 1, 2, 2, 3, 4, 4]);
	assert.deepEqual([23, 228].map(runs => batchWorkers(runs, 2, workerCap(undefined))), [2, 2]);
	assert.equal(batchWorkers(228, 1, workerCap(undefined)), 1);
	assert.deepEqual([93, 133, 144, 145, 228, 346].map(runs => batchWorkers(runs, 16, workerCap(undefined))), [8, 12, 12, 12, 12, 12]);
	assert.equal(batchWorkers(346, 10, workerCap(undefined)), 10);
});

test("R_ENGINE_PARITY_WORKERS caps a batch's workers, and anything but a whole number from 1 up leaves the cap of twelve", () => {
	assert.equal(batchWorkers(346, 16, workerCap("4")), 4);
	assert.equal(batchWorkers(346, 32, workerCap(" 20 ")), 20);
	assert.equal(batchWorkers(23, 16, workerCap("4")), 2);
	for (const value of [undefined, "", "0", "-3", "2.5", "many"]) assert.equal(workerCap(value), 12, String(value));
});

test("a batch starts its runs with a script timeout first and keeps the others in their order", () => {
	const job = (id, args = []) => ({ id, args: ["--roots", "x", ...args] });
	const jobs = [job("a"), job("b", ["--script-timeout", "0.3"]), job("c"), job("d", ["--script-timeout", "1"]), job("e")];
	assert.deepEqual(longestFirst(jobs).map(j => j.id), ["b", "d", "a", "c", "e"]);
	assert.deepEqual(jobs.map(j => j.id), ["a", "b", "c", "d", "e"], "the caller's list is left as it was");
	const timed = rEngineRun("timeout_points", os.tmpdir(), false, false);
	assert(timed.args.includes("--script-timeout"), "timeout_points runs with its script timeout");
});

test("the saved rendering preferences follow the editor that recorded the session", () => {
	const rendering = (name, server = false) => {
		const args = rEngineRun(name, os.tmpdir(), server).args;
		const at = args.indexOf("--client-profile");
		return at < 0 ? undefined : JSON.parse(args[at + 1]).settings?.rendering;
	};
	const edit = rendering("global_settings_services");
	assert.equal(edit.editQualityLevel, "Level21");
	assert.deepEqual(rendering("global_settings_tree"), edit);
	assert.equal(rendering("edit_points_identity2"), undefined);
	assert.equal(rendering("docs_edit_session"), undefined);
	assert.equal(rendering("global_settings_tree", true), undefined);
});

test("a probe recorded in a Studio play test's client runs under its top bar's 58 px inset, a server's and a rendered one's as before", () => {
	const profile = args => { const at = args.indexOf("--client-profile"); return at < 0 ? null : args[at + 1]; };
	// (recording parity/gui_objects_at_position_plain: a ScreenGui's own GetGuiObjectsAtPosition takes the point inset included)
	assert.equal(profile(rEngineRun("gui_objects_at_position_plain", os.tmpdir()).args), STUDIO_PLAY_PROFILE);
	assert.equal(JSON.parse(STUDIO_PLAY_PROFILE).device.topbarInset, 58);
	assert.equal(JSON.parse(profile(rEngineRun("gui_objects_at_position_plain", os.tmpdir(), true).args) ?? "{}").device, undefined, "a server has no top bar");
	// (a play test's place was never published, on either side: recordings stores_sync)
	assert.equal(JSON.parse(STUDIO_PLAY_PROFILE).game.published, false);
	assert.deepEqual(JSON.parse(profile(rEngineRun("stand_ins", os.tmpdir(), true).args)).web.badges, {});
	assert.equal(JSON.parse(profile(rEngineRun("stores_sync", os.tmpdir(), true).args)).game.published, false);
	assert.notEqual(profile(rEngineRun("gui_objects_at_position", os.tmpdir()).args), STUDIO_PLAY_PROFILE, "device=desktop rendered keeps its profile");
	// (a rendered recording whose client had no top bar runs without its inset; the others keep it)
	assert.equal(profile(rEngineRun("path2d_layout", os.tmpdir()).args), RENDERED_NO_TOPBAR_PROFILE);
	assert.equal(profile(rEngineRun("camera_steps", os.tmpdir()).args), RENDERED_PROFILE);
});

test("only the synthetic play player's printed id takes the recording's alias", () => {
	const server = rEngineRun("text_filter", os.tmpdir(), true).args;
	const profile = server[server.indexOf("--client-profile") + 1];
	const id = JSON.parse(profile).identity.userId;
	assert.ok(Number.isSafeInteger(id) && id > 1);
	assert.equal(id, JSON.parse(STUDIO_PLAY_PROFILE).identity.userId);
	const line = `0 1 +${id} -${id} "${id}.0" ${id}x 9${id} ${id}7 ${id + 1}`;
	const recorded = `0 1 +0 -${id} "0.0" 0x 9${id} ${id}7 ${id + 1}`;
	assert.equal(playPrint(line, profile), recorded);
	assert.equal(playPrint(line, STUDIO_PLAY_PROFILE), recorded);
	for (const other of [null, "desktop", RENDERED_PROFILE, JSON.stringify({ identity: { userId: id } })]) {
		assert.equal(playPrint(line, other), line);
	}
});

test("a server can start after the first character, with services loaded on demand, independently of the client", () => {
	const server = rEngineRun("service_access", os.tmpdir(), true);
	const client = rEngineRun("service_access", os.tmpdir());
	const profile = run => run.args[run.args.indexOf("--client-profile") + 1];
	const options = JSON.parse(profile(server));
	assert.equal(options.game.studioServerPreloads, false);
	assert.equal(options.game.published, false);
	assert.equal(playPrint(String(options.identity.userId), profile(server)), "0");
	assert.equal(server.text.split("\n")[0], "return function(Context) do local p = Context.Join() if not p.Character then p.CharacterAdded:Wait() end end");
	assert.equal(client.text.split("\n")[0], "return function(Context)");
	assert.equal(profile(client), STUDIO_PLAY_PROFILE);
	assert.equal(JSON.parse(profile(rEngineRun("starting_tree", os.tmpdir(), true))).game.studioServerPreloads, undefined);
});

test("a probe recorded in a Studio play test's server has the test's one player in it", () => {
	const first = run => run.text.split("\n")[0];
	assert.equal(first(rEngineRun("stores_sync", os.tmpdir(), true)), "return function(Context) Context.Join()");
	assert.equal(first(rEngineRun("stores_sync", os.tmpdir())), "return function(Context)");
	assert.equal(first(rEngineRun("docs_moon_direction", os.tmpdir(), true)), "return function(Context)", "a server our own automation tool ran had nobody in it");
});

test("a rendered probe runs at its recording's device scale: the header's, a Studio play test's 1.5, else 1", () => {
	const scale = name => { const args = rEngineRun(name, os.tmpdir()).args, at = args.indexOf("--scale"); return at < 0 ? null : args[at + 1]; };
	assert.equal(scale("gui_objects_at_position"), "1.5", "its header says so");
	assert.equal(scale("path2d_layout"), "1", "its header says so");
	assert.equal(scale("gui_layout"), "1.5", "a Studio play test's client whose header names no scale");
	assert.equal(scale("camera_steps"), "1", "a client of its own on a display of scale 1");
	assert.equal(scale("part_world"), null, "not a rendered probe");
});

test("a top-bar probe recorded in a Studio play test's client runs under that client's profile; a gamepad-only one keeps its own", () => {
	const profile = args => { const at = args.indexOf("--client-profile"); return at < 0 ? null : args[at + 1]; };
	// (recording parity/topbar_inset/2026-12-18-210718-b68e90: the play client's bar reads TopbarInset 164,0,1920,58)
	assert.equal(profile(rEngineRun("topbar_inset", os.tmpdir()).args), STUDIO_PLAY_PROFILE);
	assert.equal(profile(rEngineRun("topbar_gamepad", os.tmpdir()).args), TOPBAR_GAMEPAD_PROFILE, "the capture command presses no gamepad");
});

test("the Studio message probe enables TextChatService and the legacy probe keeps the default", () => {
	const messages = rEngineRun("studio_text_chat_messages", os.tmpdir()).args;
	const legacy = rEngineRun("studio_text_chat_legacy", os.tmpdir()).args;
	assert.equal(path.basename(messages[messages.indexOf("--rojo") + 1]), "text-chat.project.json");
	assert.ok(messages.includes("--snapshot"));
	assert.ok(legacy.includes("--roots"));
});

test("a probe recorded in a Studio play test's client or server steps 240 frames a second; other sides keep r-engine's step", () => {
	const fps = args => { const at = args.indexOf("--fps"); return at < 0 ? null : Number(args[at + 1]); };
	// (recording parity/deferred_points: legacy wait and the frame phases read what steps of 1/240 s give)
	assert.equal(fps(rEngineRun("deferred_points", os.tmpdir()).args), STUDIO_PLAY_FPS);
	assert.equal(STUDIO_PLAY_FPS, 240);
	assert.equal(fps(rEngineRun("stores_sync", os.tmpdir(), true).args), STUDIO_PLAY_FPS, "a Studio play test's server steps 240 too");
	assert.equal(fps(rEngineRun("docs_moon_direction", os.tmpdir(), true).args), null, "a server our own automation tool ran keeps r-engine's step");
	assert.equal(fps(rEngineRun("docs_text_channel", os.tmpdir()).args), null, "a client probe written from the docs keeps r-engine's step");
	// (a probe of the enabled chat service opens the place that has it on)
	const chat = rEngineRun("docs_text_channel", os.tmpdir()).args;
	assert.equal(path.basename(chat[chat.indexOf("--rojo") + 1]), "text-chat.project.json");
	// (and it opens the recording's bare place, on both sides)
	const bare = (args) => args.includes("--snapshot") && path.basename(args[args.indexOf("--snapshot") + 1]) === "bare.rbxlx";
	assert.ok(bare(rEngineRun("deferred_points", os.tmpdir()).args) && bare(rEngineRun("stores_sync", os.tmpdir(), true).args), "a Studio play test's place");
	assert.ok(bare(rEngineRun("edit_points", os.tmpdir()).args), "an Edit session recorded with Deferred signals");
	assert.ok(!bare(rEngineRun("docs_moon_direction", os.tmpdir(), true).args) && !bare(rEngineRun("docs_text_channel", os.tmpdir()).args), "no other probe's");
});

test("only the first paired header sets the input options", () => {
	assert.deepEqual(loopbackWords("  -- parity: loopback\tplayer-scripts\r\n-- parity: keys"), ["loopback", "player-scripts"]);
	assert.deepEqual(loopbackWords("-- parity: loopback\n-- parity: player-scripts"), ["loopback"]);
	assert.deepEqual(loopbackWords("print('-- parity: keys')"), []);
});

test("a paired probe can request the player scripts without keyboard, mouse or physics", () => {
	const { args } = rEngineRunLoopback("player_chatted_legacy", os.tmpdir());
	const profiles = args.flatMap((arg, i) => arg === "--client-profile" ? [JSON.parse(args[i + 1])] : []);
	assert.deepEqual(profiles, [{ playerScripts: true }]);
	assert.ok(!args.includes("--mouse") && !args.includes("--physics"));
	assert.ok(!rEngineRunLoopback("player_chatted", os.tmpdir()).args.includes("--client-profile"));
});

test("an online, signed-out capture runs with a guest and an empty account directory", () => {
	const scratch = os.tmpdir();
	const profiles = name => {
		const { args } = rEngineRunLoopback(name, scratch);
		return args.flatMap((arg, i) => arg === "--client-profile" ? [JSON.parse(args[i + 1])] : []);
	};
	assert.deepEqual(profiles("player_friends"), [{ identity: { userId: 0 }, web: { users: {} } }]);
	assert.ok(profiles("player_friends_refused").every(profile => !profile.web));
});

test("the paired character spawn probe stands on the captured floor", t => {
	const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-floor-"));
	t.after(() => fs.rmSync(scratch, { recursive: true, force: true }));
	for (const name of ["character_spawn"]) {
		const { args } = rEngineRunLoopback(name, scratch);
		const project = args.indexOf("--rojo");
		assert.notEqual(project, -1, name);
		const floor = JSON.parse(fs.readFileSync(args[project + 1], "utf8")).tree.Workspace.Baseplate;
		assert.equal(floor.$className, "Part");
		assert.equal(floor.$properties.Anchored, true);
		assert.deepEqual(floor.$properties.Size, [512, 4, 512]);
		assert.deepEqual(floor.$properties.Position, [0, -2, 0]);
	}
});

test("a recording that ends in its probe's own error, or holds nothing else, is no expected output", () => {
	const nil = "RBXHelpCommand error @28: attempt to index nil with 'WaitForChild'";
	assert.match(recordingFault(["a 1", "probe-error @49: attempt to iterate over a nil value"]), /raised.*probe-error @49/);
	assert.match(recordingFault(["server: a 1", "client: a 1", "client: probe-error Callback OnAdded already assigned"]), /raised/);
	assert.match(recordingFault(["client2: probe-error x"]), /raised/);
	assert.match(recordingFault(["channels error @18: attempt to index nil with 'WaitForChild'", nil]), /every line is the probe's own error/);
	// (a refused step, or a nil, on a line of its own among answers is what a guarded probe prints)
	assert.equal(recordingFault(["a 1", "from-RenderStepped error RenderStepped event can only be used from local scripts"]), null);
	assert.equal(recordingFault(["a 1", nil]), null);
	assert.equal(recordingFault(["prints probe-error inside a line"]), null);
	assert.equal(recordingFault([]), null);
});

test("no expected file is a recording of its probe's own error", () => {
	const expected = path.join(path.dirname(fileURLToPath(import.meta.url)), "expected");
	const faults = [];
	const answers = new Set(Object.keys(ERROR_IS_THE_ANSWER));
	for (const side of ["client", "server", "loopback"]) {
		const folder = side === "client" ? expected : path.join(expected, side);
		for (const file of fs.readdirSync(folder).filter(name => name.endsWith(".txt"))) {
			// (every recorded line, the ones a "# not compared:" header names too)
			const lines = fs.readFileSync(path.join(folder, file), "utf8").trimEnd().split(/\r?\n/).filter(line => !line.startsWith("# "));
			const fault = recordingFault(lines);
			const key = `${side}/${file.slice(0, -4)}`;
			if (fault && !answers.delete(key)) faults.push(`${key}: ${fault}`);
		}
	}
	assert.deepEqual(faults, [], "record these probes again");
	assert.deepEqual([...answers], [], "ERROR_IS_THE_ANSWER names recordings that need no exception: take them out");
});

test("--capture writes no recording that stopped at its probe's own error, and keeps the file there was", () => {
	const root = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-stopped-"));
	const here = path.join(root, "tools", "parity");
	const source = path.dirname(fileURLToPath(import.meta.url));
	try {
		for (const folder of ["animations", "expected/server", "probes", "../release"]) fs.mkdirSync(path.join(here, folder), { recursive: true });
		for (const file of ["run.mjs", "studio-play.json", "studio-edit.json", "capture-command.mjs", "prelude.luau", "image-ids.json", ...runnerModules]) fs.copyFileSync(path.join(source, file), path.join(here, file));
		fs.cpSync(path.join(source, "..", "parity-page"), path.join(root, "tools", "parity-page"), { recursive: true });
		const file = name => path.join(here, "expected", "server", `${name}.txt`);
		for (const name of ["stops", "ends"]) {
			fs.writeFileSync(path.join(here, "probes", `${name}.luau`), 'print("a")\n');
			fs.writeFileSync(file(name), "# engine: before\nbefore\n");
		}
		// (a capture command that answers with these lines)
		const command = path.join(root, "command.mjs");
		fs.writeFileSync(command, `import fs from "node:fs";
const lines = { stops: ["a", "probe-error @2: attempt to call a nil value"], ends: ["a", "b"] };
const probes = Object.fromEntries(JSON.parse(fs.readFileSync(process.argv[2], "utf8")).map(({ name }) => [name, process.env.PARITY_TEST_FAILS ? { ok: false, error: "no session" } : { ok: true, lines: lines[name] }]));
fs.writeFileSync(process.argv[3], JSON.stringify({ engine: "after", date: "2026-12-25", probes }));
`);
		const ran = spawnSync(process.execPath, [path.join(here, "run.mjs"), "--server", "--capture", "stops", "ends"], { encoding: "utf8", env: { ...process.env, R_ENGINE_PARITY_CAPTURE: `"${process.execPath}" "${command}"` } });
		assert.match(ran.stderr, /^parity: stops: not written: the probe raised/m, ran.stderr);
		assert.equal(ran.status, 1);
		assert.equal(fs.readFileSync(file("stops"), "utf8"), "# engine: before\nbefore\n");
		assert.equal(fs.readFileSync(file("ends"), "utf8"), "# engine: after\n# captured: 2026-12-25\na\nb\n");
		// (a command that ends well without a probe's lines leaves the old file, and the run is no success)
		const none = spawnSync(process.execPath, [path.join(here, "run.mjs"), "--server", "--capture", "ends"], { encoding: "utf8", env: { ...process.env, PARITY_TEST_FAILS: "1", R_ENGINE_PARITY_CAPTURE: `"${process.execPath}" "${command}"` } });
		assert.match(none.stderr, /^parity: ends: not captured \(no session\)/m);
		assert.equal(none.status, 1);
	} finally {
		fs.rmSync(root, { recursive: true, force: true });
	}
});

test("--capture leaves out a probe captured by hand, a paired one too, and keeps its file", () => {
	const root = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-by-hand-"));
	const here = path.join(root, "tools", "parity");
	const source = path.dirname(fileURLToPath(import.meta.url));
	try {
		for (const folder of ["animations", "expected/loopback", "probes/loopback", "../release"]) fs.mkdirSync(path.join(here, folder), { recursive: true });
		for (const file of ["run.mjs", "studio-play.json", "studio-edit.json", "capture-command.mjs", "prelude.luau", "loopback.luau", "image-ids.json", ...runnerModules]) fs.copyFileSync(path.join(source, file), path.join(here, file));
		fs.cpSync(path.join(source, "..", "parity-page"), path.join(root, "tools", "parity-page"), { recursive: true });
		// (a capture command that notes what it is asked for)
		const command = path.join(root, "command.mjs");
		const asked = path.join(root, "asked.json");
		fs.writeFileSync(command, `import fs from "node:fs";
const names = JSON.parse(fs.readFileSync(process.argv[2], "utf8")).map(({ name }) => name);
fs.writeFileSync(${JSON.stringify(asked)}, JSON.stringify(names));
fs.writeFileSync(process.argv[3], JSON.stringify({ engine: "after", date: "2026-12-25", probes: Object.fromEntries(names.map(name => [name, { ok: true, lines: ["a"] }])) }));
`);
		for (const paired of [false, true]) {
			const folder = paired ? ["loopback"] : [];
			const file = name => path.join(here, "expected", ...folder, `${name}.txt`);
			// (each set has the other's probe of that name without the word: a set is read from its own folder)
			for (const name of ["by_hand", "by_command"]) {
				const hand = other => (name === "by_hand") !== other ? " capture=hand" : "";
				fs.writeFileSync(path.join(here, "probes", `${name}.luau`), `-- parity: clips${hand(paired)}\nprint("a")\n`);
				fs.writeFileSync(path.join(here, "probes", "loopback", `${name}.luau`), `-- parity: loopback web${hand(!paired)}\n--- server\nprint("a")\n--- client\n`);
				fs.writeFileSync(file(name), "# engine: before\nbefore\n");
			}
			const run = (...names) => {
				fs.rmSync(asked, { force: true });
				return spawnSync(process.execPath, [path.join(here, "run.mjs"), ...(paired ? ["--loopback"] : []), "--capture", ...names], { encoding: "utf8", env: { ...process.env, R_ENGINE_PARITY_CAPTURE: `"${process.execPath}" "${command}"` } });
			};
			const every = run();
			assert.match(every.stderr, /^parity: by_hand: captured in a Studio play test by hand, left out/m, every.stderr);
			assert.equal(every.status, 0, every.stderr);
			assert.deepEqual(JSON.parse(fs.readFileSync(asked, "utf8")), ["by_command"]);
			assert.equal(fs.readFileSync(file("by_hand"), "utf8"), "# engine: before\nbefore\n");
			assert.equal(fs.readFileSync(file("by_command"), "utf8"), "# engine: after\n# captured: 2026-12-25\na\n");
			// (named, it is left out as well, and then there is nothing to ask the command for)
			assert.equal(run("by_hand").status, 0);
			assert.equal(fs.existsSync(asked), false);
			assert.equal(fs.readFileSync(file("by_hand"), "utf8"), "# engine: before\nbefore\n");
		}
	} finally {
		fs.rmSync(root, { recursive: true, force: true });
	}
});

// P.scriptKey (prelude.luau): the class, the RunContext's name, the FNV-1a hash and the length of the three
function scriptKey(className, source, runContext) {
	const text = Buffer.from(`${className}\0${runContext ?? ""}\0${source}`, "utf8");
	let hash = 2166136261;
	for (const byte of text) hash = Math.imul(hash ^ byte, 16777619) >>> 0;
	return `${className}${runContext ? `.${runContext}` : ""}-${hash.toString(16).padStart(8, "0")}-${text.length}`;
}

test("a paired probe with no expected file fails the run, which names the file; a client probe waits for its recording", () => {
	// (run.mjs in a folder of its own, with a paired and a client probe nothing was recorded for. What runs them does not matter:
	// with no r-engine built, node stands in for it and prints nothing a probe would)
	const root = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-missing-"));
	const here = path.join(root, "tools", "parity");
	const source = path.dirname(fileURLToPath(import.meta.url));
	try {
		for (const folder of ["animations", "clips", "expected/loopback", "probes/loopback", "../release"]) fs.mkdirSync(path.join(here, folder), { recursive: true });
		for (const file of ["run.mjs", "studio-play.json", "studio-edit.json", "capture-command.mjs", "prelude.luau", "loopback.luau", "image-ids.json", ...runnerModules]) fs.copyFileSync(path.join(source, file), path.join(here, file));
		// (and what run.mjs reads a recording's source with: the whole folder, since collect.mjs loads other files of it)
		fs.cpSync(path.join(source, "..", "parity-page"), path.join(root, "tools", "parity-page"), { recursive: true });
		for (const file of ["known.json", "known-loopback.json"]) fs.writeFileSync(path.join(here, file), "{}\n");
		fs.writeFileSync(path.join(here, "probes", "waits.luau"), 'print("a client")\n');
		fs.writeFileSync(path.join(here, "probes", "loopback", "waits.luau"), '-- parity: loopback seconds=5\n--- server\nP.player()\nprint("a server")\n--- client\nprint("a client")\n');
		// A temporary folder can be reached through a link, as /var is on macOS.
		const linked = path.join(root, "linked");
		fs.symlinkSync(here, linked, process.platform === "win32" ? "junction" : "dir");
		const run = (...args) => spawnSync(process.execPath, [path.join(linked, "run.mjs"), "--r-engine", rEngine || process.execPath, ...args, "waits"], { encoding: "utf8", env: { ...process.env, R_INTERFACE_STATE_DIR: path.join(root, "state") } });
		const paired = run("--loopback");
		assert.match(paired.stdout, /^waits +no expected output/m, paired.stderr);
		assert.match(paired.stdout, /^ +no expected file: tools\/parity\/expected\/loopback\/waits\.txt\b/m);
		assert.match(paired.stdout, /^total +FAIL/m);
		assert.equal(paired.status, 1, "tests/parity.rs fails it too");
		const client = run();
		assert.match(client.stdout, /^waits +no expected output/m, client.stderr);
		assert.doesNotMatch(client.stdout, /no expected file/);
		assert.equal(client.status, 0);
		// (recorded, the paired probe is compared as any other)
		fs.writeFileSync(path.join(here, "expected", "loopback", "waits.txt"), "server: a server\nclient: a client\n");
		const recorded = run("--loopback");
		assert.doesNotMatch(recorded.stdout, /no expected/);
		if (rEngine) assert.equal(recorded.status, 0, recorded.stdout);
	} finally {
		fs.rmSync(root, { recursive: true, force: true });
	}
});

test("a sources probe runs at a game script's identity in the templates' place, whose templates are disabled and named by their text", () => {
	const names = sourcesProbes();
	assert.ok(names.length > 0);
	for (const name of names) {
		const { args } = rEngineRun(name, os.tmpdir());
		assert.equal(args[args.indexOf("--rojo") + 1], SOURCES_PROJECT, name);
		assert.ok(!args.includes("--roots") && !args.includes("--identity"), `${name}: ${args.join(" ")}`);
		const server = rEngineRun(name, os.tmpdir(), true).args;
		assert.equal(server[server.indexOf("--rojo") + 1], SOURCES_PROJECT, `${name} as a server`);
	}
	const tree = JSON.parse(fs.readFileSync(SOURCES_PROJECT, "utf8")).tree;
	// (the server captures' place has loadstring on: run.mjs runs a server with --load-string)
	assert.equal(tree.ServerScriptService.$properties.LoadStringEnabled, true);
	const templates = Object.entries(tree.ReplicatedStorage.ParitySources).filter(([key]) => !key.startsWith("$"));
	assert.ok(templates.length > 0);
	for (const [key, node] of templates) {
		const { Source, Disabled, RunContext } = node.$properties;
		assert.equal(key, scriptKey(node.$className, Source, RunContext), "a template's name is its text's");
		// (a template never runs where it is: a Script whose RunContext is Client runs in ReplicatedStorage)
		assert.equal(Disabled, node.$className === "ModuleScript" ? undefined : true, key);
	}
});

const rEngine = process.env.R_ENGINE_TEST_BINARY;

// The release smoke checks the whole checkout for writes while these tests run the checkout's binary.
function redirectState(root) {
	const previous = process.env.R_INTERFACE_STATE_DIR;
	process.env.R_INTERFACE_STATE_DIR = path.join(root, "state");
	return () => {
		if (previous === undefined) delete process.env.R_INTERFACE_STATE_DIR;
		else process.env.R_INTERFACE_STATE_DIR = previous;
	};
}

test("paired keyboard input commits text only at an editable caret and preserves its byte offsets", { skip: !rEngine }, t => {
	const root = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-keys-"));
	t.after(redirectState(root));
	t.after(() => fs.rmSync(root, { recursive: true, force: true }));
	const run = rEngineRunLoopback("textbox_no_caret", root);
	assert.ok(run.args.includes("--mouse"));
	assert.equal(run.args[run.args.indexOf("--physics") + 1], "on");
	const profiles = run.args.flatMap((arg, i) => arg === "--client-profile" ? [JSON.parse(run.args[i + 1])] : []);
	assert.deepEqual(profiles, [{ device: { draws: false } }, { playerScripts: true }]);
	const driver = fs.readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "keys.luau"), "utf8");
	assert.ok(run.text.includes(driver));
	assert.ok(!rEngineRunLoopback("input_action_modifiers", root).text.includes(driver));
	run.text = `return { Server = function() end, Client = function(Context)
${driver}
	local Gui = Instance.new("ScreenGui", game.Players.LocalPlayer.PlayerGui)
	local Box = Instance.new("TextBox", Gui)
	Box.ClearTextOnFocus, Box.Text = false, "ábcd"
	Box:CaptureFocus()
	local function Type(S)
		local Request = Instance.new("Folder")
		Request.Name = "ParityKey\\t1\\ttext\\t" .. S
		Request.Parent = game:GetService("ReplicatedStorage")
		repeat task.wait() until Request.Name == "ParityKeyDone"
		Request:Destroy()
		print(Box.Text, Box.CursorPosition, Box.SelectionStart)
	end
	Box.CursorPosition, Box.SelectionStart = 5, 3
	Type("é")
	Box.TextEditable = false
	Type("z")
	Box.TextEditable, Box.CursorPosition = true, -1
	Type("w")
	print("@done")
end }`;
	const [result] = runBatch(rEngine, [run]);
	assert.deepEqual(result.errors, []);
	assert.deepEqual(result.lines, ["áéd 5 -1", "áéd 5 -1", "áéd -1 -1"]);
	assert.ok(fs.readdirSync(path.join(root, "state", "record")).length > 0, "the keyboard probe's module list belongs in its own state folder");
});

test("the templates' place holds what the sources probes make now (node tools/parity/sources.mjs)", { skip: rEngine ? false : "R_ENGINE_TEST_BINARY names no r-engine" }, () => {
	const root = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-sources-test-"));
	const restoreState = redirectState(root);
	try {
		const { text, problems } = sourcesProject(rEngine);
		assert.deepEqual(problems, []);
		assert.equal(fs.readFileSync(SOURCES_PROJECT, "utf8").replace(/\r\n/g, "\n"), text, "run node tools/parity/sources.mjs");
	} finally {
		restoreState();
		fs.rmSync(root, { recursive: true, force: true });
	}
});

test("a profile field an engine doesn't know is left out of its runs, and nothing else is", () => {
	const field = unknownField("r-engine exited 1: r-engine run: client profile inline: game.published is not a client profile field (the fields there: placeId, gameId)");
	assert.deepEqual(field, ["game", "published"]);
	assert.equal(unknownField('client profile inline: game.placeId: expected a number, got "x"'), undefined);
	assert.equal(unknownField(undefined), undefined);
	const profile = JSON.stringify({ device: { topbarInset: 58 }, game: { placeId: 5, published: false } });
	const args = ["--seconds", "300", "--client-profile", profile, "--fps", "240"];
	assert.deepEqual(withoutFields(args, [field]), args.with(3, JSON.stringify({ device: { topbarInset: 58 }, game: { placeId: 5 } })));
	assert.deepEqual(withoutFields(args, [["data", "stores"]]), args);
	assert.equal(withoutFields(args, undefined), args);
	const preset = ["--client-profile", "phone"];
	assert.equal(withoutFields(preset, [field]), preset);
});

function checkPreloadFixtures(scratch) {
	const sources = (server, real) => {
		const { args } = rEngineRun("studio_preload_properties", scratch, server, real);
		return args[args.indexOf("--animations") + 1].split(";");
	};
	const file = (paths, name) => paths.map(dir => path.join(dir, name)).find(p => fs.existsSync(p));
	for (const server of [false, true]) {
		const local = sources(server, false);
		const actual = sources(server, true);
		for (const name of ["2903918852.mesh", "7430070991.mesh"]) {
			assert.ok(file(local, name));
			assert.equal(file(actual, name), undefined);
		}
		for (const name of ["1266170131.png", "4965945816.png"]) {
			const image = file(local, name);
			if (server) assert.equal(image, undefined);
			else assert.equal(fs.readFileSync(image).subarray(1, 4).toString(), "PNG");
			assert.equal(file(actual, name), undefined);
		}
		for (const name of ["987654321012351.png", "987654321012352.png", "987654321012353.mesh"]) assert.equal(file(local, name), undefined);
	}
}

test("a physics recording specifies at most one clock, separate from a free body's measured first impulse", () => {
	assert.equal(recordedWorldPhase([]), undefined);
	for (const phase of ["0", "1", "2", "3"]) {
		const header = "# physics world phase: " + phase;
		assert.equal(recordedWorldPhase([header]), phase);
		assert.throws(() => recordedWorldPhase([header, header]), /physics world phase/);
	}
	for (const value of ["", "4", "-1", "03", "1.5"]) {
		assert.throws(() => recordedWorldPhase(["# physics world phase: " + value]), /physics world phase/);
	}
	const env = { R_ENGINE_PHYSICS_WORLD_PHASE: "2", R_ENGINE_PHYSICS_BIRTH_TICKS: "7" };
	const replay = runEnvironment(env, "0");
	assert.equal(replay.R_ENGINE_PHYSICS_WORLD_PHASE, "0");
	assert.ok(!("R_ENGINE_PHYSICS_BIRTH_TICKS" in replay));
	assert.equal(runEnvironment(env).R_ENGINE_PHYSICS_WORLD_PHASE, "2");
	assert.equal(env.R_ENGINE_PHYSICS_BIRTH_TICKS, "7");
});

test("probes read from one batch as from a process each, and the batch writes no file", { skip: rEngine ? false : "R_ENGINE_TEST_BINARY names no r-engine" }, () => {
	const root = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-test-"));
	const [batchScratch, aloneScratch] = [path.join(root, "batch"), path.join(root, "alone")];
	for (const folder of [batchScratch, aloneScratch]) fs.mkdirSync(folder);
	const restoreState = redirectState(root);
	try {
		const fall = rEngineRun("studio_stepping_adaptive", batchScratch);
		assert.equal(fall.worldPhase, "3");
		assert.equal(rEngineRun("studio_stepping_default", batchScratch).worldPhase, "3");
		assert.equal(rEngineRun("studio_stepping_fixed", batchScratch).worldPhase, undefined);
		assert.equal(rEngineRun("studio_stepping_default", batchScratch, true).worldPhase, undefined);
		const clocks = ["3", "0", "1", "2", "3", "0", "2", "1"];
		const jobs = clocks.map(worldPhase => ({
			...fall, worldPhase,
			text: "return function(Context) print(math.round(workspace.DistributedGameTime * 240) % 4) print('@done') end",
		}));
		const batchedClocks = runBatch(rEngine, jobs);
		assert.deepEqual(batchedClocks.map(result => result.lines), clocks.map(phase => [phase]));
		// api_stepping_series_adaptive and _default, with four slots in the first frame.
		const slow = ["240 Hz and 60 Hz", "another and 60 Hz", "another and 60 Hz", "60 Hz"];
		const falls = clocks.map(worldPhase => ({
			...(worldPhase === "1" ? rEngineRun("studio_stepping_default", batchScratch) : fall),
			worldPhase,
		}));
		const resultsByPhase = runBatch(rEngine, falls);
		for (const [i, result] of resultsByPhase.entries()) {
			for (const kind of ["from rest", "hinged pair"]) {
				assert.ok(result.lines.includes(`${kind} falling slower than 50 ${slow[clocks[i]]}`));
			}
		}
		assert.deepEqual(runBatch(rEngine, [{ ...jobs[0], harness: path.join(aloneScratch, "clock.luau") }])[0].lines, ["3"]);
		checkPreloadFixtures(root);
		// The first probe with each option that changes a run's arguments, and three with none. (Not the script timeout's:
		// its probe spends 17 s in timeouts, and tests/parity.rs holds it, as a batch's job, to what a client printed.)
		const names = probeNames();
		const chosen = new Set(names.filter(name => Object.keys(probeOptions(name)).length === 0).slice(0, 3));
		for (const wanted of [options => options.identity === "4", options => options.studio === "false", options => options.context === "edit", options => options.flag, options => options.topbar, options => options.sources]) {
			const name = names.find(candidate => wanted(probeOptions(candidate)));
			if (name) chosen.add(name);
		}
		assert.ok(chosen.size >= 4, `probes with options to run: ${[...chosen].join(", ")}`);
		const runs = Object.fromEntries([...chosen].map(name => [name, rEngineRun(name, batchScratch)]));
		// (a run whose arguments r-engine refuses: its job has no summary, so it is read from a process of its own)
		runs["refused-arguments"] = { harness: path.join(batchScratch, "refused-arguments.luau"), text: "return function() end\n", seconds: 300, args: ["--roots", path.join(batchScratch, "empty"), "--seconds", "soon"] };
		const batched = runBatch(rEngine, runs);
		assert.deepEqual(fs.readdirSync(batchScratch).sort(), ["empty", "refused-arguments.luau"], "the batch wrote no harness; the refused run's own process did");
		for (const name of chosen) {
			const alone = runInREngine(name, rEngine, aloneScratch);
			assert.deepEqual(batched[name], alone, name);
			assert.deepEqual(alone.errors, [], `${name} finished`);
			assert.ok(alone.lines.length > 0, `${name} printed`);
		}
		assert.deepEqual(batched["refused-arguments"].lines, []);
		assert.match(batched["refused-arguments"].errors[0], /^r-engine exited 1: .*--seconds/);

		// Duplicate explicit probe names passed as an array must each execute and keep their own results.
		const first = [...chosen][0];
		const dupRuns = [rEngineRun(first, batchScratch), rEngineRun(first, batchScratch)];
		const dupResults = runBatch(rEngine, dupRuns);
		assert.equal(dupResults.length, 2, "duplicate probe entries are preserved");
		assert.deepEqual(dupResults[0], dupResults[1]);
		assert.deepEqual(dupResults[0], batched[first]);

		// A job exceeding its per-job output cap inside --batch is rejected cleanly and falls back to runAlone.
		const empty = path.join(batchScratch, "empty");
		const loudRun = {
			harness: path.join(batchScratch, "loud.luau"),
			text: "return function() for i = 1, 20 do print(string.rep('x', 1024)) end print(math.round(workspace.DistributedGameTime * 240) % 4) print('@done') end\n",
			seconds: 5,
			args: ["--roots", empty, "--physics", "on", "--seconds", "5", "--max-output-bytes", "4096"],
		};
		const quietRun = {
			harness: path.join(batchScratch, "quiet.luau"),
			text: "return function() print('ok') print('@done') end\n",
			seconds: 5,
			args: ["--roots", empty, "--seconds", "5"],
		};
		const capped = runBatch(rEngine, [{ ...loudRun, worldPhase: "3" }, { ...quietRun, worldPhase: "3" }]);
		assert.equal(capped.length, 2);
		assert.deepEqual(capped[1].lines, ["ok"]);
		assert.equal(capped[0].lines.length, 21, "capped batch job fell back to one-shot runAlone");
		assert.equal(capped[0].lines.at(-1), "3", "the recorded clock survived the output cap");

		// An independent per-probe wall-clock deadline fires even with `--script-timeout 0` (so one stuck probe cannot
		// hang the batch and sibling probes still return from the batch).
		const hungRun = {
			harness: path.join(batchScratch, "hung.luau"),
			text: "return function() while true do end end\n",
			seconds: 5,
			args: ["--roots", empty, "--seconds", "5", "--script-timeout", "0", "--max-wall-seconds", "0.35"],
		};
		// (a run in a process of its own writes its harness: the sibling has none, so the batch ended by the probe's cap and was read)
		const wallRes = runBatch(rEngine, [hungRun, quietRun]);
		assert.ok(!fs.existsSync(quietRun.harness), "per-probe wall-clock cap aborted hung batch job, and its sibling was read from the batch");
		assert.deepEqual(wallRes[1].lines, ["ok"]);
		assert.ok(wallRes[0].errors.length > 0, "hung probe reports failure after fallback");

		// Supervisor wall-clock timeout on the batched `spawnSync` kills a slow batch process and falls back to runAlone.
		const prevTimeout = process.env.R_ENGINE_BATCH_TIMEOUT_MS;
		process.env.R_ENGINE_BATCH_TIMEOUT_MS = "150";
		try {
			const slowBatch = {
				harness: path.join(batchScratch, "slow.luau"),
				text: "return function() print('recovered') print('@done') end\n",
				seconds: 5,
				args: ["--roots", empty, "--seconds", "5"],
			};
			const supRes = runBatch(rEngine, [hungRun, slowBatch]);
			assert.ok(fs.existsSync(slowBatch.harness), "supervisor timeout killed the batch before the hung probe's cap could end it");
			assert.deepEqual(supRes[1].lines, ["recovered"], "non-hung probe succeeded via runAlone fallback");
		} finally {
			if (prevTimeout === undefined) delete process.env.R_ENGINE_BATCH_TIMEOUT_MS;
			else process.env.R_ENGINE_BATCH_TIMEOUT_MS = prevTimeout;
		}

		// A run in a process of its own that never ends (no cap of its own: `--max-wall-seconds 0`) is stopped by this
		// process and reported as failed. Before, the one-shot fallback had no timeout and held its caller for ever.
		const prevAlone = process.env.R_ENGINE_RUN_TIMEOUT_MS;
		process.env.R_ENGINE_RUN_TIMEOUT_MS = "1500";
		try {
			const endless = { ...hungRun, harness: path.join(batchScratch, "endless.luau"), args: ["--roots", empty, "--seconds", "5", "--script-timeout", "0", "--max-wall-seconds", "0"] };
			const [stopped] = runBatch(rEngine, [endless]);
			assert.deepEqual(stopped.lines, []);
			assert.match(stopped.errors.join("\n"), /did not end within 1\.5 s on the clock and was stopped/);
		} finally {
			if (prevAlone === undefined) delete process.env.R_ENGINE_RUN_TIMEOUT_MS;
			else process.env.R_ENGINE_RUN_TIMEOUT_MS = prevAlone;
		}
	} finally {
		restoreState();
		fs.rmSync(root, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
	}
});
