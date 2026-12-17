#!/usr/bin/env node
// The template scripts of the probes whose parity line says `sources` (README.md "Scripts a probe makes"): a game script may not
// write Source or RunContext, so such a probe makes each script with P.script (prelude.luau), which clones a disabled template
// of that class, source and RunContext from ReplicatedStorage.ParitySources. This writes places/sources.project.json, the
// place that holds them: it runs each such probe in r-engine at identity 4 as a client and as a server, where P.script makes the
// script itself and notes what it made, and keeps every template either run noted. The project holds the probes' own text
// only: nothing r-engine prints goes into it.
//
//   node tools/parity/sources.mjs [--r-engine <exe>]          # write places/sources.project.json
//   node tools/parity/sources.mjs --check [--r-engine <exe>]  # exit 1 if it is not what the probes make now
//   rojo build tools/parity/places/sources.project.json -o sources.rbxl     # the place a recording runs these probes in
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { body, HARNESS_PRINT, probeNames, probeOptions, rEngineRun, runBatch, serverProbe, SOURCES_PROJECT } from "./run.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, "..", "..");

// The probes that make their scripts from templates
export function sourcesProbes() {
	return probeNames().filter(name => probeOptions(name).sources);
}

// A collecting run of a probe: rEngineRun's, at identity 4 in an empty place, its P.script noting each template it would clone
// (__ParitySources), each printed at the end as "@source <key> <class> <runContext> <source in hex>"
function collectRun(name, scratch, server) {
	const run = rEngineRun(name, scratch, server);
	const args = [...run.args];
	const rojo = args.indexOf("--rojo");
	if (rojo >= 0) args.splice(rojo, 2, "--roots", emptyRoot(scratch));
	args.push("--identity", "4");
	const hex = `local function __Hex(Text) return (string.gsub(Text, ".", function(Byte) return string.format("%02x", string.byte(Byte)) end)) end`;
	const flush = `${hex}\nfor Key, Entry in __ParitySources do\n\t__ParityRealPrint("@source " .. Key .. " " .. Entry.class .. " " .. (Entry.runContext or "-") .. " " .. __Hex(Entry.source))\nend\n__ParityRealPrint("@done")`;
	const text = `return function(Context)\nlocal __ParitySources = {}\n${HARNESS_PRINT}\n${body(name)}\n${flush}\nend\n`;
	return { ...run, harness: path.join(scratch, `${name}-${server ? "server" : "client"}-sources.luau`), text, args };
}

function emptyRoot(scratch) {
	const empty = path.join(scratch, "empty");
	fs.mkdirSync(empty, { recursive: true });
	return empty;
}

// The project text for the probes' templates (sorted by name), and what went wrong
export function sourcesProject(rEngine, names = sourcesProbes()) {
	const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-sources-"));
	const runs = [];
	const probeOf = [];
	for (const name of names) {
		runs.push(collectRun(name, scratch, false));
		probeOf.push(name);
		if (serverProbe(name)) {
			runs.push(collectRun(name, scratch, true));
			probeOf.push(name);
		}
	}
	const results = runBatch(rEngine, runs);
	fs.rmSync(scratch, { recursive: true, force: true });
	const templates = new Map();
	const problems = [];
	const made = new Set();
	results.forEach((result, index) => {
		const run = runs[index];
		const label = path.basename(run.harness, ".luau");
		for (const error of result.errors) problems.push(`${label}: ${error}`);
		let found = 0;
		for (const line of result.lines) {
			const match = line.match(/^@source (\S+) (\S+) (\S+) ([0-9a-f]*)$/);
			if (!match) continue;
			found++;
			const [, key, className, runContext, hex] = match;
			const bytes = Buffer.from(hex, "hex");
			const source = bytes.toString("utf8");
			// (a project file is JSON, which holds UTF-8 text only)
			if (!Buffer.from(source, "utf8").equals(bytes)) problems.push(`${label}: ${key}'s source is not UTF-8 text`);
			const node = { $className: className, $properties: { Source: source } };
			if (className !== "ModuleScript") node.$properties.Disabled = true;
			if (runContext !== "-") node.$properties.RunContext = runContext;
			templates.set(key, node);
		}
		if (found) made.add(probeOf[index]);
	});
	// (a probe of a client's alone, its LocalPlayer's, may make none as a server)
	for (const name of names) if (!made.has(name)) problems.push(`${name}: made no script with P.script`);
	const folder = { $className: "Folder" };
	for (const key of [...templates.keys()].sort()) folder[key] = templates.get(key);
	// (and ServerScriptService.LoadStringEnabled on, as the server captures' place has it: run.mjs runs a server with --load-string)
	const project = {
		name: "parity-sources",
		tree: { $className: "DataModel", ReplicatedStorage: { ParitySources: folder }, ServerScriptService: { $properties: { LoadStringEnabled: true } } },
	};
	return { text: JSON.stringify(project, null, "\t") + "\n", templates: templates.size, problems };
}

function main() {
	const args = process.argv.slice(2);
	let rEngine = path.join(REPO, "target", "release", process.platform === "win32" ? "r-engine.exe" : "r-engine");
	let check = false;
	for (let index = 0; index < args.length; index++) {
		if (args[index] === "--r-engine") rEngine = args[++index];
		else if (args[index] === "--check") check = true;
		else throw new Error(`unknown argument ${args[index]}`);
	}
	if (!fs.existsSync(rEngine)) throw new Error(`no r-engine at ${rEngine}: build it or pass --r-engine <exe>`);
	const { text, templates, problems } = sourcesProject(rEngine);
	for (const problem of problems) console.error(`sources: ${problem}`);
	if (problems.length) process.exit(1);
	const current = fs.existsSync(SOURCES_PROJECT) ? fs.readFileSync(SOURCES_PROJECT, "utf8").replace(/\r\n/g, "\n") : null;
	if (check) {
		if (current !== text) {
			console.error(`sources: ${path.relative(REPO, SOURCES_PROJECT)} is not what the probes make now: run node tools/parity/sources.mjs`);
			process.exit(1);
		}
		console.log(`sources: ${templates} templates, current`);
		return;
	}
	fs.writeFileSync(SOURCES_PROJECT, text);
	console.log(`sources: wrote ${templates} templates to ${path.relative(REPO, SOURCES_PROJECT)}`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
