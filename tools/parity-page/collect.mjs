#!/usr/bin/env node
// r-engine's parity data for the parity page (README.md here), from what CI's parity tests wrote with R_ENGINE_PARITY_RECORDS
// set: probes-client.json, probes-server.json and probes-loopback.json (tests/parity.rs) and the physics scoreboard
// in physics/ (tests/physics.rs: tools/physics/run.mjs --ci --out). The probes' records make Script API and Networking.
//
//   node tools/parity-page/collect.mjs --records <dir> --out <parity.json> [--results <results.json>]
//     [--repo <owner/name>] [--commit <sha>]
//
// Every case ends in one of the page's states, and one that isn't measured gives a reason from states.mjs's list (FORMAT.md).
//
// --results writes each probe's results (its expected lines and the ones r-engine printed differently, which the probe
// records carry) for build.mjs's results pages. --repo and --commit default to CI's GITHUB_REPOSITORY and GITHUB_SHA.
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { SCHEMA } from './render.mjs';
import { automationNote, hidesState, notMeasured, parseNotMeasured } from './states.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const PARITY = 'tools/parity';
const PHYSICS = 'tools/physics';

const read = (file) => JSON.parse(readFileSync(file, 'utf8'));
const text = (rel) => readFileSync(join(ROOT, rel), 'utf8');

// The Studio versions (major.minor) the expected files of a set were captured on, from their `# engine:` headers
function versions(files) {
	const found = new Set();
	for (const rel of files) {
		const match = /^# engine: Roblox Studio (\d+\.\d+)\./m.exec(text(rel));
		if (match) found.add(match[1]);
	}
	return [...found].sort();
}

// Probes that draw through r-interface's layout host: plain r-engine cannot print their lines, so CI cannot score them
function rendered(rel) {
	return /^-- parity:.*\brendered\b/m.test(text(rel));
}

const probesDir = (set) => set === 'loopback' ? `${PARITY}/probes/loopback` : `${PARITY}/probes`;
const expectedDir = (set) => set === 'client' ? `${PARITY}/expected` : `${PARITY}/expected/${set}`;

// Where an expected file's lines came from, by its header: 'studio' for a recording in an unmodified Studio play test
// through documented APIs (its `# engine:` line names "a Studio play test's" client or server, or "a Studio edit session's" code, and the recording), 'automation'
// for a recording maintainers made with our own automation tool (CONTRIBUTING.md "Sources": a `# recorded-with:
// studio-automation` line, and an `# engine:` line that names the tool and a recording under automation/), 'docs'
// for lines written from Roblox's public documentation (a `# source: docs <url>` line), null for anything else. Null is
// every capture taken before 2026-12-16 in a simulated headless client or server, or by hand with no recording kept: the
// sources rules of 2026-12-15 no longer accept those as a source of what Roblox does, so they cannot make a case match.
//
// A side tools/parity/held.json holds has no source either, whatever its header says (heldRow()).
export function recording(rel, held = heldSides()) {
	if (!existsSync(join(ROOT, rel))) return null;
	const source = headerSource(text(rel).split(/\r?\n/));
	return heldRow(rel, source, held) ? null : source;
}

// The sides whose recordings can't settle what Roblox does, by `client/<probe>`, `server/<probe>` or `loopback/<probe>`: `why`, a
// sentence the page shows, and `recorder`, whose recordings that is true of ('any', or 'studio' for a Studio play test's alone). A row
// goes when the probe prints only what every recording shares, with the recording of its new text (tools/parity/README.md).
export const HELD = `${PARITY}/held.json`;
let heldRead = null;
const heldSides = () => (heldRead ??= checkHeld(read(join(ROOT, HELD))));
export function checkHeld(rows) {
	for (const [side, row] of Object.entries(rows)) {
		const at = `${HELD}: ${side}`;
		const [, set, probe] = /^(client|server|loopback)\/(\w+)$/.exec(side) ?? [];
		if (!set || !existsSync(join(ROOT, probesDir(set), `${probe}.luau`))) throw new Error(`${at} is no probe's side`);
		if (!['any', 'studio'].includes(row.recorder)) throw new Error(`${at} needs a "recorder": "any" or "studio"`);
		if (typeof row.why !== 'string' || !row.why.trim() || hidesState(row.why)) throw new Error(`${at} needs a "why": what its recordings can't settle`);
	}
	return rows;
}

// The held.json row that keeps an expected file's lines out, or undefined: `source` is what its header names (headerSource())
function heldRow(rel, source, held = heldSides()) {
	const [, set = 'client', probe] = /^tools\/parity\/expected\/(?:(server|loopback)\/)?([^/]+)\.txt$/.exec(rel) ?? [];
	const row = Object.hasOwn(held, `${set}/${probe}`) ? held[`${set}/${probe}`] : undefined;
	return row && (row.recorder === 'any' || row.recorder === source) ? row : undefined;
}

// Why a side with no source isn't measured, as notMeasured() takes it: held.json's sentence, or a source the rules no longer accept
// (where the probe's own text may say more: probeReason())
export function unmeasuredReason(rel, held = heldSides()) {
	const row = existsSync(join(ROOT, rel)) ? heldRow(rel, headerSource(text(rel).split(/\r?\n/)), held) : undefined;
	return row ? ['recording-unclear', row.why] : ['old-source'];
}

// What an expected file's lines say its expected lines came from, as recording() reads them: its header lines, those that start
// with `# `, decide. A recording our own automation tool made counts from 2026-12-17 on, by its `# captured:` line: older ones
// are the simulated sessions' captures, whatever their header was changed to say.
const AUTOMATION_SINCE = '2026-12-17';
export function headerSource(lines) {
	const header = lines.filter((line) => line.startsWith('# '));
	// (a file with the tool's marker is never an unmodified Studio's, whatever else it says)
	if (header.some((line) => /^# recorded-with:/.test(line))) {
		const marked = header.some((line) => /^# recorded-with: studio-automation\s*$/.test(line));
		return marked && header.some((line) => /^# engine: Roblox Studio \d/.test(line) && line.includes('our own automation tool') && /\brecording automation\/\S+/.test(line)) && capturedOn(header) >= AUTOMATION_SINCE ? 'automation' : null;
	}
	// (a play test's client or server, or an edit session, which runs what a plugin's code answers while nothing plays: "context=edit" probes)
	const session = (line) => line.includes("a Studio play test's") || line.includes("a Studio edit session's");
	if (header.some((line) => /^# engine: Roblox Studio \d/.test(line) && session(line) && /\brecording \S+/.test(line))) return 'studio';
	if (header.some((line) => /^# source: docs https:\/\/create\.roblox\.com\/docs\//.test(line))) return 'docs';
	return null;
}

// The day an expected file's `# captured:` line names, '' without one
const capturedOn = (header) => /^# captured: (\d{4}-\d{2}-\d{2})/.exec(header.find((line) => line.startsWith('# captured: ')) ?? '')?.[1] ?? '';

// The probes of a set that have no expected file at all (client and paired probes: every file in their folder is one;
// the server set runs only the probes a server recording exists for, so it has none of these): cases that
// aren't measured, in the total
export function unrecordedProbes(set) {
	if (set === 'server') return [];
	const dir = probesDir(set);
	return readdirSync(join(ROOT, dir))
		.filter((file) => file.endsWith('.luau'))
		.map((file) => file.slice(0, -'.luau'.length))
		.filter((probe) => !existsSync(join(ROOT, expectedDir(set), `${probe}.txt`)) && !rendered(`${dir}/${probe}.luau`))
		.filter((probe) => !askedBy(set, probe))
		.sort();
}

// The probe that asks a client's or a pair's side of `probe` in its place, or null: `-- asked by <probe>: <explanation>` in the probe's
// own text. The question stays in the total once, under the probe that asks it, so that probe must have an allowed recording of the
// same set: without one the side is still a case that isn't measured, and the line is a mistake.
export function askedBy(set, probe, source = text(`${probesDir(set)}/${probe}.luau`), recordingOf = (name) => recording(`${expectedDir(set)}/${name}.txt`)) {
	const line = /^--\s*(asked by\b.*)$/im.exec(source);
	if (!line) return null;
	const [, other] = /^asked by (\w+): \S/.exec(line[1]) ?? [];
	if (!other || other === probe) throw new Error(`${probesDir(set)}/${probe}.luau must read "-- asked by <another probe>: <explanation>"`);
	if (!recordingOf(other)) throw new Error(`${probesDir(set)}/${probe}.luau: ${other} has no allowed recording of a ${set} that could stand for it`);
	return other;
}

// The line a probe that raised ends its recording with, the harness's "probe-error <message>" (a paired probe's under its side's
// name), or undefined: nothing after the call that raised ran
export function probeError(lines) {
	return lines.find((line) => /^(?:(?:server|client\d*): )?probe-error /.test(line));
}

// Whether an expected file's recording stopped before its probe's end (probeError)
export function stoppedEarly(path) {
	return existsSync(join(ROOT, path)) && probeError(text(path).split(/\r?\n/)) !== undefined;
}

// The probes of each group whose matching side stopped early, by path: the probe matches, but it says nothing of a member it
// names and never reached (probeStatuses)
const STOPPED = new WeakMap();

// What the page calls the groups of scripts, where that is more than their name (which their page's address keeps)
const SCRIPTS = { 'Client': 'Scripts on a client', 'Server': 'Scripts on a server', 'Client and server': 'Scripts on a server and its clients' };

// Why a probe with no accepted recording isn't measured, as [reason, explanation]: what its own text says in a comment line,
// `-- not measured (<reason>): <explanation>` (FORMAT.md), else `fallback`. Only such a probe is asked, so the line can't take
// a measured probe out of the count.
export function probeReason(path, fallback, source = existsSync(join(ROOT, path)) ? text(path) : '') {
	const line = /^--\s*(not measured\b.*)$/im.exec(source);
	const own = line && parseNotMeasured(line[1], path);
	return own ? [own.reason, own.note] : [fallback];
}

// One group of Script API from a set's records. A probe matches only when every expected line printed alike and its expected
// file is an allowed recording or written from the docs (recording()); any other probe, and each probe with no expected
// file yet (unrecordedProbes()), isn't measured, with no results page (its lines are not Roblox's by an
// allowed source). `recordingOf` and `unrecorded` stand in for the files in tests.
export function probeGroup(set, name, rows, { recordingOf = (probe) => recording(`${expectedDir(set)}/${probe}.txt`), unrecorded = unrecordedProbes(set), stopped = (probe) => stoppedEarly(`${expectedDir(set)}/${probe}.txt`) } = {}) {
	const probes = probesDir(set);
	const expected = expectedDir(set);
	const scored = rows.filter((row) => !rendered(`${probes}/${row.name}.luau`));
	const path = (row) => `${probes}/${row.name}.luau`;
	const measured = scored.filter((row) => recordingOf(row.name));
	const away = [...scored.filter((row) => !recordingOf(row.name)).map((row) => [row.name, ...unmeasuredReason(`${expected}/${row.name}.txt`)]), ...unrecorded.map((probe) => [probe, 'no-recording'])]
		.sort(([a], [b]) => (a < b ? -1 : 1))
		.map(([probe, reason, note]) => [{ name: probe, path: `${probes}/${probe}.luau` }, reason, note])
		.map(([item, reason, note]) => notMeasured(item, ...(note ? [reason, note] : probeReason(item.path, reason))));
	const failing = measured.filter((row) => row.missing > 0).map((row) => ({
		name: row.name,
		path: path(row),
		// (the page draws the probe's share of matching results as a small bar)
		match: row.total - row.missing,
		total: row.total,
	}));
	const passing = measured.filter((row) => row.missing === 0).map((row) => ({ name: row.name, path: path(row) }));
	// (each measured probe's lines and the ones r-engine printed differently, when its record carries them)
	const results = Object.create(null);
	for (const row of scored.filter((r) => Array.isArray(r.lines))) {
		if (row.lines.length !== row.total || row.differ?.length !== row.missing) throw new Error(`collect: the ${set} record of ${row.name} counts ${row.missing} / ${row.total} but lists ${row.differ?.length} / ${row.lines.length}`);
		if (recordingOf(row.name)) results[row.name] = { lines: row.lines, differ: row.differ };
	}
	const group = { name, ...(SCRIPTS[name] ? { title: SCRIPTS[name] } : {}), total: scored.length + unrecorded.length, match: passing.length, failing, passing, notMeasured: away };
	STOPPED.set(group, new Set(passing.filter((probe) => stopped(probe.name)).map((probe) => probe.path)));
	return {
		group,
		results,
		files: measured.map((row) => `${expected}/${row.name}.txt`),
		sources: new Set(measured.map((row) => recordingOf(row.name))),
		measured: measured.length,
		automation: measured.filter((row) => recordingOf(row.name) === 'automation').length,
	};
}

// The Script API category from its groups, the Studio versions its recordings come from, whether any expected file is
// written from the docs, and how many of the measured probe runs rest on our own automation tool's recordings
export function scriptsCategory(groups, studio, docs, { automation = 0, measured = 0 } = {}) {
	const from = [studio.length ? `Roblox Studio ${studio.join(' and ')}` : null, docs ? 'Roblox\'s documentation' : null].filter(Boolean);
	return {
		id: 'scripts',
		name: 'Script API',
		match: 'Scripts that print the same in r-engine as in Roblox, and the documented members they test.',
		...(from.length ? { roblox: from.join(' and ') } : {}),
		how: [
			'Each script runs unchanged in Roblox and in r-engine and prints its results, one line each. It matches when r-engine prints every line Roblox does.',
			'Roblox\'s lines are recorded in Roblox Studio through its documented scripting APIs, or they are the exact values its documentation states. The file with a script\'s expected lines says which.',
			...(automation ? [automationNote(automation, measured, 'script runs')] : []),
			'The "Documented members" groups list what a game script can use of Roblox\'s datatypes, libraries, globals and the classes r-engine has. A member matches when a script that tests it matches. The members that Networking and Physics list are counted only there.',
		],
		groups,
	};
}

// Each probe file's best outcome over the sets it runs in, from Script API's probe groups: 'match', 'differs' (measured,
// some line differs) or why it isn't measured (a reason of states.mjs), by its path. A side that matches a recording that stopped
// early isn't measured here: the members the probe names after the call that raised were never called, so it can't show them
// right. Guard each step of such a probe and record it again (README.md).
const best = (status) => (status === 'match' ? 2 : status === 'differs' ? 1 : 0);
export function probeStatuses(groups) {
	const status = new Map();
	const put = (path, value) => { if (!status.has(path) || best(value) > best(status.get(path))) status.set(path, value); };
	for (const g of groups) {
		for (const p of g.passing ?? []) put(p.path, STOPPED.get(g)?.has(p.path) ? 'recording-stopped' : 'match');
		for (const f of g.failing) put(f.path, 'differs');
		for (const f of g.notMeasured ?? []) put(f.path, f.reason);
	}
	return status;
}

// A probe's `-- members:` lines: the documented members it tests (members.json's names, comma-separated, any number of
// lines). Only a probe's own declaration counts: a probe that calls print or task.wait to do its job does not test them.
export function declaredMembers(source) {
	const names = [];
	for (const match of source.matchAll(/^-- members:([^\r\n]*)/gm)) names.push(...match[1].split(',').map((n) => n.trim()).filter(Boolean));
	return names;
}

// Every probe file in the client and paired folders, by path
export function probeFiles() {
	return ['client', 'loopback'].flatMap((set) => readdirSync(join(ROOT, probesDir(set))).filter((f) => f.endsWith('.luau')).map((f) => `${probesDir(set)}/${f}`));
}

// Each probe file's declared members, by its path
function declaredByProbe() {
	return new Map(probeFiles().map((path) => [path, declaredMembers(text(path))]));
}

// members.json's members less those the Networking or Physics row counts (documented/networking.json, physics.json), so
// no documented member is a case in two rows. A probe may still declare one of those: it then counts in their row.
export function scriptMembers() {
	const elsewhere = new Set(['networking', 'physics'].flatMap((name) => readDocumented(name).map((entry) => entry.name)));
	return read(join(ROOT, 'tools/parity-page/members.json')).members.filter((m) => !elsewhere.has(m.name));
}

// Each group's members: its kind, and for classes whether members.json puts them among the world classes (area)
const KINDS = [['class', 'Documented members: classes'], ['world', 'Documented members: world classes'], ['datatype', 'Documented members: datatypes'], ['library', 'Documented members: libraries'], ['global', 'Documented members: globals']];
const kindOf = (member) => (member.kind === 'class' && member.area === 'world' ? 'world' : member.kind);

// Script API's documented members groups (members.json, from members.mjs), from each probe's outcome (probeStatuses) and
// its declared members. A member is a case: it matches when a probe that declares it matches, differs when only
// probes that differ do, and else isn't measured, for its probe's reason or because no probe declares it. A declared name members.json lacks fails, rather than
// count nothing. `list` and `declared` stand in for the files in tests.
export function coverageGroups(statuses, { list = scriptMembers(), declared = declaredByProbe() } = {}) {
	const by = declaringProbes(statuses, declared);
	return KINDS.map(([kind, name]) => memberGroup(name, list.filter((m) => kindOf(m) === kind), by)).filter((g) => g.total > 0);
}

// The probes that declare each member, with their outcomes. A name neither members.json nor a documented list has fails.
function declaringProbes(statuses, declared) {
	const known = new Set(read(join(ROOT, 'tools/parity-page/members.json')).members.map((m) => m.name));
	for (const name of ['networking', 'physics']) for (const entry of readDocumented(name)) known.add(entry.name);
	const by = new Map();
	for (const [path, names] of declared) {
		for (const name of names) {
			if (!known.has(name)) throw new Error(`collect: ${path} declares ${name}, which members.json does not list`);
			if (!by.has(name)) by.set(name, []);
			// (a probe with no outcome draws through r-interface, so r-engine alone can't test the member with it)
			by.get(name).push({ path, status: statuses.get(path) ?? 'no-test' });
		}
	}
	return by;
}

// A group with each member a case (coverageGroups)
function memberGroup(name, members, by) {
	const group = { name, total: members.length, match: 0, failing: [], passing: [], notMeasured: [] };
	for (const member of members) {
		const probes = by.get(member.name) ?? [];
		const probe = probes.find((p) => p.status === 'match') ?? probes.find((p) => p.status === 'differs') ?? probes[0];
		const item = { name: member.name, ...(probe ? { path: probe.path } : {}) };
		if (probe?.status === 'match') {
			group.match++;
			group.passing.push(item);
		} else if (probe?.status === 'differs') group.failing.push(item);
		else group.notMeasured.push(notMeasured({ ...item, url: member.url }, ...(probe && probe.status !== 'no-test' ? probeReason(probe.path, probe.status) : ['no-test'])));
	}
	return group;
}

export function collect(records, { repo, commit, measured = new Date().toISOString() }) {
	const version = /^version\s*=\s*"([^"]+)"/m.exec(text('Cargo.toml'))?.[1] ?? null;
	const categories = [];

	const sets = [['client', 'Client'], ['server', 'Server'], ['loopback', 'Client and server']];
	const groups = [], files = [], scripts = {}, rows = {}, sources = new Set();
	let automation = 0, runs = 0;
	for (const [set, name] of sets) {
		const file = join(records, `probes-${set}.json`);
		if (!existsSync(file)) throw new Error(`collect: no ${file}: run tests/parity.rs with R_ENGINE_PARITY_RECORDS set`);
		rows[set] = read(file);
		const made = probeGroup(set, name, rows[set]);
		groups.push(made.group);
		files.push(...made.files);
		for (const source of made.sources) sources.add(source);
		automation += made.automation;
		runs += made.measured;
		if (Object.keys(made.results).length) scripts[name] = made.results;
	}
	groups.push(...coverageGroups(probeStatuses(groups)));
	categories.push(scriptsCategory(groups, versions(files), sources.has('docs'), { automation, measured: runs }));
	const networking = networkingCategory(rows);
	categories.push(networking.category);

	// tools/physics/run.mjs --ci --out physics/ writes physics/scoreboard.json; the documented-behaviour probes come from the
	// probe records
	categories.push(physicsBoard(join(records, 'physics'), { rows }));
	const physicsResults = listedGroups(physicsProbeGroups(), rows, recording, 'Physics').results;

	// (the results file goes with this commit's data alone: build.mjs refuses any other)
	const data = { schema: SCHEMA, engine: 'r-engine', repo, commit, version, measured, categories };
	const results = {};
	if (Object.keys(scripts).length) results.scripts = scripts;
	if (Object.keys(networking.results).length) results.networking = networking.results;
	if (Object.keys(physicsResults).length) results.physics = physicsResults;
	return { data, results: { schema: SCHEMA, engine: 'r-engine', commit, categories: results } };
}

// The Networking category: the probes whose results are what crosses between a server and its clients (a remote's values,
// calls and order, what replicates and when, the clocks the two sides share) or how a value is packed to cross (JSON,
// EncodingService's buffers, the buffer library, attributes). They are listed here by group, never picked by name at run
// time, so the set changes only by an edit someone reviews; collect.test.mjs fails when a remote_*, replicat* or clients_*
// probe is left out. A name is the probe's path under tools/parity/probes without `.luau`.
//
// Left out on purpose: encoding_hash (a hash carries nothing across), table_breadth, table_depth, table_keys and table_stores (copies
// inside one process: Bindables, JSONEncode, the stores; remote_breadth, remote_depth and remote_keys are their remote cases), and
// the paired probes of what a server builds or decides for a player (character_*, team_*, player_*, query_collision_groups).
//
// These probes also stay in Script API: that category is every probe, and this one shows part of it on its own. The page's
// total counts a probe once that is in both (siteTotals in render.mjs). In this category a probe is one case: a probes/ probe's
// client and server runs together (its results the client's lines, then the server's, each named by its side), a paired
// probe's one session (its lines name their side already).
//
// A new probe joins a group by a marker in the comments at its own top, `-- parity-page: networking group="<name>"` (tools/parity/README.md
// "Authoring a probe"), still an edit someone reviews, but one no other probe's edit touches: don't add
// it here. This list and PHYSICS_PROBES keep the probes from before the markers; `networkingGroups` adds the markers' after them.
export const NETWORKING = [
	{ name: 'Remote arguments', probes: [
		'loopback/remote_values', 'loopback/remote_datatypes', 'loopback/remote_tables', 'loopback/remote_keys',
		'loopback/remote_depth', 'loopback/remote_nesting', 'loopback/remote_breadth', 'loopback/remote_instance_handles',
		'loopback/remote_limits', 'loopback/buffer_sizes', 'loopback/cframe_wire', 'loopback/user_remotes',
	] },
	{ name: 'Remote calls and timing', probes: [
		'remote_call_order', 'loopback/remote_call_order', 'loopback/remote_wrong_side', 'loopback/remote_missing',
		'loopback/remote_function', 'loopback/remote_callback_errors', 'loopback/remote_callback_threads',
		'loopback/remote_queue', 'loopback/remote_unreliable', 'loopback/remote_return_order', 'loopback/remote_phase',
		'loopback/remote_time', 'loopback/remote_latency', 'loopback/clients_relay', 'loopback/clients_leave',
		'loopback/own_kick', 'loopback/client_kick',
		'loopback/server_time', 'loopback/distributed_game_time', 'loopback/long_frame_clocks',
	] },
	{ name: 'Replication', probes: [
		'loopback/replicated_properties', 'loopback/replicated_values', 'loopback/replicated_attributes',
		'loopback/replicated_attribute_tween_info',
		'loopback/replicated_services', 'loopback/replication_order', 'loopback/replication_batching',
		'loopback/replication_hierarchy', 'loopback/replication_same_frame_moves', 'loopback/replication_reentry_tree',
		'loopback/replication_client_moved', 'loopback/replicated_model_moves', 'loopback/seat_replication',
		'loopback/child_order', 'loopback/constrained_values', 'loopback/starting_replicators', 'loopback/clients_join',
		'loopback/clients_join_lists', 'loopback/clients_order', 'loopback/clients_private', 'loopback/clients_same_frame',
		'loopback/clients_wire', 'loopback/humanoid_replication', 'loopback/animation_replication',
		'loopback/animation_replication_owner', 'loopback/sound_replication', 'loopback/style_replication',
		'loopback/collision_groups', 'loopback/world_model_groups', 'replicated_write_price', 'replicated_dearer_price',
	] },
	{ name: 'Encoding', probes: [
		'json', 'json_more', 'json_numbers', 'json_limits', 'encoding', 'buffer_vector_f32', 'buffer_vector_time',
		'instance_attributes',
		'attribute_tween_info',
	] },
	// (probes whose every line Roblox's documentation decides: `# source: docs` expected files)
	{ name: 'Documented behaviour', probes: [
		'loopback/docs_remote_arguments', 'loopback/docs_net_remote_events', 'loopback/docs_net_unreliable',
		'loopback/docs_net_invoke_client', 'loopback/docs_net_invoke_server', 'loopback/docs_net_players', 'loopback/docs_net_kick',
		'loopback/docs_net_containers', 'loopback/docs_net_ownership', 'loopback/docs_net_ownership_assemblies', 'docs_net_json',
		'docs_datastore_limits',
		'loopback/docs_net_join_data', 'loopback/docs_net_encrypt_string', 'loopback/docs_net_unreliable_delivery',
		'loopback/docs_net_base64', 'loopback/docs_net_hashes', 'loopback/docs_net_compression',
		'loopback/docs_net_load_character', 'loopback/docs_net_respawn_location', 'loopback/docs_net_teams',
		'loopback/docs_net_auto_jump', 'loopback/docs_net_read_only', 'loopback/docs_net_player_removing',
		'loopback/docs_net_bans', 'loopback/docs_net_humanoid_model', 'loopback/docs_net_replicator',
		'loopback/docs_net_game_time', 'loopback/docs_net_idled', 'loopback/docs_net_signals_default',
		'loopback/docs_net_signals_immediate', 'loopback/docs_net_signals_deferred', 'loopback/docs_net_signals_ancestry',
		'loopback/docs_net_respawn', 'loopback/docs_net_strafing_on', 'loopback/docs_net_strafing_off',
		'loopback/docs_web_accounts', 'loopback/docs_web_avatars', 'loopback/docs_web_profile_configuration', 'loopback/docs_web_memberships',
	] },
	{ name: 'Documented: stores and messaging', probes: [
		'loopback/docs_store_values', 'loopback/docs_store_metadata', 'loopback/docs_store_versions',
		'loopback/docs_store_listing', 'loopback/docs_store_all_scopes', 'loopback/docs_store_cache',
		'loopback/docs_store_serialization', 'loopback/docs_store_ordered', 'loopback/docs_store_rate_limits',
		'loopback/docs_store_ordered_list_budget', 'loopback/docs_memory_sorted_map', 'loopback/docs_memory_sorted_range',
		'loopback/docs_memory_hash_map', 'loopback/docs_memory_queue', 'loopback/docs_memory_limits',
		'loopback/docs_messaging', 'loopback/docs_store_default',
	] },
	{ name: 'Documented: instance streaming', probes: [
		'loopback/docs_stream_radius', 'loopback/docs_stream_model_modes',
		'loopback/docs_stream_behavior_default', 'loopback/docs_stream_persistent_loaded',
		'loopback/docs_stream_persistent_player', 'loopback/docs_stream_improved',
		'loopback/docs_stream_focus', 'loopback/docs_stream_out',
		'loopback/docs_stream_request_around', 'loopback/docs_stream_integrity_disabled',
		'loopback/docs_stream_integrity_radius', 'loopback/docs_stream_integrity_area',
	] },
	{ name: 'Recorded: what the pages leave open', probes: [
		'loopback/studio_net_open_questions', 'loopback/studio_net_banning_off', 'loopback/studio_net_thumbnails',
	] },
];

// The probes the Physics category scores beside its scenarios, by group, as NETWORKING lists its own: script probes whose
// every line Roblox's documentation decides (collisions and collision groups, spatial queries, assemblies, mass, physical
// properties, constraint ranges, Humanoid states). They stay in Script API too. A new one joins by its marker,
// `-- parity-page: physics group="<name>"`, not a row here (`physicsProbeGroups`).
export const PHYSICS_PROBES = [
	{ name: 'Documented: collisions', probes: [
		'docs_collision_defaults', 'docs_collision_errors', 'docs_collision_can_collide_with', 'docs_collision_can_query',
		'docs_collision_can_touch', 'docs_collision_moved_touch', 'docs_collision_world_model',
		'loopback/docs_collision_registry', 'loopback/docs_collision_filtering',
		'docs_friction', 'docs_elasticity', 'docs_can_collide',
		'docs_collision_fidelity',
	] },
	{ name: 'Documented: spatial queries', probes: [
		'docs_query_raycast_hit', 'docs_query_raycast_filter', 'docs_query_include_exclude', 'docs_query_params_defaults',
		'docs_query_canquery', 'docs_query_overlap', 'docs_query_shapecast_hit', 'docs_query_cast_limits', 'docs_query_touching',
		'docs_query_collision_group',
		'docs_query_margin', 'docs_query_brute_force', 'docs_query_size_gradient',
	] },
	{ name: 'Documented: assemblies and mass', probes: [
		'docs_assembly_root_rules', 'docs_assembly_root_types', 'docs_assembly_mass', 'docs_assembly_material_physics',
		'docs_assembly_physprops_clamp', 'docs_assembly_current_physprops', 'docs_assembly_weld_join', 'docs_assembly_weld_moves',
		'docs_assembly_connected_parts', 'docs_assembly_constraint_ranges', 'docs_assembly_size_range', 'docs_assembly_humanoid_states',
		'docs_gravity_fall', 'docs_impulses', 'docs_root_and_water_ranges', 'docs_fluid_forces_default',
	] },
	{ name: 'Documented: joint constraints', probes: [
		'docs_slide_actuator_type', 'docs_slide_velocity', 'docs_slide_motor_max_acceleration', 'docs_slide_motor_max_force',
		'docs_slide_target_position', 'docs_slide_speed', 'docs_slide_servo_max_force', 'docs_slide_linear_responsiveness',
		'docs_slide_limits_enabled', 'docs_slide_upper_limit', 'docs_slide_lower_limit', 'docs_slide_restitution',
		'docs_slide_current_position', 'docs_prismatic_locks_rotation', 'docs_cylindrical_slides_and_turns',
		'docs_hinge_actuator_type', 'docs_hinge_one_axis', 'docs_hinge_current_angle', 'docs_hinge_target_angle',
		'docs_hinge_angular_speed', 'docs_hinge_angular_velocity', 'docs_hinge_motor_max_acceleration',
		'docs_hinge_motor_max_torque', 'docs_hinge_servo_max_torque', 'docs_hinge_angular_responsiveness', 'docs_hinge_limits',
		'docs_hinge_restitution', 'docs_cylindrical_angular_actuator', 'docs_cylindrical_angular_speed',
		'docs_cylindrical_max_angular_acceleration', 'docs_cylindrical_torque_limits', 'docs_cylindrical_angular_limits',
		'docs_cylindrical_angular_restitution', 'docs_cylindrical_inclination_angle',
		'docs_cylindrical_angular_responsiveness', 'docs_ball_socket_joint', 'docs_ball_socket_upper_angle',
		'docs_ball_socket_twist', 'docs_ball_socket_restitution', 'docs_ball_socket_friction', 'docs_rod_length',
		'docs_rod_limit_angles', 'docs_rope_length', 'docs_rope_restitution', 'docs_rope_winch_target',
		'docs_rope_winch_force', 'docs_spring_free_length', 'docs_spring_stiffness', 'docs_spring_damping',
		'docs_spring_limits', 'docs_spring_max_force', 'docs_torsion_spring_defaults', 'docs_torsion_spring_aligns',
		'docs_torsion_spring_stiffness', 'docs_torsion_spring_max_angle', 'docs_universal_defaults',
		'docs_universal_perpendicular', 'docs_universal_max_angle', 'docs_plane_constraint', 'docs_rigid_constraint',
		'docs_weld_moves_together', 'docs_weld_enabled', 'docs_no_collision_constraint', 'docs_constraint_enabled_active',
	] },
	{ name: 'Documented: mover constraints', probes: [
		'docs_linear_velocity_modes', 'docs_linear_velocity_limits_enabled', 'docs_linear_velocity_force_limit',
		'docs_linear_velocity_relative_to', 'docs_linear_velocity_reaction', 'docs_angular_velocity',
		'docs_angular_velocity_reaction', 'docs_align_position_modes', 'docs_align_position_force_limit',
		'docs_align_position_max_velocity', 'docs_align_position_reaction', 'docs_align_position_center_of_mass',
		'docs_align_orientation_modes', 'docs_align_orientation_types', 'docs_align_orientation_caps',
		'docs_align_orientation_reaction', 'docs_vector_force', 'docs_vector_force_center_of_mass', 'docs_torque',
		'docs_line_force', 'docs_line_force_inverse_square', 'docs_line_force_center_of_mass',
		'docs_animation_constraint_follows', 'docs_animation_constraint_limits', 'docs_animation_constraint_damping',
	] },
	{ name: 'Documented: character controllers', probes: [
		'docs_sensor_floor', 'docs_sensor_floor_classic', 'docs_sensor_ladder', 'docs_sensor_ladder_range',
		'docs_sensor_update_type', 'docs_controller_directions', 'docs_controller_active', 'docs_air_controller_move',
		'docs_air_controller_turn', 'docs_air_controller_balance', 'docs_ground_controller_offset',
		'docs_ground_controller_move', 'docs_ground_controller_friction', 'docs_ground_controller_turn',
		'docs_climb_controller', 'docs_climb_controller_balance', 'docs_swim_controller',
	] },
	{ name: 'Documented: humanoids and seats', probes: [
		'docs_humanoid_state_changes', 'docs_humanoid_unused_states', 'docs_humanoid_can_collide_on_death',
		'docs_vehicle_seat_floats',
		'docs_humanoid_description_finished',
	] },
	{ name: 'Studio: constraints', probes: [
		'studio_physics_constraint_ranges', 'studio_physics_rod_limit_angles', 'studio_physics_rope_winch',
		'studio_physics_velocity_motor', 'studio_physics_align_axes', 'studio_physics_constraint_motion',
		'studio_physics_limit_rest',
	] },
	{ name: 'Studio: character controllers', probes: [
		'studio_physics_controller_defaults', 'studio_physics_ground_offset', 'studio_physics_ground_speed',
		'studio_physics_air_controller', 'studio_physics_climb_directions', 'studio_physics_controller_turning',
		'studio_physics_controller_upright', 'studio_physics_swim_turning', 'studio_physics_controller_rules',
		'studio_physics_ground_reach',
	] },
	{ name: 'Studio: controller sensors', probes: [
		'studio_physics_sensor_floor_distance', 'studio_physics_sensor_floor_footprint', 'studio_physics_sensor_floor_reach',
		'studio_physics_sensor_floor_places', 'studio_physics_sensor_classic', 'studio_physics_sensor_ladder_extent',
		'studio_physics_sensor_ladder_rungs', 'studio_physics_sensor_ladder_shapes', 'studio_physics_sensor_ladder_places',
		'studio_physics_sensor_floor_front', 'studio_physics_sensor_ladder_reach', 'studio_physics_sensor_reads',
		'studio_physics_sensor_floor_lean', 'studio_physics_ladder_turn',
	] },
	{ name: 'Studio: queries, humanoids and seats', probes: [
		'studio_physics_query_params', 'studio_physics_humanoid_states', 'studio_physics_vehicle_seat_motors',
		'studio_physics_vehicle_seat_floats', 'studio_physics_humanoid_state_times',
	] },
];

// The lists a probe's marker can name
const MARKED_LISTS = ['networking', 'physics'];

// A probe's parity-page marker, `-- parity-page: networking|physics group="<name>"`, as { list, group }, or null. It must be in
// the comments at the top of the probe, before any code; `file` names it in errors.
export function probeMarker(source, file) {
	let found = null, code = false;
	source.split(/\r?\n/).forEach((line, i) => {
		const m = /^\s*--\s*parity-page\s*:(.*)$/.exec(line);
		if (!m) {
			if (!/^\s*(--.*)?$/.test(line)) code = true;
			return;
		}
		const at = `${file}:${i + 1}`;
		if (code) throw new Error(`collect: ${at}: a parity-page marker goes in the comments at the top of its probe, before any code`);
		if (found) throw new Error(`collect: ${at}: a second parity-page marker: a probe has one`);
		const parsed = /^\s*([a-z]+)\s+group="([^"]+)"\s*$/.exec(m[1]);
		if (!parsed || !MARKED_LISTS.includes(parsed[1])) throw new Error(`collect: ${at}: a marker reads ${MARKED_LISTS.map((l) => `"-- parity-page: ${l} group=\\"<name>\\""`).join(' or ')}, not "${m[1].trim()}"`);
		found = { list: parsed[1], group: parsed[2] };
	});
	return found;
}

// The probes whose markers name a group, by path: { list, group, probe, file }, `probe` as the lists write it
// (loopback/remote_values, docs_friction)
export function markedProbes(root = ROOT) {
	const found = [];
	for (const sub of ['', 'loopback/']) {
		const dir = join(root, PARITY, 'probes', sub);
		if (!existsSync(dir)) continue;
		for (const file of readdirSync(dir).filter((f) => f.endsWith('.luau')).sort()) {
			const source = readFileSync(join(dir, file), 'utf8');
			const marker = source.includes('parity-page') ? probeMarker(source, `${PARITY}/probes/${sub}${file}`) : null;
			if (marker) found.push({ ...marker, probe: `${sub}${file.slice(0, -'.luau'.length)}`, file: `${PARITY}/probes/${sub}${file}` });
		}
	}
	return found;
}

// `spec`'s groups ([{ name, probes }]) with the probes `marked` puts in `list`: each listed group and probe as it is and in its
// place, so that a page from before the markers reads the same, then each marked probe at the end of its group, a group the
// list lacks after the others. A probe the list has must be in the group its marker names, or the collect stops.
export function withMarkedProbes(spec, marked, list) {
	const groupOf = new Map(spec.flatMap(({ name, probes }) => probes.map((probe) => [probe, name])));
	const groups = spec.map((g) => ({ name: g.name, probes: [...g.probes] }));
	let added = false;
	for (const m of marked.filter((x) => x.list === list)) {
		const had = groupOf.get(m.probe);
		if (had !== undefined && had !== m.group) throw new Error(`collect: ${m.probe} is in "${had}" in ${list === 'networking' ? 'NETWORKING' : 'PHYSICS_PROBES'} and in "${m.group}" by ${m.file}'s marker: make them say the same`);
		if (had !== undefined) continue;
		let group = groups.find((g) => g.name === m.group);
		if (!group) groups.push((group = { name: m.group, probes: [] }));
		group.probes.push(m.probe);
		added = true;
	}
	return added ? groups : spec;
}

// Networking's and Physics's probe groups: the lists' and the markers'
export const networkingGroups = (root = ROOT) => withMarkedProbes(NETWORKING, markedProbes(root), 'networking');
export const physicsProbeGroups = (root = ROOT) => withMarkedProbes(PHYSICS_PROBES, markedProbes(root), 'physics');

// What the page calls a group of listed probes, where that is more than its name
const LISTED = { 'Recorded: what the pages leave open': 'What the documentation leaves open' };

// The groups of listed probes ([{ name, probes }]) scored from the three sets' records ({ client, server, loopback }:
// tests/parity.rs's rows), with their results by group and probe and the expected files they read. A listed probe with no
// record fails, as does one listed twice or one CI cannot score (rendered), rather than shrink the count. A probe matches
// only when its expected lines on every side it runs on have an allowed source (recordingOf: recording()); any other isn't
// measured and has no results. A probes/ probe is its client and server runs together (its results the client's
// lines, then the server's, each named by its side), a paired probe its one session (its lines name their side already).
export function listedGroups(spec, rows, recordingOf, label) {
	const bySet = Object.fromEntries(Object.entries(rows).map(([set, list]) => [set, new Map(list.map((row) => [row.name, row]))]));
	const seen = new Set(), files = [], results = Object.create(null);
	let measured = 0, automation = 0;
	const groups = spec.map(({ name, probes }) => {
		const title = LISTED[name] ?? name.replace(/^Studio: /, 'Recorded: ');
		const group = { name, ...(title !== name ? { title } : {}), total: 0, match: 0, failing: [], passing: [], notMeasured: [] };
		for (const probe of probes) {
			if (seen.has(probe)) throw new Error(`collect: ${probe} is listed twice in ${label}`);
			seen.add(probe);
			const paired = probe.startsWith('loopback/');
			const base = paired ? probe.slice('loopback/'.length) : probe;
			const path = `${PARITY}/probes/${probe}.luau`;
			if (rendered(path)) throw new Error(`collect: the ${label} probe ${probe} draws through r-interface, which CI cannot score`);
			const runs = (paired ? ['loopback'] : ['client', 'server']).map((set) => [set, bySet[set]?.get(base)]).filter(([, row]) => row);
			if (runs.length === 0) throw new Error(`collect: the ${label} probe ${probe} has no record: renamed, removed or not captured?`);
			group.total++;
			// (the headless sessions' captures are no allowed source: such a probe isn't measured whatever r-engine printed)
			const expected = runs.map(([set]) => `${expectedDir(set)}/${base}.txt`);
			const sources = expected.map((rel) => recordingOf(rel));
			if (!sources.every(Boolean)) {
				const [reason, note] = unmeasuredReason(expected[sources.findIndex((source) => !source)]);
				group.notMeasured.push(notMeasured({ name: probe, path }, ...(note ? [reason, note] : probeReason(path, reason))));
				continue;
			}
			measured++;
			if (sources.includes('automation')) automation++;
			// (a probe that differs is drawn as the share of its results that match, a client's and a server's run together)
			const total = runs.reduce((sum, [, row]) => sum + row.total, 0);
			const missing = runs.reduce((sum, [, row]) => sum + row.missing, 0);
			if (missing === 0) {
				group.match++;
				group.passing.push({ name: probe, path });
			} else group.failing.push({ name: probe, path, match: total - missing, total });
			if (runs.every(([, row]) => Array.isArray(row.lines))) {
				const lines = [], differ = [];
				for (const [set, row] of runs) {
					if (row.lines.length !== row.total || row.differ?.length !== row.missing) throw new Error(`collect: the ${set} record of ${row.name} counts ${row.missing} / ${row.total} but lists ${row.differ?.length} / ${row.lines.length}`);
					const side = (line) => (paired || line === null ? line : `${set}: ${line}`);
					for (const [index, line] of row.differ) differ.push([lines.length + index, side(line)]);
					lines.push(...row.lines.map(side));
				}
				(results[name] ??= Object.create(null))[probe] = { lines, differ };
			}
			for (const [set] of runs) files.push(`${expectedDir(set)}/${base}.txt`);
		}
		return group;
	});
	return { groups, results, files, measured, automation };
}

// The documented surface of a category (tools/parity-page/documented/<name>.json: each member, enum item, datatype member or
// library function a game script can use, with its reference page, listed from Roblox's creator-docs) less what some
// case on the page exercises (any probe, client, server or paired, and any physics scenario): what is left is Roblox
// behaviour with no case at all, each a case that isn't measured in the category's "Documented, no case" group. An entry counts
// as exercised when one case's source names its class and its member as
// words (a base class's or Player's member: the member alone, as a script reaches it through a subclass or an instance
// it was handed), an enum item or datatype member as `Enum.Kind.Item` / `Kind.member`, `Kind.Item` or `Kind.member`.
export const DOCUMENTED = 'tools/parity-page/documented';
const REACHED_THROUGH = new Set(['BaseRemoteEvent', 'BasePart', 'Constraint', 'JointInstance', 'BodyMover', 'WorldRoot', 'GlobalDataStore',
	'NetworkPeer', 'NetworkReplicator', 'ControllerBase', 'ControllerSensor', 'Player', 'Workspace', 'DataStoreKeyInfo', 'DataStoreObjectVersionInfo']);
const word = (name) => new RegExp(`(^|[^A-Za-z0-9_])${name.replace(/[.]/g, '\\.')}($|[^A-Za-z0-9_])`);
export function documentedGaps(entries, sources) {
	return entries.filter(({ name }) => {
		let needs;
		const enumItem = /^Enum\.([A-Za-z0-9_]+)\.([A-Za-z0-9_]+)$/.exec(name);
		if (enumItem) needs = [[word(`${enumItem[1]}.${enumItem[2]}`)]];
		else {
			const [, owner, member] = /^([A-Za-z0-9_]+)[.:]([A-Za-z0-9_]+)$/.exec(name) ?? [];
			if (!owner) throw new Error(`collect: the documented entry ${name} is not Class.member, Class:Method or Enum.Kind.Item`);
			// (a datatype's or library's member is written through its name; an instance's through any variable)
			const through = /^[a-z]/.test(owner) || ['RaycastParams', 'RaycastResult', 'OverlapParams', 'PhysicalProperties'].includes(owner);
			needs = through ? [[word(`${owner}.${member}`)], [word(owner), word(member)]] : REACHED_THROUGH.has(owner) ? [[word(member)]] : [[word(owner), word(member)]];
		}
		return !sources.some((source) => needs.some((all) => all.every((re) => re.test(source))));
	});
}

export function readDocumented(name) {
	const rel = `${DOCUMENTED}/${name}.json`;
	const list = JSON.parse(text(rel));
	if (!/^docs https:\/\/github\.com\/Roblox\/creator-docs\//.test(list.source ?? '') || !Array.isArray(list.entries)) throw new Error(`collect: ${rel} names no creator-docs source or lists no entries`);
	return list.entries.map((entry) => ({ ...entry, path: rel }));
}

// The group of a category's documented entries no case exercises, or null when every one has a case
function gapGroup(entries, sources) {
	const gaps = documentedGaps(entries, sources);
	if (!gaps.length) return null;
	return { name: 'Documented, no case', title: 'Documented members without a test', total: gaps.length, match: 0, failing: [], notMeasured: gaps.map((entry) => notMeasured(entry, 'no-test')) };
}

// The source of every case on the page: the probes (tools/parity/probes, paired ones in loopback/) and the physics
// scenarios
let sources = null;
export function caseSources() {
	if (sources) return sources;
	const luau = (dir) => readdirSync(join(ROOT, dir)).filter((file) => file.endsWith('.luau')).map((file) => text(`${dir}/${file}`));
	sources = [...luau(probesDir('client')), ...luau(probesDir('loopback')), ...physicsScenarios().map((name) => text(`${PHYSICS}/scenarios/${name}.luau`))];
	return sources;
}

// Each probe file's outcome on every side it runs on, by its path: why it isn't measured when a side's expected lines have no allowed
// source, 'differs' when a line of any side does, else 'match' (as listedGroups scores a listed probe)
export function sideStatuses(rows, recordingOf) {
	const worst = (status) => (status === 'match' ? 0 : status === 'differs' ? 1 : 2);
	const statuses = new Map();
	for (const [set, list] of Object.entries(rows)) {
		for (const row of list) {
			const path = `${probesDir(set)}/${row.name}.luau`;
			const rel = `${expectedDir(set)}/${row.name}.txt`;
			const status = !recordingOf(rel) ? unmeasuredReason(rel)[0] : row.missing > 0 ? 'differs' : 'match';
			if (!statuses.has(path) || worst(status) > worst(statuses.get(path))) statuses.set(path, status);
		}
	}
	return statuses;
}

// The Networking category and its probes' results (by group, then probe, when the records carry lines) from the three
// sets' records (listedGroups), and its documented members (documented/networking.json), each a case that matches when a
// probe that declares it (`-- members:`) matches on every side. Every entry stays in the count: a case that only names a
// member takes nothing out of it. `recordingOf`, `documented` and `declared` stand in for the files in tests.
export function networkingCategory(rows, { recordingOf = recording, documented = readDocumented('networking'), declared = declaredByProbe(), listed = networkingGroups() } = {}) {
	const { groups, results, files, measured, automation } = listedGroups(listed, rows, recordingOf, 'Networking');
	if (documented.length) groups.push(memberGroup('Documented members', documented, declaringProbes(sideStatuses(rows, recordingOf), declared)));
	const found = versions(files);
	const category = {
		id: 'networking',
		name: 'Networking',
		match: 'Remotes, replication, streaming and data stores that behave the same as in Roblox.',
		...(found.length ? { roblox: `Roblox Studio ${found.join(' and ')} and Roblox's documentation` } : {}),
		how: [
			'Each script runs on a server, on a client or on both together, and prints what arrives on each side. It matches when every side prints the same lines as in Roblox. These scripts are in Script API too.',
			...(automation ? [automationNote(automation, measured, 'scripts')] : []),
			'"Documented members" lists every member, enum item and function of the remotes, players, replication, streaming, data store, memory store, messaging and encoding APIs in Roblox\'s reference. A member matches when a script that tests it matches on every side.',
		],
		groups,
	};
	return { category, results };
}

// The physics category from run.mjs --ci --out <dir>'s scoreboard
export function physicsBoard(dir, options) {
	const board = join(dir, 'scoreboard.json');
	if (!existsSync(board)) throw new Error(`collect: no physics scoreboard in ${dir}: run tests/physics.rs with R_ENGINE_PARITY_RECORDS set`);
	return physicsCategory(read(board), options);
}

// Every scenario in the repository (tools/physics/scenarios/<group>/<name>.luau), by name: each is a case on the page,
// scored by CI or not
export function physicsScenarios(root = join(ROOT, PHYSICS, 'scenarios')) {
	const names = [];
	const walk = (dir, prefix) => {
		for (const entry of readdirSync(dir, { withFileTypes: true })) {
			if (entry.isDirectory()) walk(join(dir, entry.name), `${prefix}${entry.name}/`);
			else if (prefix && entry.name.endsWith('.luau')) names.push(`${prefix}${entry.name.slice(0, -'.luau'.length)}`);
		}
	};
	walk(root, '');
	return names.sort();
}

// What recorded a scenario's Roblox takes (tools/physics/expected/<name>.json), or false: 'studio' for an unmodified Studio
// through its documented APIs, 'automation' for maintainers with our own automation tool (a top-level `recordedWith:
// "studio-automation"`, its recording under automation/). The file names the recording in `recording` and its checksum in `recordingSha256`
// (tools/physics/import.mjs writes both; truth.mjs isRecorded is the scorer's side). The Studio 0.747 takes the repository
// holds came from a simulator (the physics tool's capture command, removed 2026-12-16) and name none: they still score
// r-engine for regressions (run.mjs --ci, known.json), but here such a scenario isn't measured.
export function physicsRecorded(name) {
	const rel = `${PHYSICS}/expected/${name}.json`;
	if (!existsSync(join(ROOT, rel))) return false;
	return recordedBy(read(join(ROOT, rel)), name);
}

// The same of one file's contents
export function recordedBy(truth, name) {
	if (typeof truth.recording !== 'string' || !/^[0-9a-f]{64}$/.test(truth.recordingSha256 ?? '')) return false;
	if (truth.recordedWith === undefined) return truth.recording.startsWith(`physics/${name}/`) && 'studio';
	return truth.recordedWith === 'studio-automation' && truth.recording.startsWith(`automation/physics/${name}/`) && 'automation';
}

// The Studio build that recorded a scenario's takes, by its file, or null
export function physicsStudio(name) {
	try {
		const { studio } = read(join(ROOT, PHYSICS, 'expected', `${name}.json`));
		return /^\d+\.\d+\./.test(studio ?? '') ? studio : null;
	} catch {
		return null;
	}
}

// Why a scenario isn't measured: it has no takes an allowed source recorded (an older file, or none at all), or its takes aren't
// where CI can read them, or they cover only part of its run
const hasTakes = (name) => existsSync(join(ROOT, PHYSICS, 'expected', `${name}.json`));
const physicsReason = (name, source, taken, reference) => (!source ? (taken(name) ? 'old-source' : 'no-recording') : reference && reference.storage === 'repository' ? 'recording-incomplete' : 'recording-elsewhere');

// What the page calls each folder of scenarios
const SCENES = {
	assemblies: 'Joined parts', bounce: 'Bouncing', chaos: 'Chaotic scenes', characters: 'Characters', 'core-review': 'World models', drop: 'Falling parts',
	events: 'Touch events and explosions', filters: 'Collision filters', friction: 'Friction', fuzz: 'Random scenes', games: 'Scenes from games', gravity: 'Gravity',
	kinematic: 'Conveyors and moving platforms', 'legacy-joints': 'Older joints', limits: 'Overlaps and world limits', machines: 'Machines', 'measure-constraints': 'Constraints, one at a time',
	'measure-contact': 'Contacts, one at a time', 'measure-humanoid': 'Humanoid, one rule at a time', 'measure-movers': 'Skateboard platforms', movers: 'Movers',
	'perf-baseline': 'Large scenes, second set', perf: 'Large scenes', rolling: 'Rolling', seed: 'Basic scenes', shapes: 'Part shapes', sleep: 'Parts coming to rest',
	stacking: 'Stacks', vehicles: 'Vehicles',
};

// The physics category: every scenario in the repository is a case. One matches only when CI scored it, over its whole
// run, against takes in the repository that an allowed source recorded (physicsRecorded); takes only in a local archive or
// from a simulator, or none at all, leave it not measured. `scenarios`, `recorded`, `studioOf` and `taken` stand in for the files in tests.
export function physicsCategory(report, { scenarios = physicsScenarios(), recorded = physicsRecorded, studioOf = physicsStudio, taken = hasTakes, documented = readDocumented('physics'), exercised = caseSources(), rows = null, recordingOf = recording, listed = physicsProbeGroups() } = {}) {
	if (report.solver !== 'legacy') throw new Error(`collect: the physics scoreboard scores the ${report.solver} solver`);
	const byGroup = new Map();
	const add = (name) => {
		const group = name.split('/')[0];
		if (!byGroup.has(group)) byGroup.set(group, { name: group, ...(SCENES[group] ? { title: SCENES[group] } : {}), total: 0, match: 0, failing: [], passing: [], notMeasured: [] });
		const g = byGroup.get(group);
		g.total++;
		return [g, { name: name.split('/').slice(1).join('/') || name, path: `${PHYSICS}/scenarios/${name}.luau` }];
	};
	const scored = new Set();
	// (the scenarios scored against takes an allowed source recorded: only they name a Studio, the one that recorded them)
	let measured = 0, automation = 0;
	const studios = new Set();
	for (const row of report.rows) {
		// (an outcome this page does not know might be a match or a miss: refuse it rather than guess)
		if (!['exact', 'within-spread', 'diverged', 'error'].includes(row.status)) throw new Error(`collect: ${row.name} has the unknown outcome ${row.status}`);
		if (scored.has(row.name)) throw new Error(`collect: the physics scoreboard lists ${row.name} twice`);
		scored.add(row.name);
		const [g, scenario] = add(row.name);
		const source = recorded(row.name);
		const onRunner = row.reference?.storage === 'repository' && row.reference?.coverage === 'full';
		if (physicsClass(row) === 'missing' || !onRunner || !source) {
			g.notMeasured.push(notMeasured(scenario, physicsClass(row) === 'missing' && source ? 'no-recording' : physicsReason(row.name, source, taken, row.reference)));
			continue;
		}
		if (source === 'automation') automation++;
		studios.add((studioOf(row.name) ?? report.studio).split('.').slice(0, 2).join('.'));
		if (row.timeCoverage !== 'partial' && (row.status === 'exact' || row.status === 'within-spread')) { g.match++; g.passing.push(scenario); measured++; }
		else { g.failing.push({ ...scenario, ...physicsMiss(row) }); measured++; }
	}
	// (a scenario CI did not score, its takes not in the repository or none at all, is a case all the same)
	for (const name of scenarios) {
		if (scored.has(name)) continue;
		const [g, scenario] = add(name);
		g.notMeasured.push(notMeasured(scenario, physicsReason(name, recorded(name), taken)));
	}
	if (byGroup.size === 0) throw new Error('collect: no physics scenario: neither the scoreboard nor tools/physics/scenarios lists one');
	const gaps = gapGroup(documented, exercised);
	// (the documented-behaviour probes, from the probe records, when the caller has them)
	const probes = rows ? listedGroups(listed, rows, recordingOf, 'Physics') : { groups: [], files: [], measured: 0, automation: 0 };
	const on = [...new Set([...studios, ...versions(probes.files)])].sort();
	return {
		id: 'physics',
		name: 'Physics',
		match: 'Physics scenes and rules that r-engine simulates the same as Roblox.',
		// (a Studio is named only when an accepted recording measured a scene; the scripts name theirs)
		roblox: `${on.length ? `Roblox Studio ${on.join(' and ')} and ` : ''}Roblox's documentation`,
		how: [
			'Each scene is built by a script and runs in r-engine and in Roblox, with its default physics solver. Both record where its parts are, how fast they move and what they touch, in every frame. A scene matches when r-engine is as close to Roblox\'s recordings in every frame as those recordings are to each other.',
			...(automation ? [automationNote(automation, measured, 'recorded scenes')] : []),
			'The "Documented" groups are scripts that check rules Roblox\'s documentation states, and the "Recorded" groups are scripts compared with what Roblox Studio printed. They match when r-engine prints every line.',
			...(probes.automation ? [automationNote(probes.automation, probes.measured, 'scripts')] : []),
			...(gaps ? ['"Documented members without a test" lists each member of the constraints, joints, movers, collisions, assemblies, spatial queries, Humanoid and controllers in Roblox\'s reference that nothing here tests yet.'] : []),
		],
		// (the groups with most matching first, then by name; the documented entries with no case last)
		groups: [...[...byGroup.values()].sort((a, b) => b.match / b.total - a.match / a.total || a.name.localeCompare(b.name)), ...probes.groups, ...(gaps ? [gaps] : [])],
	};
}

// The scorer's class of a scenario: exact, within-spread or diverged as scored, and for a scenario it could not score,
// missing (no Roblox takes), incomplete (r-engine's and Roblox's runs did not share enough simulated time) or error.
export function physicsClass(row) {
	if (row.status !== 'error') return row.status;
	const error = row.error ?? '';
	if (error === 'missing truth') return 'missing';
	if (error.startsWith('incomplete')) return 'incomplete';
	return 'error';
}

// How far a scenario that differs gets, for its small bar on the page: the frames before its first divergence, or the
// frames its run shared with Roblox's when it matched over a partial run. A scenario with neither (an error) gets a
// note. The full detail stays in the scoreboard CI writes.
export function physicsMiss(row) {
	const frames = Number.isInteger(row.frames) && row.frames > 0 ? row.frames : null;
	if (row.status === 'error') return { note: physicsClass(row) === 'incomplete' ? 'The two runs cover different stretches of time' : 'The run stopped with an error' };
	if (frames && Number.isInteger(row.first?.frame) && row.first.frame >= 0) return { match: Math.min(row.first.frame, frames - 1), total: frames, unit: 'frames' };
	const shared = Object.values(row.sides ?? {}).map((side) => side.alignment).filter((a) => a?.coverage === 'partial' && Number.isInteger(a.lastGridFrame) && Number.isInteger(a.requestedFrames));
	if (shared.length) {
		const total = Math.max(...shared.map((a) => a.requestedFrames));
		const match = Math.min(...shared.map((a) => a.lastGridFrame));
		if (total > 0 && match >= 0 && match < total) return { match, total, unit: 'frames' };
	}
	return row.timeCoverage === 'partial' ? { note: 'It was compared over part of its run only' } : {};
}

function main(argv) {
	const opts = { repo: process.env.GITHUB_REPOSITORY, commit: process.env.GITHUB_SHA };
	for (let i = 0; i < argv.length; i += 2) opts[argv[i].replace(/^--/, '')] = argv[i + 1];
	if (!opts.records || !opts.out || !opts.repo || !opts.commit) throw new Error('usage: collect.mjs --records <dir> --out <parity.json> [--results <results.json>] [--repo <owner/name>] [--commit <sha>]');
	const collected = collect(opts.records, opts);
	writeFileSync(opts.out, `${JSON.stringify(collected.data, null, '\t')}\n`);
	// (compact: the probes' lines are most of a run's output)
	if (opts.results) writeFileSync(opts.results, `${JSON.stringify(collected.results)}\n`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	try { main(process.argv.slice(2)); } catch (error) { console.error(error.message); process.exit(1); }
}
