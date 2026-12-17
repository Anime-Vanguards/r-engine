#!/usr/bin/env node
// Writes a scene's fixture from takes an unmodified Roblox Studio recorded through its documented APIs (a play test that
// ran prelude.luau and the scene, read back through the Studio's own scripting interfaces), or from takes maintainers
// recorded with our own automation tool (CONTRIBUTING.md "Sources"), which the fixture names as such:
//
//   node tools/physics/import.mjs <group/name> --recording physics/<group>/<name>/<YYYY-MM-DD-HHMMSS>-<id>
//     --sha256 <SHA-256 of the recording folder's SHA256SUMS> --studio <play test's build> <take.json> <take.json> [...]
//   the same with --recording automation/physics/... --recorded-with studio-automation for our own automation tool's
//
// Each take is one play session's raw capture in the shape fixture() reads (truth.mjs checkedSides): { studio, hash,
// preludeHash, sides: { server|client: [the prelude's lines] }, and, with the motion witness, mode "trace", clockId,
// nativeSession, birth, cadence }. `hash` and `preludeHash` are the scene's and prelude's (scenario.mjs). Takes come from
// separate sessions, at least two, so their spread is Roblox's run-to-run spread. The raw takes stay in the recording's
// folder; the fixture in tools/physics/expected/<group>/<name>.json names that folder (`recording`) and its checksum
// (`recordingSha256`), and stays in the repository, so CI scores it and the parity page counts it. A protected match in
// known.json whose takes change must be scored again (run.mjs run <scene>) before landing.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { scenariosDirect } from "./scenario.mjs";
import { truthPath, writeRecordedFixture } from "./truth.mjs";

export function importArgs(argv) {
	const opts = { takes: [] };
	for (let i = 0; i < argv.length; i++) {
		const arg = argv[i];
		if (["--recording", "--sha256", "--studio", "--recorded-with"].includes(arg)) {
			if (!argv[i + 1] || argv[i + 1].startsWith("--")) throw new Error(`${arg} needs a value`);
			opts[arg === "--recorded-with" ? "recordedWith" : arg.slice(2)] = argv[++i];
		} else if (arg.startsWith("--")) throw new Error(`unknown option ${arg}`);
		else if (!opts.scene) opts.scene = arg;
		else opts.takes.push(arg);
	}
	if (!opts.scene || !opts.recording || !opts.sha256 || !opts.studio || opts.takes.length < 2)
		throw new Error("usage: import.mjs <group/name> --recording physics/<group>/<name>/<YYYY-MM-DD-HHMMSS>-<id> --sha256 <hex> --studio <build> [--recorded-with studio-automation] <take.json> <take.json> [...]");
	return opts;
}

function main(argv) {
	const opts = importArgs(argv);
	const [s, ...others] = scenariosDirect([opts.scene]) ?? [];
	if (!s || others.length || s.name !== opts.scene) throw new Error(`${opts.scene}: name one scene by its full group/name`);
	const captures = opts.takes.map(file => JSON.parse(fs.readFileSync(path.resolve(file), "utf8")));
	const truth = writeRecordedFixture(s, captures, { recording: opts.recording, sha256: opts.sha256, studio: opts.studio, recordedWith: opts.recordedWith });
	console.log(`${s.name}: ${truth.takes.length} takes of Studio ${truth.studio} from ${truth.recording}${truth.recordedWith ? ` (recorded with ${truth.recordedWith})` : ""} -> ${path.relative(process.cwd(), truthPath(s))}`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	try { main(process.argv.slice(2)); } catch (error) { console.error(error.message); process.exit(1); }
}
