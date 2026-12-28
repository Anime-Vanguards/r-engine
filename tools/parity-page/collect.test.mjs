// node --test tools/parity-page/collect.test.mjs: r-engine's collect.mjs reads the probe records tests/parity.rs writes, with
// each probe's results, and the physics scoreboard as run.mjs --ci --out writes it, and
// refuses anything else; its Networking category counts each listed probe once and leaves no remote or replication
// probe out.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';
import { unmeasuredReason, askedBy, caseSources, checkHeld, coverageGroups, declaredMembers, documentedGaps, NETWORKING as LISTED_NETWORKING, markedProbes, networkingCategory, networkingGroups, PHYSICS_PROBES as LISTED_PHYSICS, physicsBoard, physicsProbeGroups, probeMarker, withMarkedProbes, physicsCategory, physicsRecorded, recordedBy, physicsScenarios, probeGroup, probeStatuses, readDocumented, recording, headerSource, scriptsCategory, unrecordedProbes, probeReason } from './collect.mjs';
import { readReference, scriptable } from './members.mjs';
import { renderSite, validate, validateResults } from './render.mjs';
import { hidesState } from './states.mjs';

const PARITY = join(dirname(fileURLToPath(import.meta.url)), '..', 'parity');

// (the physics scoring as it reads with every take an allowed recording and no scenario besides the board's: the tests
// at the end hold the rules for those)
const allowed = { scenarios: [], recorded: () => true, taken: () => true, documented: [] };
const away = (g) => (g.notMeasured ?? []).map((c) => [c.name, c.reason]);
// (Networking with its probes alone, no documented surface)
// The probes Networking and Physics score: the lists' and the markers'
const NETWORKING = networkingGroups();
const PHYSICS_PROBES = physicsProbeGroups();

const probesOnly = { documented: [] };

const row = (name, status, storage = 'repository') => ({ name, status, reference: { storage, coverage: 'full' } });
const board = (solver, studio) => ({ solver, studio, rows: [row('drop/cube', 'exact'), row('drop/ball', 'diverged'), row('drop/big', 'exact', 'local archive')] });

function layout(files) {
	const dir = mkdtempSync(join(tmpdir(), 'r-engine-parity-collect-'));
	for (const [rel, body] of Object.entries(files)) {
		mkdirSync(join(dir, rel, '..'), { recursive: true });
		writeFileSync(join(dir, rel), JSON.stringify(body));
	}
	return dir;
}

test('the physics category comes from the scoreboard', () => {
	const dir = layout({ 'scoreboard.json': board('legacy', '0.747.0.7471481') });
	try {
		const physics = physicsBoard(dir, allowed);
		assert.equal(physics.id, 'physics');
		assert.equal(physics.roblox, "Roblox Studio 0.747 and Roblox's documentation");
		// (the scenario whose takes are only in the local archive cannot be scored on a CI runner: a case that isn't measured)
		assert.deepEqual(physics.groups.map((g) => [g.name, g.match, g.total]), [['drop', 1, 3]]);
		assert.deepEqual(physics.groups[0].failing.map((f) => [f.name, f.note]), [['ball', undefined]]);
		assert.deepEqual([physics.groups[0].title, away(physics.groups[0])], ['Falling parts', [['big', 'recording-elsewhere']]]);
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
});

test('the physics category names the scoreboard\'s Studio only when a scenario was scored against an allowed recording', () => {
	const unrecorded = physicsCategory(board('legacy', '0.747.0.7471481'), { ...allowed, recorded: () => false });
	assert.equal(unrecorded.roblox, 'Roblox\'s documentation');
	const local = physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows: [row('drop/big', 'exact', 'local archive')] }, allowed);
	assert.equal(local.roblox, 'Roblox\'s documentation');
});

test('a missing or mislabelled scoreboard fails', () => {
	const cases = [
		[{}, /no physics scoreboard/],
		[{ 'scoreboard.json': { build: 'x', solvers: {}, rows: [] } }, /scores the undefined solver/],
	];
	for (const [files, error] of cases) {
		const dir = layout(files);
		try {
			assert.throws(() => physicsBoard(dir, allowed), error);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	}
});

test('a scenario that differs is a small bar of its frames before it diverges, or that its run shared, or a note', () => {
	const reference = { storage: 'repository', coverage: 'full' };
	const sides = { server: { alignment: { coverage: 'partial', lastGridFrame: 11, requestedFrames: 240 } } };
	const rows = [
		{ name: 'chaos/chain', reference, status: 'diverged', timeCoverage: 'partial', frames: 142, first: { frame: 7 }, sides },
		{ name: 'chaos/late', reference, status: 'diverged', frames: 50, first: { frame: 80 } },
		{ name: 'chaos/short', reference, status: 'exact', timeCoverage: 'partial', frames: 240, sides },
		{ name: 'chaos/broken', reference, status: 'error', error: 'a long message with numbers 0.00037 241', frames: 240 },
		{ name: 'chaos/bare', reference, status: 'diverged' },
	];
	const category = physicsCategory({ solver: 'legacy', studio: '0.747', rows }, allowed);
	assert.equal(category.groups[0].match, 0);
	assert.deepEqual(category.groups[0].failing.map(({ path, ...f }) => f), [
		{ name: 'chain', match: 7, total: 142, unit: 'frames' },
		{ name: 'late', match: 49, total: 50, unit: 'frames' },
		{ name: 'short', match: 11, total: 240, unit: 'frames' },
		{ name: 'broken', note: 'The run stopped with an error' },
		{ name: 'bare' },
	]);
	assert.equal(category.groups[0].failing[0].path, 'tools/physics/scenarios/chaos/chain.luau');
	const data = { schema: 2, engine: 'r-engine', repo: 'owner/r-engine', commit: '0'.repeat(40), version: null, measured: '2026-12-03T00:00:00Z', categories: [category] };
	assert.deepEqual(validate(data), []);
	const html = renderSite(data).find((p) => p.dir === 'physics/chaos/').html;
	assert.match(html, /<span class="name">chain<\/span><span class="bar"[^>]*><span class="matches" style="flex-grow:7"><\/span><span class="differs" style="flex-grow:135"><\/span><\/span><span class="share">4\.9%<\/span>/);
	assert.doesNotMatch(html, /0\.00037|incomplete time coverage/);
	// (no frame by frame results: a scenario is a row without a link)
	assert.doesNotMatch(html, /<a class="row"/);
});

test('a scenario with no takes, or none a CI runner can score, is not measured; one whose run stopped or fell short differs', () => {
	const reference = { storage: 'repository', coverage: 'full' };
	const rows = [
		{ name: 'drop/cube', reference, status: 'exact' },
		{ name: 'drop/near', reference, status: 'within-spread' },
		// (no Roblox takes yet: not measured, in the total, though it has no reference at all)
		{ name: 'drop/new', status: 'error', error: 'missing truth' },
		{ name: 'drop/short', reference, status: 'error', error: 'incomplete simulated-time coverage' },
		{ name: 'drop/phase', reference, status: 'error', error: 'incomplete birth-phase coverage' },
		{ name: 'drop/odd', reference, status: 'error', error: 'Full reference unavailable. Restore object 0123' },
		// (takes only in a local archive: a CI runner cannot score it, so it isn't measured)
		{ name: 'drop/far', reference: { storage: 'local archive', coverage: 'full' }, status: 'error', error: 'incomplete simulated-time coverage' },
	];
	const [group] = physicsCategory({ solver: 'legacy', studio: '0.747', rows }, allowed).groups;
	assert.deepEqual([group.match, group.total], [2, 7]);
	const short = 'The two runs cover different stretches of time';
	assert.deepEqual(group.failing.map((f) => [f.name, f.note]), [['short', short], ['phase', short], ['odd', 'The run stopped with an error']]);
	assert.deepEqual(away(group), [['new', 'no-recording'], ['far', 'recording-elsewhere']]);
	// (takes that cover part of the run only)
	const partial = physicsCategory({ solver: 'legacy', studio: '0.747', rows: [{ name: 'drop/half', reference: { storage: 'repository', coverage: 'partial' }, status: 'exact' }] }, allowed).groups[0];
	assert.deepEqual(away(partial), [['half', 'recording-incomplete']]);
});

test('an outcome the page does not know fails', () => {
	const rows = [{ name: 'drop/cube', status: 'matches-b', reference: { storage: 'repository', coverage: 'full' } }];
	assert.throws(() => physicsCategory({ solver: 'legacy', studio: '0.747', rows }, allowed), /unknown outcome matches-b/);
});

test('a matched scenario is listed by name among the matching ones', () => {
	const category = physicsCategory(board('legacy', '0.747.0.1'), allowed);
	assert.deepEqual(category.groups[0].passing, [{ name: 'cube', path: 'tools/physics/scenarios/drop/cube.luau' }]);
});

// (real probes, as probeGroup reads each one's file for the rendered directive)
const probe = (name, lines, differ) => ({ name, total: lines.length, missing: differ.length, lines, differ });
// (every probe recorded in Studio, none waiting for a recording: the counting alone)
const recorded = { recordingOf: () => 'studio', unrecorded: [] };

test('every probe is a case with its results: the ones that differ with their counts, the others by name', () => {
	const rows = [probe('animation_clips', ['a', 'b', 'c'], [[1, 'B']]), probe('arg_checks', ['x'], []), probe('errors', ['e1', 'e2'], [[0, null], [1, null]])];
	const made = probeGroup('client', 'Client', rows, recorded);
	assert.deepEqual(made.group, {
		name: 'Client',
		title: 'Scripts on a client',
		total: 3,
		match: 1,
		failing: [
			{ name: 'animation_clips', path: 'tools/parity/probes/animation_clips.luau', match: 2, total: 3 },
			{ name: 'errors', path: 'tools/parity/probes/errors.luau', match: 0, total: 2 },
		],
		passing: [{ name: 'arg_checks', path: 'tools/parity/probes/arg_checks.luau' }],
		notMeasured: [],
	});
	assert.deepEqual({ ...made.results }, {
		animation_clips: { lines: ['a', 'b', 'c'], differ: [[1, 'B']] },
		arg_checks: { lines: ['x'], differ: [] },
		errors: { lines: ['e1', 'e2'], differ: [[0, null], [1, null]] },
	});
	const data = { schema: 2, engine: 'r-engine', repo: 'o/r', commit: 'c', measured: 'm', categories: [{ id: 'scripts', name: 'Script API', match: 'm', roblox: 'r', groups: [made.group] }] };
	assert.deepEqual(validate(data), []);
	assert.deepEqual(validateResults(data, { schema: 2, engine: 'r-engine', commit: 'c', categories: { scripts: { Client: made.results } } }), []);
	// (loopback probes live in their own folder)
	assert.equal(probeGroup('loopback', 'Client and server', [probe('character_placement', ['a'], [])], recorded).group.passing[0].path, 'tools/parity/probes/loopback/character_placement.luau');
});

test('the command writes parity.json and, with --results, the results that go with it', () => {
	// (the probes Networking lists have records too: it fails on a listed probe without one)
	const net = networkingRows({ 'loopback:remote_values': 1 });
	// (tween_args is recorded in a Studio play test on both sides and character_placement by the automation tool; table_stores
	// has no recording that counts and says why, so it isn't measured and has no results)
	const records = layout({
		'probes-client.json': [probe('tween_args', ['a', 'b', 'c'], [[1, 'B']]), probe('table_stores', ['x'], []), ...net.client],
		'probes-server.json': [probe('tween_args', ['a'], []), ...net.server],
		'probes-loopback.json': [probe('character_placement', ['a'], [[0, null]]), ...net.loopback],
		'physics/scoreboard.json': board('legacy', '0.747.0.1'),
	});
	try {
		const out = join(records, 'parity.json'), results = join(records, 'results.json');
		const run = spawnSync(process.execPath, [fileURLToPath(new URL('./collect.mjs', import.meta.url)), '--records', records, '--out', out, '--results', results, '--repo', 'o/r', '--commit', 'c'], { encoding: 'utf8' });
		assert.equal(run.status, 0, run.stderr);
		const data = JSON.parse(readFileSync(out, 'utf8')), written = JSON.parse(readFileSync(results, 'utf8'));
		assert.deepEqual(validate(data), []);
		assert.deepEqual(validateResults(data, written), []);
		assert.deepEqual(data.categories.map((c) => c.id), ['scripts', 'networking', 'physics']);
		// (a Networking probe has results only when its expected lines have an allowed source)
		const values = written.categories.networking?.['Remote arguments']?.['loopback/remote_values'];
		if (recording('tools/parity/expected/loopback/remote_values.txt')) assert.deepEqual(values.differ, [[0, null]]);
		else assert.equal(values, undefined);
		// (the docs-sourced loopback probes Networking and Physics list are script probes too)
		assert.deepEqual(Object.keys(written.categories.scripts), ['Client', 'Server', 'Client and server']);
		assert.deepEqual(written.categories.scripts['Client and server'].character_placement, { lines: ['a'], differ: [[0, null]] });
		assert.ok(written.categories.physics?.['Documented: collisions']?.['loopback/docs_collision_registry']);
		assert.deepEqual(written.categories.scripts.Client.tween_args, { lines: ['a', 'b', 'c'], differ: [[1, 'B']] });
		assert.equal(written.categories.scripts.Client.table_stores, undefined);
		const [client, server, paired] = data.categories[0].groups;
		// (the listed probes' rows all match, and the docs-sourced ones among them count; tween_args matches on the server)
		const listed = (set) => net[set].filter((r) => recording(`tools/parity/expected/${set === 'client' ? '' : set === 'server' ? 'server/' : 'loopback/'}${r.name}.txt`)).length;
		// (remote_values differs by a line in these records, which counts once its expected lines have an allowed source)
		const differing = recording('tools/parity/expected/loopback/remote_values.txt') ? 1 : 0;
		assert.deepEqual([client.match, server.match, paired.match], [listed('client'), 1 + listed('server'), listed('loopback') - differing]);
		assert.ok(client.notMeasured.some((f) => f.name === 'table_stores' && f.reason === 'not-recordable'));
		assert.ok(paired.failing.some((f) => f.name === 'character_placement'));
		// (every total is what matches, differs and isn't measured, and no case that differs says in its note that it wasn't measured)
		for (const g of data.categories.flatMap((c) => c.groups)) {
			assert.equal(g.total, g.match + g.failing.length + (g.notMeasured ?? []).length, g.name);
			assert.ok(!g.failing.some((f) => hidesState(f.note)), g.name);
		}
		assert.match(data.categories[0].roblox, /^Roblox Studio 0\.751( and 0\.\d+)* and Roblox's documentation$/);
	} finally {
		rmSync(records, { recursive: true, force: true });
	}
});

test('only a Studio play test recording or the docs are a source: earlier captures are none', () => {
	assert.equal(recording('tools/parity/expected/tween_args.txt'), 'studio');
	assert.equal(recording('tools/parity/expected/server/tween_args.txt'), 'studio');
	assert.equal(recording('tools/parity/expected/no_such_probe.txt'), null);
	const dir = mkdtempSync(join(PARITY, 'expected', '.collect-test-'));
	const rel = (file) => `tools/parity/expected/${dir.split(/[\\/]/).pop()}/${file}`;
	try {
		writeFileSync(join(dir, 'docs.txt'), '# source: docs https://create.roblox.com/docs/reference/engine/datatypes/Color3\na\n');
		writeFileSync(join(dir, 'elsewhere.txt'), '# source: docs https://example.com/color3\na\n');
		// (a header that only claims a play test, with no recording, is not one)
		writeFileSync(join(dir, 'claimed.txt'), "# engine: Roblox Studio 0.751.0.1, a Studio play test's client\na\n");
		assert.equal(recording(rel('docs.txt')), 'docs');
		assert.equal(recording(rel('elsewhere.txt')), null);
		assert.equal(recording(rel('claimed.txt')), null);
		// (our own automation tool's recordings are a source of their own: the marker and the header's recording both name it)
		const engine = '# engine: Roblox Studio 0.751.0.1, a client our own automation tool ran (script identity 2), two sessions agree; recording automation/client/x/2026-12-17-180000-a1b2c3';
		const play = "# engine: Roblox Studio 0.751.0.1, a Studio play test's client; recording parity/x/2026-12-17-180000-a1b2c3";
		const edit = "# engine: Roblox Studio 0.751.0.1, a Studio edit session's plugin code (nothing playing), two sessions agree; recording parity-edit/x/2026-12-20-180000-a1b2c3";
		for (const [lines, source] of [
			[['# recorded-with: studio-automation', engine, '# captured: 2026-12-17'], 'automation'],
			// (one from before the sources rules allowed the tool, or with no date, is none)
			[['# recorded-with: studio-automation', engine, '# captured: 2026-12-16'], null],
			[['# recorded-with: studio-automation', engine], null],
			[[engine], null],
			[['# recorded-with: studio-automation', play], null],
			[['# recorded-with: something-else', engine], null],
			[['# recorded-with: something-else', play], null],
			[[play], 'studio'],
			[[edit], 'studio'],
			[[edit.replace('; recording parity-edit/x/2026-12-20-180000-a1b2c3', '')], null],
			[["# engine: Roblox Studio 0.748.0.1, an edit session's plugin code (script identity 5)"], null],
			[['# recorded-with: something-else', edit], null],
		]) {
			writeFileSync(join(dir, 'tool.txt'), `${lines.join('\n')}\na\n`);
			assert.equal(recording(rel('tool.txt')), source, lines.join(' | '));
		}
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
});

test('a probe that cannot be measured says why in its own text, and only where it has no accepted recording', () => {
	assert.deepEqual(probeReason('p.luau', 'old-source', '-- What it asks.\n-- not measured (not-recordable): Nobody may call it.\nprint(1)'), ['not-recordable', 'Nobody may call it.']);
	assert.deepEqual(probeReason('p.luau', 'old-source', '-- What it asks.\nprint("-- not measured (no-test)")'), ['old-source']);
	assert.throws(() => probeReason('p.luau', 'old-source', '-- not measured: later'), /must read/);
	const rows = [{ name: 'character_blocking', total: 1, missing: 0 }, { name: 'errors', total: 14, missing: 1 }];
	const { group } = probeGroup('client', 'Client', [rows[1]], { recordingOf: () => null, unrecorded: ['table_stores'] });
	assert.deepEqual(away(group), [['errors', 'old-source'], ['table_stores', 'not-recordable']]);
	assert.ok(group.notMeasured[1].note && group.notMeasured[1].note.length < 160);
	const measured = probeGroup('client', 'Client', rows, { recordingOf: () => 'studio', unrecorded: [], stopped: () => false }).group;
	assert.deepEqual([measured.match, measured.failing.length, measured.notMeasured.length], [1, 1, 0]);
});

test('a probe held.json holds is not measured, whatever its expected file says it came from', () => {
	// (files of the repository whose headers name a source: one from Studio, one from our own automation tool)
	const why = 'Its lines follow the computer that recorded them.';
	const [play, tool] = ['tools/parity/expected/tween_args.txt', 'tools/parity/expected/docs_base_part_csg.txt'];
	assert.deepEqual([recording(play, {}), recording(tool, {})], ['studio', 'automation']);
	for (const recorder of ['any', 'studio']) assert.equal(recording(play, { 'client/tween_args': { recorder, why } }), null, recorder);
	assert.equal(recording(play, { 'server/tween_args': { recorder: 'any', why } }), 'studio');
	assert.equal(recording(tool, { 'client/docs_base_part_csg': { recorder: 'any', why } }), null);
	assert.equal(recording(tool, { 'client/docs_base_part_csg': { recorder: 'studio', why } }), 'automation');
	assert.deepEqual(unmeasuredReason(play, { 'client/tween_args': { recorder: 'any', why } }), ['recording-unclear', why]);
	assert.deepEqual(unmeasuredReason(play, {}), ['old-source']);
	// (a row must name a probe's side and say whose recordings and why)
	const row = { recorder: 'any', why: 'Its lines follow the frame rate.' };
	assert.deepEqual(checkHeld({ 'client/tween_args': row }), { 'client/tween_args': row });
	for (const [side, wrong] of [['client/no_such_probe', row], ['tween_args', row], ['client/tween_args', { why: row.why }], ['client/tween_args', { recorder: 'any' }], ['client/tween_args', { recorder: 'any', why: 'not measured yet' }]]) {
		assert.throws(() => checkHeld({ [side]: wrong }), /held\.json/, JSON.stringify([side, wrong]));
	}
	// (the repository's own rows: each probe is in the total, with its row's reason, and no line of it has a results page)
	const held = JSON.parse(readFileSync(join(PARITY, 'held.json'), 'utf8'));
	for (const [set, name] of [['client', 'Client'], ['server', 'Server'], ['loopback', 'Client and server']]) {
		const sides = Object.entries(held).filter(([side, { recorder }]) => recorder === 'any' && side.startsWith(`${set}/`));
		const probes = sides.map(([side]) => side.slice(set.length + 1));
		const made = probeGroup(set, name, probes.map((probeName) => probe(probeName, ['x'], [])), { unrecorded: [] });
		assert.deepEqual([made.group.match, made.group.total, made.measured, Object.keys(made.results)], [0, probes.length, 0, []], set);
		assert.deepEqual(made.group.notMeasured.map((c) => [c.name, c.reason, c.note]), sides.map(([side, { why }]) => [side.slice(set.length + 1), 'recording-unclear', why]).sort(([a], [b]) => (a < b ? -1 : 1)));
	}
});

test('a probe with no allowed source, or with nothing recorded, is not measured: in the total, and no match', () => {
	// (real probe files, as probeGroup reads each one for the rendered directive; the sources stand in)
	const rows = [probe('arg_checks', ['x'], []), probe('errors', ['y'], []), probe('json', ['z'], [[0, 'Z']])];
	const recordingOf = (name) => ({ arg_checks: 'studio', json: 'docs' })[name] ?? null;
	const made = probeGroup('client', 'Client', rows, { recordingOf, unrecorded: ['style_timing'] });
	assert.deepEqual([made.group.match, made.group.total], [1, 4]);
	assert.deepEqual(made.group.failing.map((f) => [f.name, `${f.match}/${f.total}`]), [['json', '0/1']]);
	assert.deepEqual(away(made.group), [['errors', 'old-source'], ['style_timing', 'no-recording']]);
	assert.deepEqual(Object.keys(made.results).sort(), ['arg_checks', 'json']);
	assert.deepEqual([...made.sources].sort(), ['docs', 'studio']);
	const category = scriptsCategory([made.group], ['0.751'], true);
	assert.equal(category.roblox, 'Roblox Studio 0.751 and Roblox\'s documentation');
	const data = { schema: 2, engine: 'r-engine', repo: 'o/r', commit: 'c', measured: 'm', categories: [category] };
	assert.deepEqual(validate(data), []);
	// (the page counts the runs our own automation tool recorded)
	const tool = probeGroup('client', 'Client', rows, { recordingOf: () => 'automation', unrecorded: [] });
	assert.deepEqual([tool.automation, tool.measured], [3, 3]);
	assert.ok(scriptsCategory([tool.group], ['0.751'], false, tool).how.some((p) => p.startsWith('All 3 script runs here use recordings made with our own automation tool.')));
	assert.ok(!category.how.some((p) => /automation tool/.test(p)));
	// (the client folder's probes with no expected file wait for a recording; the server set has none such)
	// (table_stores needs a published place; a client's side of docs_http_requests_refused is studio_http_client_requests' question)
	assert.ok(unrecordedProbes('client').includes('table_stores'));
	assert.ok(!unrecordedProbes('client').includes('docs_http_requests_refused'));
	assert.deepEqual(unrecordedProbes('server'), []);
});

test('a side another probe asks is left to that probe, only while that one has an allowed recording', () => {
	const line = '-- What it asks.\n-- asked by json: The same calls on a client.\nprint(1)';
	assert.equal(askedBy('client', 'errors', line, () => 'studio'), 'json');
	assert.equal(askedBy('client', 'errors', 'print("-- asked by json: x")', () => 'studio'), null);
	assert.throws(() => askedBy('client', 'errors', line, () => null), /json has no allowed recording/);
	for (const wrong of ['-- asked by json', '-- asked by: x', '-- asked by errors: Itself.']) assert.throws(() => askedBy('client', 'errors', wrong, () => 'studio'), /must read/, wrong);
});

test('records without lines give counts alone, and records whose lines disagree with their counts fail', () => {
	const made = probeGroup('server', 'Server', [{ name: 'animation_clips', total: 3, missing: 1 }], recorded);
	assert.equal(made.group.failing[0].match, 2);
	assert.deepEqual(Object.keys(made.results), []);
	assert.throws(() => probeGroup('server', 'Server', [{ ...probe('animation_clips', ['a', 'b'], [[1, null]]), missing: 2 }], recorded), /counts 2 \/ 2 but lists 1 \/ 2/);
});

// Records as tests/parity.rs writes them for every probe Networking lists (a probes/ probe in the client and server sets, a
// paired one in the loopback set), ten lines each, all matching unless `missing` gives how many of the first differ (the
// first printed by neither engine, the others printed differently)
function networkingRows(missing = {}) {
	const rows = { client: [], server: [], loopback: [] };
	for (const { probes } of [...NETWORKING, ...PHYSICS_PROBES]) {
		for (const probe of probes) {
			const paired = probe.startsWith('loopback/');
			const name = paired ? probe.slice('loopback/'.length) : probe;
			for (const set of paired ? ['loopback'] : ['client', 'server']) {
				// (as tests/parity.rs writes them: a side with no expected file has no record)
				if (!existsSync(join(PARITY, 'expected', ...(set === 'client' ? [] : [set]), `${name}.txt`))) continue;
				const differ = Array.from({ length: missing[`${set}:${name}`] ?? 0 }, (_, index) => [index, index === 0 ? null : `${name} ${index} r-engine`]);
				const lines = Array.from({ length: 10 }, (_, index) => `${name} ${index}`);
				rows[set].push({ name, total: lines.length, missing: differ.length, lines, differ });
			}
		}
	}
	return rows;
}

test('every probe Networking and Physics list exists and has a capture', () => {
	for (const { probes } of [...NETWORKING, ...PHYSICS_PROBES]) {
		for (const probe of probes) {
			assert.ok(existsSync(join(PARITY, 'probes', `${probe}.luau`)), `${probe}: no probe file`);
			const captures = probe.startsWith('loopback/') ? [join(PARITY, 'expected', `${probe}.txt`)] : [join(PARITY, 'expected', `${probe}.txt`), join(PARITY, 'expected', 'server', `${probe}.txt`)];
			assert.ok(captures.some(existsSync), `${probe}: no capture`);
		}
	}
});

test('no remote, replication or several-client probe is left out of Networking', () => {
	const listed = new Set(NETWORKING.flatMap((group) => group.probes));
	const named = /^(remote_|replicat|clients_)/;
	const left = [
		...readdirSync(join(PARITY, 'probes')).filter((file) => named.test(file)).map((file) => file.replace(/\.luau$/, '')),
		...readdirSync(join(PARITY, 'probes', 'loopback')).filter((file) => named.test(file)).map((file) => `loopback/${file.replace(/\.luau$/, '')}`),
	].filter((probe) => !listed.has(probe));
	assert.deepEqual(left, []);
});

test('Networking: one case a probe, in the listed groups, a side that differs failing its probe', () => {
	const all = networkingCategory(networkingRows(), { ...probesOnly, recordingOf: () => 'studio' }).category;
	assert.deepEqual(all.groups.map((g) => g.name), NETWORKING.map((g) => g.name));
	for (const [index, g] of all.groups.entries()) {
		assert.deepEqual([g.match, g.total, g.failing], [NETWORKING[index].probes.length, NETWORKING[index].probes.length, []]);
		assert.deepEqual(g.passing.map((p) => p.name), NETWORKING[index].probes);
	}
	assert.match(all.roblox, /^Roblox Studio \d+\.\d+/);
	const made = networkingCategory(networkingRows({ 'server:json': 2, 'loopback:remote_values': 3, 'client:remote_call_order': 1, 'server:remote_call_order': 4 }), { ...probesOnly, recordingOf: () => 'studio' });
	const some = made.category;
	const failing = some.groups.flatMap((g) => g.failing.map((f) => [g.name, f.name, f.match, f.total]));
	assert.deepEqual(failing, [
		['Remote arguments', 'loopback/remote_values', 7, 10],
		['Remote calls and timing', 'remote_call_order', 15, 20],
		['Encoding', 'json', 18, 20],
	]);
	assert.equal(some.groups.find((g) => g.name === 'Remote calls and timing').failing[0].path, 'tools/parity/probes/remote_call_order.luau');
	const data = { schema: 2, engine: 'r-engine', repo: 'owner/r-engine', commit: '0'.repeat(40), version: null, measured: '2026-12-04T00:00:00Z', categories: [some] };
	assert.deepEqual(validate(data), []);
	// (results: a probes/ probe's client lines, then its server lines, each named by its side; a paired probe's as they are)
	const calls = made.results['Remote calls and timing'].remote_call_order;
	assert.equal(calls.lines.length, 20);
	assert.deepEqual([calls.lines[0], calls.lines[10]], ['client: remote_call_order 0', 'server: remote_call_order 0']);
	assert.deepEqual(calls.differ, [[0, null], [10, null], [11, 'server: remote_call_order 1 r-engine'], [12, 'server: remote_call_order 2 r-engine'], [13, 'server: remote_call_order 3 r-engine']]);
	assert.deepEqual(made.results['Remote arguments']['loopback/remote_values'].differ, [[0, null], [1, 'remote_values 1 r-engine'], [2, 'remote_values 2 r-engine']]);
	assert.deepEqual(validateResults(data, { schema: 2, engine: 'r-engine', commit: data.commit, categories: { networking: made.results } }), []);
});

test('Networking fails on a listed probe with no record', () => {
	const rows = networkingRows();
	rows.loopback = rows.loopback.filter((row) => row.name !== 'remote_values');
	assert.throws(() => networkingCategory(rows, probesOnly), /loopback\/remote_values has no record/);
});

test('a Networking probe whose expected lines have no allowed source on a side is not measured, with no results', () => {
	const rows = networkingRows({ 'loopback:remote_values': 3 });
	const made = networkingCategory(rows, { ...probesOnly, recordingOf: (rel) => (rel.endsWith('/server/json.txt') || rel.includes('remote_values') ? null : 'studio') });
	assert.deepEqual(made.category.groups.flatMap((g) => g.failing), []);
	// (json's client side has a recording and its server side none: the probe isn't measured)
	assert.deepEqual(made.category.groups.flatMap((g) => away(g).map((c) => [g.name, ...c])), [['Remote arguments', 'loopback/remote_values', 'old-source'], ['Encoding', 'json', 'old-source']]);
	assert.equal(made.results['Remote arguments']?.['loopback/remote_values'], undefined);
	assert.equal(made.results.Encoding?.json, undefined);
	assert.equal(made.category.groups.reduce((n, g) => n + g.total, 0), NETWORKING.reduce((n, g) => n + g.probes.length, 0));
	const data = { schema: 2, engine: 'r-engine', repo: 'owner/r-engine', commit: '0'.repeat(40), version: null, measured: '2026-12-16T00:00:00Z', categories: [made.category] };
	assert.deepEqual(validate(data), []);
	assert.equal(networkingCategory(rows, { ...probesOnly, recordingOf: () => null }).category.roblox, undefined);
	// (our own automation tool's recordings are named as that, with how many there are)
	const tool = networkingCategory(networkingRows(), { ...probesOnly, recordingOf: (rel) => (rel.includes('remote_values') ? 'automation' : 'studio') }).category;
	assert.ok(tool.how.some((p) => /^1 of the [\d,]+ scripts here uses a recording made with our own automation tool\./.test(p)));
	// (a headless session's capture is no allowed source, whatever the repository still holds: its header as such files had it, and
	// the same session named as a Studio play test's is one)
	const headless = '# engine: Roblox Studio 0.747.0.7471481, a headless play session of one server and one client in processes of their own (the server\'s half a server Script from the server\'s start, the client\'s half a job in the client; script identity 2; Workspace.SignalBehavior Deferred)';
	assert.equal(headerSource([headless, '# captured: 2026-11-19', 'server: a line']), null);
	assert.equal(headerSource(["# engine: Roblox Studio 0.751.630.7511057, a Studio play test's server and client; recording parity-loopback/p/2026-12-18-000000-000000", 'server: a line']), 'studio');
});

test('a physics scenario matches only against takes in the repository that name an allowed recording', () => {
	const rows = [row('drop/cube', 'exact'), row('drop/near', 'within-spread'), row('drop/ball', 'diverged')];
	const recorded = new Set(['drop/near', 'drop/ball']);
	const [group] = physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows }, { ...allowed, recorded: (name) => recorded.has(name) }).groups;
	// (cube's takes came from a simulator: not measured though r-engine matched them; ball diverged from a recording)
	assert.deepEqual([group.match, group.total], [1, 3]);
	assert.deepEqual([group.failing.map((f) => f.name), away(group)], [['ball'], [['cube', 'old-source']]]);
	// (takes our own automation tool recorded count, and the page says how many)
	const tool = physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows }, { ...allowed, recorded: (name) => recorded.has(name) && 'automation' });
	assert.deepEqual([tool.groups[0].match, tool.groups[0].total], [1, 3]);
	assert.ok(tool.how.some((p) => p.startsWith('All 2 recorded scenes here use recordings made with our own automation tool.')));
	// (the page names the Studio that recorded the measured takes; the scoreboard's own names the older ones, which don't count)
	const newer = physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows }, { ...allowed, recorded: (name) => recorded.has(name) && 'automation', studioOf: () => '0.751.0.1' });
	assert.match(newer.roblox, /^Roblox Studio 0\.751 and Roblox's documentation$/);
});

test('every scenario in the repository is a physics case, scored by CI or not', () => {
	const rows = [row('drop/cube', 'exact')];
	const category = physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows }, { ...allowed, scenarios: ['drop/cube', 'drop/new', 'vehicles/car'], recorded: (name) => name === 'drop/cube', taken: (name) => name !== 'vehicles/car' });
	assert.deepEqual(category.groups.map((g) => [g.name, g.match, g.total]), [['drop', 1, 2], ['vehicles', 0, 1]]);
	assert.deepEqual(away(category.groups[0]), [['new', 'old-source']]);
	assert.deepEqual(category.groups[1].notMeasured, [{ name: 'car', reason: 'no-recording', path: 'tools/physics/scenarios/vehicles/car.luau' }]);
	assert.throws(() => physicsCategory({ solver: 'legacy', studio: '0.747', rows: [row('drop/cube', 'exact'), row('drop/cube', 'exact')] }, allowed), /lists drop\/cube twice/);
	// (the repository's scenarios and takes: the Studio 0.747 ones came from a simulator and name no recording)
	const names = physicsScenarios();
	assert.ok(names.length > 700 && names.includes('seed/ball-drop') && names.every((n) => n.includes('/')), `${names.length} scenarios`);
	assert.equal(physicsRecorded('seed/ball-drop'), 'automation');
	const take = { recording: 'automation/physics/perf/pile-3000/one', recordingSha256: 'a'.repeat(64), recordedWith: 'studio-automation' };
	assert.deepEqual([take, { ...take, recordedWith: 'a simulator' }, { ...take, recording: undefined }, { ...take, recordedWith: undefined }].map((t) => recordedBy(t, 'perf/pile-3000')), ['automation', false, false, false]);
	assert.equal(physicsRecorded('no/such-scene'), false);
});

test('a documented entry no case exercises is not measured, in its category\'s last group', () => {
	const entries = [
		{ name: 'RemoteEvent:FireAllClients', path: 'tools/parity-page/documented/networking.json' },
		{ name: 'RemoteFunction:InvokeClient' },
		{ name: 'BasePart.AssemblyMass' },
		{ name: 'Enum.HumanoidStateType.Climbing' },
		{ name: 'Enum.HumanoidStateType.Seated' },
		{ name: 'RaycastParams.FilterType' },
		{ name: 'RaycastResult.Distance' },
		{ name: 'buffer.writei16' },
		{ name: 'Humanoid:TakeDamage' },
	];
	const sources = [
		'local E = Instance.new("RemoteEvent")\nE:FireAllClients(1)\nlocal f = Instance.new("RemoteFunction")',
		'print(part.AssemblyMass, Enum.HumanoidStateType.Climbing)',
		'local p = RaycastParams.new(); p.FilterType = Enum.RaycastFilterType.Include',
		// (a member named without its class, and a word inside another, exercise nothing)
		'local x = TakeDamage; buffer.writei16le(b, 0, 1)',
	];
	assert.deepEqual(documentedGaps(entries, sources).map((e) => e.name), ['RemoteFunction:InvokeClient', 'Enum.HumanoidStateType.Seated', 'RaycastResult.Distance', 'buffer.writei16', 'Humanoid:TakeDamage']);
	assert.throws(() => documentedGaps([{ name: 'loose' }], sources), /not Class.member/);
	const physics = physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows: [row('drop/cube', 'exact')] }, { ...allowed, documented: entries.slice(2, 5), exercised: sources });
	assert.deepEqual(physics.groups.map((g) => [g.name, g.match, g.total]), [['drop', 1, 1], ['Documented, no case', 0, 1]]);
	assert.deepEqual(away(physics.groups[1]), [['Enum.HumanoidStateType.Seated', 'no-test']]);
});

test('Networking counts every documented member, and only a probe that declares one and matches on each side matches it', () => {
	const documented = ['RemoteEvent:FireClient', 'RemoteEvent:FireServer', 'RemoteFunction:InvokeClient', 'Player:Kick', 'Enum.SignalBehavior.Deferred'].map((name) => ({ name }));
	const declared = new Map([
		['tools/parity/probes/loopback/remote_values.luau', ['RemoteEvent:FireClient', 'RemoteEvent:FireServer']],
		['tools/parity/probes/json.luau', ['RemoteEvent:FireServer', 'RemoteFunction:InvokeClient']],
		['tools/parity/probes/loopback/docs_net_kick.luau', ['Player:Kick']],
	]);
	// (json matches on the client and differs on the server: it matches nothing; docs_net_kick has no allowed source)
	const made = networkingCategory(networkingRows({ 'server:json': 1 }), { documented, declared, recordingOf: (rel) => (rel.includes('docs_net_kick') ? null : 'studio') });
	const last = made.category.groups.at(-1);
	assert.deepEqual([last.name, last.match, last.total], ['Documented members', 2, 5]);
	assert.deepEqual(last.passing.map((p) => [p.name, p.path]), [['RemoteEvent:FireClient', 'tools/parity/probes/loopback/remote_values.luau'], ['RemoteEvent:FireServer', 'tools/parity/probes/loopback/remote_values.luau']]);
	assert.deepEqual([last.failing.map((f) => f.name), away(last)], [['RemoteFunction:InvokeClient'], [['Player:Kick', 'old-source'], ['Enum.SignalBehavior.Deferred', 'no-test']]]);
	const data = { schema: 2, engine: 'r-engine', repo: 'owner/r-engine', commit: '0'.repeat(40), version: null, measured: '2026-12-17T00:00:00Z', categories: [made.category] };
	assert.deepEqual(validate(data), []);
	assert.throws(() => networkingCategory(networkingRows(), { documented, declared: new Map([['p/a.luau', ['Player:Kicks']]]), recordingOf: () => 'studio' }), /declares Player:Kicks/);
	// (the repository's own: every entry of the list is a case)
	const own = networkingCategory(networkingRows(), { recordingOf: () => 'studio' }).category.groups.at(-1);
	assert.equal(own.total, readDocumented('networking').length);
});

test('the documented lists come from creator-docs, each entry once, and the page\'s cases exercise part of them', () => {
	for (const name of ['networking', 'physics']) {
		const entries = readDocumented(name);
		assert.ok(entries.length > 200, `${name}: ${entries.length} entries`);
		assert.equal(new Set(entries.map((e) => e.name)).size, entries.length, `${name} lists an entry twice`);
		for (const e of entries) assert.match(e.url, /^https:\/\/create\.roblox\.com\/docs\/reference\/engine\//);
		// (with no case at all every entry is a gap; with the page's, some are not, and none may be left)
		assert.equal(documentedGaps(entries, []).length, entries.length, `${name}: an entry is no gap with no case`);
		const gaps = documentedGaps(entries, caseSources());
		assert.ok(gaps.length < entries.length, `${name}: ${gaps.length} of ${entries.length} with no case`);
	}
});

test('documented members: a member matches only when a probe that declares it matches', () => {
	assert.deepEqual(declaredMembers('-- parity: identity=2\n-- members: Vector3.new, Vector3:Lerp\n-- members: Vector3 + Vector3\nprint(1) -- members: task.wait\n'), ['Vector3.new', 'Vector3:Lerp', 'Vector3 + Vector3']);
	const list = [
		{ kind: 'datatype', owner: 'Vector3', section: 'constructors', name: 'Vector3.new' },
		{ kind: 'datatype', owner: 'Vector3', section: 'methods', name: 'Vector3:Lerp' },
		{ kind: 'datatype', owner: 'Vector3', section: 'math_operations', name: 'Vector3 + Vector3' },
		{ kind: 'datatype', owner: 'Vector3', section: 'properties', name: 'Vector3.X' },
		{ kind: 'library', owner: 'task', section: 'functions', name: 'task.wait' },
	];
	const declared = new Map([['p/a.luau', ['Vector3.new', 'Vector3:Lerp']], ['p/b.luau', ['Vector3.new', 'Vector3 + Vector3']], ['p/c.luau', ['Vector3:Lerp']]]);
	const statuses = new Map([['p/a.luau', 'differs'], ['p/b.luau', 'match'], ['p/c.luau', 'old-source']]);
	const groups = coverageGroups(statuses, { list, declared });
	assert.deepEqual(groups.map((g) => [g.name, g.match, g.total]), [['Documented members: datatypes', 2, 4], ['Documented members: libraries', 0, 1]]);
	assert.deepEqual(groups[0].passing, [{ name: 'Vector3.new', path: 'p/b.luau' }, { name: 'Vector3 + Vector3', path: 'p/b.luau' }]);
	assert.deepEqual([groups[0].failing, away(groups[0])], [[{ name: 'Vector3:Lerp', path: 'p/a.luau' }], [['Vector3.X', 'no-test']]]);
	assert.deepEqual([groups[1].failing, away(groups[1])], [[], [['task.wait', 'no-test']]]);
	// (one that only probes without a recording test gives their reason)
	assert.deepEqual(away(coverageGroups(new Map([['p/c.luau', 'old-source']]), { list: list.slice(1, 2), declared: new Map([['p/c.luau', ['Vector3:Lerp']]]) })[0]), [['Vector3:Lerp', 'old-source']]);
	assert.throws(() => coverageGroups(statuses, { list, declared: new Map([['p/a.luau', ['Vector3.new()']]]) }), /p\/a\.luau declares Vector3\.new\(\), which members\.json does not list/);
	const data = { schema: 2, engine: 'r-engine', repo: 'o/r', commit: 'c', measured: 'm', categories: [scriptsCategory(groups, [], false)] };
	assert.deepEqual(validate(data), []);
});

test('a probe whose recording stopped early matches, but shows no member it names', () => {
	const rows = [probe('docs_rotation_curve', ['length-new 0', 'probe-error out of range'], []), probe('docs_tween', ['a'], [])];
	const stops = { recordingOf: () => 'studio', unrecorded: [], stopped: (name) => name === 'docs_rotation_curve' };
	const client = probeGroup('client', 'Client', rows, stops).group;
	assert.equal(client.match, 2);
	const path = (name) => `tools/parity/probes/${name}.luau`;
	assert.deepEqual([...probeStatuses([client])], [[path('docs_rotation_curve'), 'recording-stopped'], [path('docs_tween'), 'match']]);
	// (a side that ran to its end shows them, whatever the other side did)
	const server = probeGroup('server', 'Server', rows.slice(0, 1), { ...stops, stopped: () => false }).group;
	assert.equal(probeStatuses([client, server]).get(path('docs_rotation_curve')), 'match');
	assert.equal(probeStatuses([server, client]).get(path('docs_rotation_curve')), 'match');
});

test('every member a probe declares is in members.json', () => {
	const groups = coverageGroups(new Map());
	assert.ok(groups.reduce((sum, g) => sum + g.total, 0) > 700);
});

test('members.mjs reads the reference layout and keeps what a game script can use', () => {
	const ref = readReference([
		'name: Thing', 'type: class', 'properties:',
		'  - name: Thing.Open', '    tags: []', "    deprecation_message: ''", '    security:', '      read: None', '      write: None',
		'  - name: Thing.Locked', '    tags: []', "    deprecation_message: ''", '    security:', '      read: RobloxScriptSecurity', '      write: None',
		'  - name: Thing.old', '    tags:', '      - Deprecated', '    deprecation_message: |', '      Use Open.', '    security:', '      read: None', '      write: None',
		'methods:',
		'  - name: Thing:Do', '    tags: []', "    deprecation_message: ''", '    security: None',
		'  - name: Thing:Plugin', '    tags: []', "    deprecation_message: ''", '    security: PluginSecurity',
		'  - name: Thing:Hidden', '    tags:', '      - NotScriptable', "    deprecation_message: ''", '    security: None',
		'math_operations:',
		"  - name: '-'", "    operation: '-'", '    type_a: Thing', '    type_b: number', '    tags: []', "    deprecation_message: ''",
	].join('\n'), 'Thing.yaml');
	assert.deepEqual(ref.items.filter(scriptable).map((i) => i.name), ['Thing.Open', 'Thing:Do', '-']);
	assert.deepEqual(ref.items.find((i) => i.section === 'math_operations'), { section: 'math_operations', name: '-', operation: '-', a: 'Thing', b: 'number', tags: [], deprecated: false, read: 'None', call: 'None' });
	const list = JSON.parse(readFileSync(join(PARITY, '..', 'parity-page', 'members.json'), 'utf8'));
	assert.match(list.source, /^https:\/\/github\.com\/Roblox\/creator-docs\/tree\/[0-9a-f]{40}\//);
	assert.ok(list.members.every((m) => m.url.startsWith('https://create.roblox.com/docs/reference/engine/')));
	assert.ok(['Object:IsA', 'Instance:Clone', 'Vector3.new', 'Vector3 + Vector3', 'task.wait', 'print', 'typeof'].every((name) => list.members.some((m) => m.name === name)));
});

test('Physics scores its documented-behaviour probes from the probe records, after its scenarios', () => {
	const rows = networkingRows({ 'client:docs_query_overlap': 2, 'loopback:docs_collision_registry': 1 });
	const category = physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows: [row('drop/cube', 'exact')] }, { ...allowed, rows, recordingOf: () => 'docs' });
	assert.deepEqual(category.groups.map((g) => g.name), ['drop', ...PHYSICS_PROBES.map((g) => g.name)]);
	const listed = category.groups.slice(1);
	assert.deepEqual(listed.map((g) => [g.total, g.match]), PHYSICS_PROBES.map((g) => [g.probes.length, g.probes.length - (g.probes.includes('docs_query_overlap') || g.probes.includes('loopback/docs_collision_registry') ? 1 : 0)]));
	assert.deepEqual(listed.flatMap((g) => g.failing.map((f) => [f.name, f.match, f.total])), [['loopback/docs_collision_registry', 9, 10], ['docs_query_overlap', 18, 20]]);
	// (without the records, the scenarios alone; a listed probe without a record fails)
	assert.deepEqual(physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows: [row('drop/cube', 'exact')] }, allowed).groups.map((g) => g.name), ['drop']);
	const short = networkingRows();
	short.client = short.client.filter((r) => r.name !== 'docs_query_overlap');
	short.server = short.server.filter((r) => r.name !== 'docs_query_overlap');
	assert.throws(() => physicsCategory({ solver: 'legacy', studio: '0.747.0.1', rows: [row('drop/cube', 'exact')] }, { ...allowed, rows: short }), /Physics probe docs_query_overlap has no record/);
	// (the repository's probes say where their lines come from: the reference for a docs case, a Studio recording for a Studio one)
	for (const { probes } of PHYSICS_PROBES) for (const probe of probes) {
		const files = probe.startsWith('loopback/') ? [`tools/parity/expected/${probe}.txt`] : [`tools/parity/expected/${probe}.txt`, `tools/parity/expected/server/${probe}.txt`];
		const sources = /^(loopback\/)?studio_/.test(probe) ? ['studio', 'automation'] : ['docs'];
		assert.ok(files.some((f) => sources.includes(recording(f))), `${probe}: no expected file from ${sources.join(' or ')}`);
	}
});

test('documented members: a world class member counts in its own group, and the other rows keep theirs', () => {
	const list = [
		{ kind: 'class', owner: 'Instance', section: 'methods', name: 'Instance:Clone' },
		{ kind: 'class', owner: 'Sound', section: 'properties', name: 'Sound.Volume', area: 'world' },
	];
	const groups = coverageGroups(new Map([['p/a.luau', 'match']]), { list, declared: new Map([['p/a.luau', ['Sound.Volume']]]) });
	assert.deepEqual(groups.map((g) => [g.name, g.match, g.total]), [['Documented members: classes', 0, 1], ['Documented members: world classes', 1, 1]]);
	// (a member the Networking or Physics row lists is theirs: RaycastParams' are physics')
	const members = JSON.parse(readFileSync(join(PARITY, '..', 'parity-page', 'members.json'), 'utf8')).members;
	assert.ok(members.some((m) => m.name === 'RaycastParams.new'));
	assert.ok(coverageGroups(new Map()).every((g) => ![...g.failing, ...g.notMeasured].some((f) => f.name === 'RaycastParams.new')));
	assert.ok(coverageGroups(new Map()).find((g) => g.name === 'Documented members: world classes').total > 1000);
});

// encoding_hash is a probe Networking leaves out on purpose (a hash carries nothing across): here a marker puts it in
const HASH = { list: 'networking', group: 'Encoding', probe: 'encoding_hash', file: 'tools/parity/probes/encoding_hash.luau' };
function withHash() {
	const rows = networkingRows();
	for (const set of ['client', 'server']) rows[set].push({ name: 'encoding_hash', total: 2, missing: 0, lines: ['a', 'b'], differ: [] });
	return rows;
}

test('a probe named only by the marker at its top counts in its group, after the listed ones', () => {
	const listed = withMarkedProbes(NETWORKING, [HASH], 'networking');
	const encoding = listed.find((g) => g.name === 'Encoding');
	assert.equal(encoding.probes.at(-1), 'encoding_hash');
	const made = networkingCategory(withHash(), { ...probesOnly, recordingOf: () => 'studio', listed }).category.groups.find((g) => g.name === 'Encoding');
	const before = NETWORKING.find((g) => g.name === 'Encoding').probes.length;
	assert.deepEqual([made.total, made.match, made.passing.at(-1).name], [before + 1, before + 1, 'encoding_hash']);
	// (a group the list lacks comes after the others)
	assert.deepEqual(withMarkedProbes(NETWORKING, [{ ...HASH, group: 'Hashes' }], 'networking').at(-1), { name: 'Hashes', probes: ['encoding_hash'] });
	// (and a marker of the other list is not this one's)
	assert.equal(withMarkedProbes(NETWORKING, [{ ...HASH, list: 'physics' }], 'networking'), NETWORKING);
});

test("Networking reads the same byte for byte whether its list or a probe's marker names a probe, or both alike", () => {
	const page = (listed) => `${JSON.stringify(networkingCategory(withHash(), { ...probesOnly, recordingOf: () => 'studio', listed }), null, '\t')}\n`;
	const byList = NETWORKING.map((g) => (g.name === 'Encoding' ? { ...g, probes: [...g.probes, 'encoding_hash'] } : g));
	const before = page(byList);
	assert.equal(page(withMarkedProbes(NETWORKING, [HASH], 'networking')), before);
	assert.equal(page(withMarkedProbes(byList, [HASH], 'networking')), before);
	// (the lists' groups and probes keep their places, so a page from before the markers reads the same)
	assert.equal(withMarkedProbes(LISTED_NETWORKING, [], 'networking'), LISTED_NETWORKING);
	LISTED_NETWORKING.forEach((g, i) => assert.deepEqual(NETWORKING[i].probes.slice(0, g.probes.length), g.probes));
	LISTED_PHYSICS.forEach((g, i) => assert.deepEqual(PHYSICS_PROBES[i].probes.slice(0, g.probes.length), g.probes));
});

test('a probe its list has in one group and its marker in another stops the collect', () => {
	const remote = { list: 'networking', group: 'Encoding', probe: 'loopback/remote_values', file: 'tools/parity/probes/loopback/remote_values.luau' };
	assert.throws(() => withMarkedProbes(NETWORKING, [remote], 'networking'), /loopback\/remote_values is in "Remote arguments" in NETWORKING and in "Encoding" by tools\/parity\/probes\/loopback\/remote_values\.luau's marker: make them say the same/);
	assert.deepEqual(withMarkedProbes(NETWORKING, [{ ...remote, group: 'Remote arguments' }], 'networking'), NETWORKING);
});

test("a probe's marker is read from the comments at its top, and one that is wrong stops the collect", () => {
	assert.deepEqual(probeMarker('-- parity: loopback\r\n-- parity-page: networking group="Remote arguments"\r\n-- T3: what crosses.\r\nlocal x = 1\r\n', 'p'), { list: 'networking', group: 'Remote arguments' });
	assert.equal(probeMarker('-- parity: loopback\nlocal x = 1\n', 'p'), null);
	assert.throws(() => probeMarker('local x = 1\n-- parity-page: physics group="Documented: collisions"\n', 'p'), /p:2: a parity-page marker goes in the comments at the top of its probe/);
	assert.throws(() => probeMarker('-- parity-page: physics group="A"\n-- parity-page: physics group="B"\n', 'p'), /p:2: a second parity-page marker/);
	assert.throws(() => probeMarker('-- parity-page: scripts group="A"\n', 'p'), /a marker reads .*networking.* or .*physics/);
	assert.throws(() => probeMarker('-- parity-page: physics\n', 'p'), /a marker reads/);
	const root = mkdtempSync(join(tmpdir(), 'r-engine-markers-'));
	try {
		mkdirSync(join(root, 'tools/parity/probes/loopback'), { recursive: true });
		writeFileSync(join(root, 'tools/parity/probes/loopback/remote_x.luau'), '-- parity: loopback\n-- parity-page: networking group="Remote arguments"\nlocal x = 1\n');
		writeFileSync(join(root, 'tools/parity/probes/docs_x.luau'), '-- parity-page: physics group="Documented: collisions"\n');
		writeFileSync(join(root, 'tools/parity/probes/plain.luau'), 'print(1)\n');
		assert.deepEqual(markedProbes(root), [
			{ list: 'physics', group: 'Documented: collisions', probe: 'docs_x', file: 'tools/parity/probes/docs_x.luau' },
			{ list: 'networking', group: 'Remote arguments', probe: 'loopback/remote_x', file: 'tools/parity/probes/loopback/remote_x.luau' },
		]);
		assert.deepEqual(networkingGroups(root)[0].probes.at(-1), 'loopback/remote_x');
	} finally {
		rmSync(root, { recursive: true, force: true });
	}
});
