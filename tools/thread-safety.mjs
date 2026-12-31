#!/usr/bin/env node
// The members Roblox's API reference marks Safe in parallel, written to src/lua/thread_safe_members.rs from a checkout of
// Roblox's public creator docs (github.com/Roblox/creator-docs, content/en-us/reference/engine/classes):
//
//   node tools/thread-safety.mjs --docs <creator-docs checkout> [--check]
//
// Each class page gives a member's thread_safety (Safe, ReadSafe or Unsafe), and "If an API member doesn't specify a thread safety
// level, by default its thread safety level is Unsafe" (create.roblox.com/docs/scripting/multithreading#thread-safety): a member is
// Safe only where its page says so. src/lua/thread_safety.rs refuses, in a parallel phase's parallel part, a call of any other
// method, a write of any other property (a Read Parallel one "Can be read but not written") and a read of any other event.
// The properties marked Unsafe ("Cannot be read or written in parallel") go to src/lua/thread_unsafe_properties.rs: a read of one is
// refused there too, and every other property is Read Parallel or Safe.
// It prints how many members of each kind carry each level (untagged ones as "none"), and fails on a level the table does not
// follow (Local Safe, "Can be called within the same Actor"; Read Parallel on a method or an event): such a member may not fall
// into the default.
// Also write the members tagged simulationAccess for RunService bindings (src/lua/simulation.rs).
// --check fails when a file differs from what the checkout gives.
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { isMain } from './release/script.mjs';
import { readReference } from './parity-page/members.mjs';

const LUA = join(dirname(fileURLToPath(import.meta.url)), '..', 'src', 'lua');
// The levels the table follows, by section
const FOLLOWED = { methods: ['Safe', 'Unsafe', 'none'], properties: ['Safe', 'ReadSafe', 'Unsafe', 'none'], events: ['Safe', 'Unsafe', 'none'] };

// The members marked Safe and the properties marked Unsafe, as [class, member] by the class that declares each, in byte order (the Rust tables' binary search), and
// how many members of each kind carry each level
export function safeMethods(docs) {
	const root = join(docs, 'content', 'en-us', 'reference', 'engine', 'classes');
	if (!existsSync(root)) throw new Error(`thread-safety: ${root} not found: --docs takes a creator-docs checkout`);
	const safe = [];
	const simulation = [];
	const unsafe = [];
	const levels = {};
	for (const file of readdirSync(root).filter((name) => name.endsWith('.yaml')).sort()) {
		const ref = readReference(readFileSync(join(root, file), 'utf8'), file);
		for (const item of ref.items) {
			const followed = FOLLOWED[item.section];
			if (!followed) continue;
			const level = item.threadSafety ?? 'none';
			const counts = (levels[item.section] ??= {});
			counts[level] = (counts[level] ?? 0) + 1;
			if (!followed.includes(level)) throw new Error(`thread-safety: ${file}: ${item.name} is ${level}, a level this table does not follow`);
			const unreadable = level === 'Unsafe' && item.section === 'properties';
			if (level !== 'Safe' && !unreadable && !item.simulationAccess) continue;
			const [owner, member, rest] = item.name.split(item.section === 'methods' ? ':' : '.');
			if (owner !== ref.name || !member || rest !== undefined) throw new Error(`thread-safety: ${file}: ${item.name} is not one of ${ref.name}'s ${item.section}`);
			if (item.simulationAccess) simulation.push([owner, member]);
			if (unreadable || level === 'Safe') (unreadable ? unsafe : safe).push([owner, member]);
		}
	}
	const order = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
	const sorted = (list) => list.sort(([a, b], [c, d]) => order(a, c) || order(b, d));
	return { safe: sorted(safe), unsafe: sorted(unsafe), simulation: sorted(simulation), levels };
}

function main(argv) {
	const docs = argv[argv.indexOf('--docs') + 1];
	if (!argv.includes('--docs') || !docs) throw new Error('usage: thread-safety.mjs --docs <creator-docs checkout> [--check]');
	const sha = spawnSync('git', ['-C', docs, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).stdout.trim() || 'unknown';
	const { safe, unsafe, simulation, levels } = safeMethods(docs);
	for (const [section, counts] of Object.entries(levels).sort()) console.log(`thread-safety: ${section} by level: ${Object.entries(counts).sort().map(([level, count]) => `${level} ${count}`).join(', ')}`);
	const table = (what, members, module = 'thread_safety') => [
		`// Written by tools/thread-safety.mjs from https://github.com/Roblox/creator-docs/tree/${sha}/content/en-us/reference/engine/classes:`,
		`// ${what}, by the class that declares each`,
		`// (src/lua/${module}.rs).`,
		'&[',
		...members.map(([owner, member]) => `    (${JSON.stringify(owner)}, ${JSON.stringify(member)}),`),
		']',
		'',
	].join('\n');
	const tables = [
		['simulation_members.rs', simulation, table('the members whose reference pages give simulationAccess true', simulation, 'simulation')],
		['thread_safe_members.rs', safe, table('the methods, properties and events whose reference pages give thread_safety Safe', safe)],
		['thread_unsafe_properties.rs', unsafe, table('the properties whose reference pages give thread_safety Unsafe', unsafe)],
	];
	for (const [name, members, text] of tables) {
		const out = join(LUA, name);
		if (argv.includes('--check')) {
			if (!existsSync(out) || readFileSync(out, 'utf8') !== text) throw new Error(`thread-safety: src/lua/${name} is not what this checkout gives: run thread-safety.mjs --docs <checkout>`);
			console.log(`thread-safety: ${name} matches (${members.length} members)`);
		} else {
			writeFileSync(out, text);
			console.log(`thread-safety: wrote ${name}, ${members.length} members from ${sha}`);
		}
	}
}

if (isMain(import.meta.url)) {
	try { main(process.argv.slice(2)); } catch (error) { console.error(error.message); process.exit(1); }
}
