#!/usr/bin/env node
// Writes data/font-enums.json, the face Font.fromEnum gives for each Enum.Font item, from a Studio recording of
// tools/parity/probes/text_enum_faces.luau (its expected file, a line "<Enum.Font name> <family> <weight> <style>" per item):
//
//   node tools/font-enums.mjs [<expected file>]   (default tools/parity/expected/server/text_enum_faces.txt)
//
// The items keep the recording's order (Enum.Font's), and `recording` holds the expected file's "# engine:" line, which names
// the Studio build and the recording folder. An item whose Font.fromEnum raised ("error ...") is left out, as a line in any
// other shape stops the script.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), "..");
const input = process.argv[2] ?? path.join(ROOT, "tools", "parity", "expected", "server", "text_enum_faces.txt");
const lines = fs.readFileSync(input, "utf8").split(/\r?\n/).filter(Boolean);
const engine = lines.find(line => line.startsWith("# engine:"));
if (!engine) throw new Error(`${input}: no "# engine:" line`);
const fromEnum = {};
for (const line of lines.filter(line => !line.startsWith("#"))) {
	const parts = line.split(" ");
	if (parts[1] === "error") continue;
	const [name, family, weight, style] = parts;
	if (parts.length !== 4 || !family.startsWith("rbxasset://fonts/families/")) throw new Error(`${input}: not a face line: ${line}`);
	fromEnum[name] = [family, weight, style];
}
const out = path.join(ROOT, "data", "font-enums.json");
fs.writeFileSync(out, `${JSON.stringify({ recording: engine.slice("# engine: ".length), fromEnum })}\n`);
console.log(`font-enums: ${Object.keys(fromEnum).length} Enum.Font faces -> ${path.relative(ROOT, out)}`);
