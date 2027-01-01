#!/usr/bin/env node
// Differential tests against the real engine: every probe in tools/parity/probes runs in r-engine and its printed lines are
// compared with what the same probe printed in a Roblox client (tools/parity/expected). README.md says how to read the
// table and how to capture a new expected set after a Roblox update.
//
//   node tools/parity/run.mjs [probe ...] [--r-engine <exe>] [--diff] [--json <file>] [--lines <file>] [--write-known]
//   node tools/parity/run.mjs --no-batch [...]               # each probe in an `r-engine run` process of its own, instead of
//                                                            # all of them as the jobs of one `r-engine run --batch`
//   node tools/parity/run.mjs --capture [probe ...]          # run the probes in the real engine (R_ENGINE_PARITY_CAPTURE)
//   node tools/parity/run.mjs ui_signals --r-interface <checkout>    # through r-interface, a host that adds a GUI layout
//   node tools/parity/run.mjs --server [...]                 # the probes as a server's script: expected/server and
//                                                            # known-server.json, r-engine with --run-context server
//   node tools/parity/run.mjs --loopback [...]               # the paired probes (probes/loopback): a server and its client
//                                                            # in one play session, expected/loopback and known-loopback.json,
//                                                            # r-engine with --run-context loopback
//   node tools/parity/run.mjs --real-assets [--server] [...] # the probes that load an animation tools/parity/animations
//                                                            # stands in for, on the real asset (where this machine
//                                                            # fetches it) instead of the stand-in
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { isMain } from "../release/script.mjs";
import { pixelPng } from "../release/bytes.mjs";
import { headerSource, probeError } from "../parity-page/collect.mjs";
import { captureCommand } from "./capture-command.mjs";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, "..", "..");
const PROBES = path.join(HERE, "probes");
const EXPECTED = path.join(HERE, "expected");
const KNOWN = path.join(HERE, "known.json");
// The server's set: each probe run as a server Script, and r-engine with --run-context server
const EXPECTED_SERVER = path.join(EXPECTED, "server");
const KNOWN_SERVER = path.join(HERE, "known-server.json");
// The paired set: each probe a server's half and a client's half of one play session (loopback.luau), r-engine with
// --run-context loopback
const PROBES_LOOPBACK = path.join(PROBES, "loopback");
const EXPECTED_LOOPBACK = path.join(EXPECTED, "loopback");
const KNOWN_LOOPBACK = path.join(HERE, "known-loopback.json");
// The clips the probes' animation ids load (r-engine's --animations): made for the tests with what the probes read of the real
// assets, so a run with no asset access (a CI runner) prints what the real engine printed (README.md "Animation assets").
// tests/parity.rs passes the same folder.
const ANIMATIONS = path.join(HERE, "animations");
// Clips made for the tests, no asset's stand-ins: a probe whose line says "-- parity: clips" plays them by their ids, which the
// capture serves offline, and r-engine from this folder in every run (README.md "Animation assets").
const CLIPS = path.join(HERE, "clips");
// A paired probe's place with StarterPlayer.AvatarJointUpgrade Disabled ("-- parity: loopback joints=off"; the capture makes the
// real session's place so)
const JOINTS_OFF = path.join(HERE, "places", "joints-off.project.json");
// A paired probe's place whose Terrain saves three material colours of its own ("-- parity: loopback terrain=colors";
// the capture makes the real session's)
const TERRAIN_COLORS = path.join(HERE, "places", "terrain-colors.project.json");
// The place a Studio play test recording opens: a Workspace of SignalBehavior Deferred and nothing else, so the services read what
// Studio gives a place that saves none of them (Lighting's LightingStyle Soft)
const BARE_PLACE = path.join(HERE, "places", "bare.rbxlx");
const BASEPLATE = path.join(HERE, "places", "baseplate.project.json");
// The place a "-- parity: sources" probe runs in: a disabled template of each script those probes make, which P.script clones
// (a game script may not write Source; sources.mjs writes it from the probes)
export const SOURCES_PROJECT = path.join(HERE, "places", "sources.project.json");
// What a "-- parity: loopback web" probe's client and server get for Roblox's web: a made-up player, groups, badges and events
const WEB_PROFILE = path.join(HERE, "web-profile.json");

// Match tests/parity.rs. A local triangle or one pixel suffices when only the
// availability of the file is measured. Real-asset runs keep only the original test clips.
const IMAGE_IDS = JSON.parse(fs.readFileSync(path.join(HERE, "image-ids.json"), "utf8")).map(id => {
	if (!Number.isSafeInteger(id) || id < 1) throw new Error("expected a positive image id");
	return String(id);
});

export function standInIds() {
	const files = fs.readdirSync(ANIMATIONS).filter(name => /\.(?:rbxmx|mesh)$/.test(name)).map(name => path.parse(name).name);
	return [...files, ...IMAGE_IDS].sort();
}

function localAssets(scratch, source, server, real) {
	if (real) return CLIPS;
	const paths = [ANIMATIONS, CLIPS];
	if (!server && IMAGE_IDS.some(id => source.includes(id))) {
		const pixels = fs.mkdtempSync(path.join(scratch, "pixels-"));
		for (const id of IMAGE_IDS) fs.writeFileSync(path.join(pixels, id + ".png"), pixelPng());
		paths.push(pixels);
	}
	return paths.join(";");
}

export function probeNames() {
	return fs.readdirSync(PROBES).filter(name => name.endsWith(".luau")).map(name => name.slice(0, -5)).sort();
}

let _preludeCache = null;
let _loopbackHelpersCache = null;
function cachedPrelude() {
	return (_preludeCache ??= fs.readFileSync(path.join(HERE, "prelude.luau"), "utf8"));
}
function cachedLoopbackHelpers() {
	return (_loopbackHelpersCache ??= fs.readFileSync(path.join(HERE, "loopback.luau"), "utf8"));
}

// The text both engines run: the prelude, then the probe. Line numbers in error messages are made relative to the
// prelude's first line (P.err), so the same probe gives the same text wherever it is wrapped.
export function body(name) {
	const prelude = cachedPrelude();
	const probe = fs.readFileSync(path.join(PROBES, `${name}.luau`), "utf8");
	// a probe that fails prints one comparable line instead of ending the run differently in each engine
	// (P.base is the line above the probe's first, so "@<n>:" in an error is the probe's own line n)
	return `${prelude}\nP.base = debug.info(1, "l") local __ParityOk, __ParityError = pcall(function()\n${probe}\nend)\nif not __ParityOk then\n\tprint("probe-error " .. P.err(__ParityError))\nend\n`;
}

export function loopbackProbeNames() {
	if (!fs.existsSync(PROBES_LOOPBACK)) return [];
	return fs.readdirSync(PROBES_LOOPBACK).filter(name => name.endsWith(".luau")).map(name => name.slice(0, -5)).sort();
}

// One side of a paired probe (probes/loopback/<name>.luau: lines both sides run, then `--- server` and the server's lines,
// then `--- client` and the client's): the whole file with the other side's lines blanked, so an error's "@<n>:" is the
// file's own line n on either side. Its print collects the lines, and loopback.luau's __LoopbackFinish sends the server's
// to the client, which prints both sides' (`server: ...`, then `client: ...`) with the engine's print. tests/parity.rs
// builds the same text.
export function loopbackText(name, side) {
	const prelude = cachedPrelude();
	const helpers = cachedLoopbackHelpers();
	const lines = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8").replace(/\r\n/g, "\n").split("\n");
	// (a probe of several clients, "clients=<n>": each side knows how many there are; loopback.luau)
	const clients = loopbackClients(name);
	const header = clients > 1 ? `local __LoopbackClients = ${clients}\n` : "";
	let section = "both";
	const kept = lines.map(line => {
		const marker = line.match(/^--- (server|client)\s*$/);
		if (marker) {
			section = marker[1];
			return line;
		}
		return section === "both" || section === side ? line : "";
	});
	return `${header}${LOOPBACK_COLLECT}\n${prelude}\n${helpers}\nP.base = debug.info(1, "l") local __ParityOk, __ParityError = pcall(function()\n${kept.join("\n")}\nend)\nif not __ParityOk then\n\tprint("probe-error " .. P.err(__ParityError))\nend\n__LoopbackFinish(__LoopbackLines, __LoopbackRealPrint)\n`;
}

// How many real clients a paired probe's session has: "-- parity: loopback clients=<n>" (each running the client's half), else
// one (a probe's "players=<n>" adds clients that run nothing, which r-engine's server stands in for with Context.Join)
export function loopbackClients(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	const match = probe.match(/--\s*parity:[^\r\n]*\bclients=(\d+)/);
	return match ? Number(match[1]) : 1;
}

// Whether a paired probe's place has its characters' joints not upgraded: "-- parity: loopback joints=off" (the project
// places/joints-off.project.json sets StarterPlayer.AvatarJointUpgrade Disabled, as the capture sets the real session's place)
export function loopbackJointsOff(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return /--\s*parity:[^\r\n]*\bjoints=off\b/.test(probe);
}

// Whether a paired probe's place holds a Terrain with material colours of its own: "-- parity: loopback terrain=colors" (the
// project places/terrain-colors.project.json, as the capture writes them into the real session's place)
export function loopbackTerrainColors(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return /--\s*parity:[^\r\n]*\bterrain=colors\b/.test(probe);
}

// The Workspace.SignalBehavior a paired probe's place saves, or null: "-- parity: loopback signals=<default|immediate|deferred|
// ancestry-deferred>" (the project places/signals-<name>.project.json)
export function loopbackSignals(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return probe.match(/--\s*parity:[^\r\n]*\bsignals=([a-z-]+)/)?.[1] ?? null;
}

// The streaming place a paired probe runs in, or null: "-- parity: loopback streaming=<name>" (the project
// places/streaming-<name>.project.json, StreamingEnabled with the properties its name says)
export function loopbackStreaming(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return probe.match(/--\s*parity:[^\r\n]*\bstreaming=([a-z-]+)/)?.[1] ?? null;
}

// The place of its own a paired probe runs in, or null: "-- parity: loopback project=<name>" (the project
// places/<name>.project.json)
export function loopbackProject(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return probe.match(/--\s*parity:[^\r\n]*\bproject=([a-z-]+)/)?.[1] ?? null;
}

// Whether a paired probe runs in the place file places/bare.rbxlx ("-- parity: loopback place=bare"), for what an engine makes of a place
// file as it opens it: a run with no place file has none of that
export function loopbackBarePlace(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return /--\s*parity:[^\r\n]*\bplace=bare\b/.test(probe);
}

// How many seconds of game time a paired probe may take: 120, or its parity line's "seconds=<n>"
export function loopbackSeconds(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return Number(probe.match(/--\s*parity:[^\r\n]*\bseconds=(\d+)/)?.[1] ?? 120);
}

// Whether a paired probe moves the player's mouse ("-- parity: loopback mouse"): r-engine gives its harness Context.Pointer and
// Context.Button (--mouse), where a recording carries out the probe's mouse requests as a person's input
export function loopbackMouse(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return /--\s*parity:[^\r\n]*\bmouse\b/.test(probe);
}

// Whether a paired probe runs with r-engine's physics (a real session always has it): "-- parity: loopback physics=on"
export function loopbackPhysics(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return /--\s*parity:[^\r\n]*\bphysics=on\b/.test(probe);
}

// Whether a paired probe runs with a client profile of made-up answers from Roblox's web (web-profile.json: its own ids and names):
// "-- parity: loopback web"
export function loopbackWeb(name) {
	const probe = fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8");
	return /^--\s*parity:[^\r\n]*\sweb(?:\s|$)/m.test(probe);
}

// A roster of `clients` real clients as the real session has them: users 1 to n, each named Player, joining ten
// seconds after the one before
export function loopbackRoster(clients, undrawn = false) {
	return JSON.stringify(Array.from({ length: clients }, (_, index) => ({ identity: { userId: index + 1, name: "Player" }, ...(undrawn ? JSON.parse(UNDRAWN_PROFILE) : {}), ...(index ? { joinAt: 10 * index } : {}) })));
}

// Each side's print collects its lines (loopback.luau prints them when both sides are done)
export const LOOPBACK_COLLECT = `local __LoopbackLines, __LoopbackRealPrint = {}, print
local function print(...)
	local Parts = table.pack(...)
	for Index = 1, Parts.n do
		Parts[Index] = tostring(Parts[Index])
	end
	table.insert(__LoopbackLines, table.concat(Parts, " ", 1, Parts.n))
end`;

// Header lines of an expected file start with "# ". A header "# not compared: <start>" leaves out every line that starts so, on
// both sides (`skip`; notCompared): for a line no engine prints alike from run to run (README.md "Lines not compared").
export function readExpected(name, server = false, loopback = false) {
	const file = path.join(loopback ? EXPECTED_LOOPBACK : server ? EXPECTED_SERVER : EXPECTED, `${name}.txt`);
	if (!fs.existsSync(file)) return null;
	const text = fs.readFileSync(file, "utf8").replace(/\r\n/g, "\n");
	const lines = text.split("\n");
	if (lines.at(-1) === "") lines.pop();
	const header = lines.filter(line => line.startsWith("# "));
	const skip = header.filter(line => line.startsWith(NOT_COMPARED)).map(line => line.slice(NOT_COMPARED.length));
	const script = header.find(line => line.startsWith(PROBE_SCRIPT))?.slice(PROBE_SCRIPT.length) ?? null;
	return { header, skip, script, lines: notCompared(lines.filter(line => !line.startsWith("# ")), skip) };
}

// A header "# probe script: <path>" names the script the capture ran the probe as, for a probe that prints a stack's
// `Script '<path>', Line <n>` (README.md "A probe's own place in a stack")
const PROBE_SCRIPT = "# probe script: ";

// r-engine's lines with its frames of the probe `name` named as the capture's script, `script`, names them: that path, and the line
// less those rEngineRun writes before the body (a capture's body starts at its script's line 1). Everything else in a line is
// compared as printed.
export function asRecorded(lines, name, script) {
	if (!script) return lines;
	const own = `Script 'ReplicatedStorage.RInterfaceFixtures.${name}', Line `;
	const named = part => `Script '${script}', Line ${part.replace(/^\d+/, at => String(Number(at) - HARNESS_LINES))}`;
	return lines.map(line => line.split(own).map((part, index) => (index === 0 ? part : named(part))).join(""));
}

const NOT_COMPARED = "# not compared: ";

// What a differing probe's row says when its expected lines have no allowed source (collect.mjs headerSource): they are a check
// that r-engine did not change, and no evidence of what Roblox does
export const NO_SOURCE = "expected lines from no allowed source (CONTRIBUTING.md \"Sources\"): don't change r-engine to match them, record the probe in Studio first";

// `lines` less those an expected file's "# not compared:" headers name by their start
export function notCompared(lines, skip) {
	return skip.length ? lines.filter(line => !skip.some(start => start && line.startsWith(start))) : lines;
}

// Why a recording's lines are no expected output, or null. r-engine stops where the probe does, so it would match them while the rest
// of the probe is never compared: the probe raised, and nothing after that ran, or its place lacked what it reads, and every line
// is its own error on a nil. `--capture` writes no such file, and test.mjs lets none in.
export function recordingFault(lines) {
	const raised = probeError(lines);
	if (raised !== undefined) return `the probe raised and nothing after that ran; guard that step, so that its error is a line of its own and the next ones run (${raised})`;
	if (lines.length && lines.every(line => /\berror @\d+: attempt to index nil with /.test(line))) return "every line is the probe's own error on a nil; record it in a place that has what it reads";
	return null;
}

// The recordings recordingFault finds that are right as they are, `<client|server|loopback>/<probe>`: why the error is Roblox's answer
export const ERROR_IS_THE_ANSWER = {
	"client/docs_datastore_limits": "a client may not open a data store: the refusal is all it can answer, and the page's limits are a server's",
	"client/core_services_sync": "the probe asks what a game script gets of a service it can't have, and that is nil",
	"server/core_services_sync": "the probe asks what a game script gets of a service it can't have, and that is nil",
};

// A probe's options, from a line "-- parity: identity=4 device=desktop rendered" (`loopback`: a paired probe's)
export function probeOptions(name, loopback = false) {
	const probe = fs.readFileSync(path.join(loopback ? PROBES_LOOPBACK : PROBES, `${name}.luau`), "utf8");
	const match = probe.match(/--\s*parity:([^\r\n]*)/);
	const options = {};
	for (const word of match ? match[1].trim().split(/\s+/).filter(Boolean) : []) {
		const [key, value] = word.split("=");
		options[key] = value ?? true;
	}
	return options;
}

export function readKnown(server = false, loopback = false) {
	const file = loopback ? KNOWN_LOOPBACK : server ? KNOWN_SERVER : KNOWN;
	if (!fs.existsSync(file)) return {};
	return JSON.parse(fs.readFileSync(file, "utf8"));
}

// Whether a probe runs on a server too: not one that needs a client's screen (a device or a renderer), nor one r-engine runs as a
// plugin's code ("context=edit")
export function serverProbe(name) {
	const options = probeOptions(name);
	// (a probe captured by hand has its client's capture alone, where nothing judges a server's lines, or a server's as well)
	const captured = options.capture !== "hand" || fs.existsSync(path.join(EXPECTED_SERVER, `${name}.txt`));
	return captured && !options.device && !options.rendered && !options.context && !options.topbar;
}

// ("topbar": a probe of Roblox's top bar, captured on a client running its core scripts with a 58 px inset on a 1280 x 720 screen;
// r-engine runs it with a client profile of that device. --capture records it in a Studio play test, whose client runs its core
// scripts, and a probe recorded there takes that client's profile, STUDIO_PLAY_PROFILE: README.md)
export const TOPBAR_PROFILE = JSON.stringify({ device: { topbarInset: 58, viewport: [1280, 720] } });
// ("rendered": a probe captured on a rendered desktop client, 1920 x 1080 at device scale 1 under a 58 px top-bar inset, with no
// core scripts)
export const RENDERED_PROFILE = JSON.stringify({ device: { topbarInset: 58, viewport: [1920, 1080] } });
// The same screen without a top bar, for a recording whose client ran none (its header says "no top-bar inset": renderedWithoutTopbar)
export const RENDERED_NO_TOPBAR_PROFILE = JSON.stringify({ device: { topbarInset: 0, viewport: [1920, 1080] } });
// ("topbar=gamepad": the same for a player who has picked up a gamepad, with a keyboard and a mouse connected too)
export const TOPBAR_GAMEPAD_PROFILE = JSON.stringify({
	device: { inputs: { keyboard: true, mouse: true, touch: false, gamepad: true }, preferredInput: "Gamepad", lastInputType: "Gamepad1", topbarInset: 58, viewport: [800, 600] },
});
// (a probe recorded in a Studio play test's client, its expected file's "# engine:" line says: that client runs Roblox's top bar,
// a 58 px inset (GuiService:GetGuiInset), so r-engine's client has it too: recordings parity/gui_objects_at_position_plain and
// parity/gui_detached, 2026-12-16)
// Its place was never published, so Studio refuses every data store and memory store in it ("You must publish this place to the web to
// access DataStore.": recordings parity-server/stores_sync/2026-12-20-072136-1f116e and parity/stores_sync), and r-engine's is one too.
// Its PC's language is English (Europe): LocalizationService.SystemLocaleId reads en-150 on both sides (readonly_properties).
// Its character has loaded the animations of its Animate script before a probe starts, on both sides (animation_writes).
// A play session's player is connected under a positive id. Only the recording
// replaces its printed id with zero. Use a distinct synthetic player so literal
// arguments such as 0 and 1 still exercise the probe's own cases.
const PLAY = JSON.parse(fs.readFileSync(path.join(HERE, "studio-play.json"), "utf8"));
const EDIT_RENDERING = fs.readFileSync(path.join(HERE, "studio-edit.json"), "utf8");
const PLAYER_ID = new RegExp(`(?<![0-9-])${PLAY.identity.userId}(?![0-9])`, "g");
export const STUDIO_PLAY_PROFILE = JSON.stringify({ device: { topbarInset: 58 }, ...PLAY });
export const STUDIO_PLAY_SERVER_PROFILE = JSON.stringify(PLAY);
const ON_DEMAND_SERVER_PROFILE = JSON.stringify({ ...PLAY, game: { ...PLAY.game, studioServerPreloads: false } });
// Keep the whole join on the first line so the recorded script's line numbers do not move. A server may already have a
// character when the recorder starts the probe. Wait for the ordinary load instead of requesting a second one.
export const STUDIO_PLAY_SERVER_JOIN = " Context.Join()";
const JOIN_WITH_CHARACTER = " do local p = Context.Join() if not p.Character then p.CharacterAdded:Wait() end end";

// (and that client steps 240 frames a second, the Maximum Frame Rate of the Studio these recordings come from, so a probe that counts
// frames reads what steps of 1/240 s give: recordings parity/deferred_points/2026-12-16-182428-c29bc9 and
// parity/audio_player/2026-12-18-054005-58ad5c)
export const STUDIO_PLAY_FPS = 240;

// Whether a client probe's expected file was recorded in a Studio play test's client
export function studioPlayClient(name) {
	return Boolean(readExpected(name)?.header.some(line => line.startsWith("# engine:") && line.includes("a Studio play test's client")));
}

// Whether a rendered client probe's expected file was recorded on a client with no top bar, whose GUI starts at the screen's top
export function renderedWithoutTopbar(name) {
	return Boolean(readExpected(name)?.header.some(line => line.startsWith("# engine:") && line.includes("no top-bar inset")));
}

// (a client our own automation tool ran shows none of its frames but in a "rendered" or "topbar" probe, and such a client places the
// parts its joints move only when something reads them: src/world/joints/unread.rs)
export const UNDRAWN_PROFILE = JSON.stringify({ device: { draws: false } });

// Whether a client probe's expected file was recorded in such a client
export function undrawnClient(name) {
	return Boolean(readExpected(name)?.header.some(line => line.startsWith("# engine:") && line.includes("a client our own automation tool ran")));
}

// Whether a paired probe's expected file was
export function undrawnClients(name) {
	return Boolean(readExpected(name, false, true)?.header.some(line => line.startsWith("# engine:") && /a server and \d+ clients? our own automation tool ran/.test(line)));
}

// The device scale a rendered client probe's recording was drawn at: what its header says ("at device scale 1.5"), else that of the
// display the Studio play tests are recorded on (parity/gui_objects_at_position/2026-12-20-171218-23b337 names it, and
// parity/gui_layout/2026-12-16-183053-59840e has its sizes in thirds of a unit), else 1
export const STUDIO_PLAY_SCALE = "1.5";
export function renderedScale(name) {
	const engine = readExpected(name)?.header.find(line => line.startsWith("# engine:"));
	return engine?.match(/at device scale (\d+(?:\.\d+)?)/)?.[1] ?? (studioPlayClient(name) ? STUDIO_PLAY_SCALE : "1");
}

// Whether a probe's server expected file was recorded in a Studio play test's server, which steps as fast as its client: the
// recordings that measure it read 238 to 241 frames a second (parity-server/docs_camera_fov/2026-12-18-203501-8dcc14,
// parity-server/engine_threads/2026-12-18-213027-202400), and its frame-counting probes match at STUDIO_PLAY_FPS
// (audio_mixer, style_timing, style_link_signals, docs_animation_track_conflict), where 60 missed them
export function studioPlayServer(name) {
	return Boolean(readExpected(name, true)?.header.some(line => line.startsWith("# engine:") && line.includes("a Studio play test's server")));
}

// Whether a plugin's code probe ("context=edit") was recorded in a Studio edit session, which steps at STUDIO_PLAY_FPS too while nothing
// plays (236 to 241 a second in two sessions, as a tween and Heartbeat see it: recording parity-edit/edit_frames/2026-12-20-074400-030851)
function studioEditHeader(name) {
	return readExpected(name)?.header.find(line => line.startsWith("# engine:") && line.includes("a Studio edit session's"));
}

function defaultREngine() {
	const exe = path.join(REPO, "target", "release", process.platform === "win32" ? "r-engine.exe" : "r-engine");
	return fs.existsSync(exe) ? exe : null;
}

// The probe's print collects its lines and the harness prints them when the probe has ended, as a real engine's test runner
// does, so the probe's lines never reach LogService.MessageOut, which
// a probe may be listening to. tests/parity.rs wraps the same way.
export const HARNESS_PRINT = `local __ParityLines, __ParityRealPrint = {}, print
local function print(...)
	local Parts = table.pack(...)
	for Index = 1, Parts.n do
		Parts[Index] = tostring(Parts[Index])
	end
	table.insert(__ParityLines, table.concat(Parts, " ", 1, Parts.n))
end`;
export const HARNESS_FLUSH = `for _, Line in __ParityLines do
	__ParityRealPrint(Line)
end
__ParityRealPrint("@done")`;

// The lines rEngineRun writes before a probe's body
const HARNESS_LINES = 1 + HARNESS_PRINT.split("\n").length;

// The recording's clock at the start of a physics probe, before it creates any assemblies.
// This is an input to one run. Never derive it from a fall or try other clocks on a mismatch.
export function recordedWorldPhase(header) {
	const entries = header.filter(line => line.startsWith("# physics world phase:"));
	if (!entries.length) return undefined;
	const phase = /^# physics world phase: ([0-3])$/.exec(entries[0])?.[1];
	if (entries.length !== 1 || phase === undefined) throw new Error("expected one recorded physics world phase (0 to 3)");
	return phase;
}

// A probe's `r-engine run`: the harness's text, the name of the file it is (the harness's module is named by it, so it is the
// same whether the file is written or the text given with a batch's job), and the run's other arguments.
export function rEngineRun(name, scratch, server = false, realAssets = false) {
	const harness = path.join(scratch, `${name}.luau`);
	const options = probeOptions(name);
	const playServer = server && studioPlayServer(name);
	const join = options["server-start"] === "character" ? JOIN_WITH_CHARACTER : STUDIO_PLAY_SERVER_JOIN;
	const text = `return function(Context)${playServer ? join : ""}\n${HARNESS_PRINT}\n${body(name)}\n${HARNESS_FLUSH}\nend\n`;
	// (the server capture's place has ServerScriptService.LoadStringEnabled on;
	// "context=edit" runs it as a plugin's code, in r-engine's edit run context: a probe captured at identity 4, which has the
	// Plugin capability a game script lacks)
	const context = server ? ["--run-context", "server", "--load-string"] : options.context === "edit" ? ["--mode", "edit", "--run-context", "edit"] : [];
	// ("identity=4": a probe the capture ran at the command bar's identity: the harness's own code runs at it, as the capture's job
	// did, and the scripts it starts at a game script's. "identity=2" with "context=edit": an edit run whose code is a game
	// script's, held to a plugin's capture)
	if (options.identity === "4" || options.identity === "2") context.push("--identity", options.identity);
	// ("studio=false": a probe of what a running game refuses that Studio allows, as the capture's client and server are one:
	// `--studio false`, r-engine's live game)
	if (options.studio === "false") context.push("--studio", "false");
	// ("physics=on": a probe of simulated motion. A real session always simulates; r-engine does when asked)
	if (options.physics === "on") context.push("--physics", "on");
	context.push("--animations", localAssets(scratch, text, server, realAssets));
	// ("timeout=<seconds>": the script timeout the capture set with ScriptContext:SetTimeout, which a game script may not call;
	// the run goes on past timeouts, as a client does)
	if (options.timeout) context.push("--script-timeout", String(options.timeout), "--max-script-timeouts", "0");
	// (a top-bar probe recorded in a Studio play test's client takes that client's profile below: STUDIO_PLAY_PROFILE)
	if (options.topbar && !server && !studioPlayClient(name)) context.push("--client-profile", options.topbar === "gamepad" ? TOPBAR_GAMEPAD_PROFILE : TOPBAR_PROFILE);
	// ("device=phone": captured on the sim's phone, an 844 x 390 touch screen; r-engine's phone preset is that device)
	if (options.device === "phone" && !server) context.push("--client-profile", "phone");
	// ("device=desktop rendered": captured on a rendered 1920 x 1080 desktop client, whose GUI sits below a 58 px top-bar inset, at
	// the device scale renderedScale gives)
	else if (options.rendered && !options.topbar && !server) context.push("--client-profile", renderedWithoutTopbar(name) ? RENDERED_NO_TOPBAR_PROFILE : RENDERED_PROFILE, "--scale", renderedScale(name));
	// (recorded in a Studio play test's client, whose GUI sits below its top bar's 58 px inset: STUDIO_PLAY_PROFILE)
	else if (options.topbar !== "gamepad" && !options.device && !server && studioPlayClient(name)) context.push("--client-profile", STUDIO_PLAY_PROFILE);
	else if (!options.topbar && !options.device && options.context !== "edit" && !server && undrawnClient(name)) context.push("--client-profile", UNDRAWN_PROFILE);
	// (a Studio play test client's frame step, whatever else its profile: STUDIO_PLAY_FPS)
	const edit = !server && options.context === "edit" ? studioEditHeader(name) : undefined;
	// The command bar sessions on this Studio build use the recording machine's saved Rendering preferences.
	if (edit?.includes("Roblox Studio 0.751.0.7511587, a Studio edit session's") && edit.includes("Studio's own MCP server")) context.push("--client-profile", EDIT_RENDERING);
	if (!server && (studioPlayClient(name) || edit)) context.push("--fps", String(STUDIO_PLAY_FPS));
	// (a Studio play test server's too: studioPlayServer)
	if (playServer) {
		const profile = options["server-services"] === "on-demand" ? ON_DEMAND_SERVER_PROFILE : STUDIO_PLAY_SERVER_PROFILE;
		context.push("--fps", String(STUDIO_PLAY_FPS), "--client-profile", profile);
	}
	// ("sources": the probe's scripts are clones of the templates places/sources.project.json holds, P.script)
	// ("project=<name>": the place of places/<name>.project.json, as a paired probe's)
	const place = options.sources ? ["--rojo", SOURCES_PROJECT] : options.project ? ["--rojo", path.join(HERE, "places", `${options.project}.project.json`)] : ["--roots", emptyRoot(scratch)];
	// The Studio play tests and the Edit sessions recorded with Deferred signals use the same place.
	if (server ? studioPlayServer(name) : studioPlayClient(name) || edit?.includes("Workspace.SignalBehavior Deferred")) place.push("--snapshot", BARE_PLACE);
	// (300 s of the run's clock, the capture's cap on one job: a probe may wait on the engine, ten seconds a translator)
	const run = { harness, text, seconds: 300, args: [...place, "--seconds", "300", ...context] };
	if (options.physics === "on") {
		const phase = recordedWorldPhase(readExpected(name, server)?.header ?? []);
		if (phase !== undefined) run.worldPhase = phase;
	}
	return run;
}

// Only the session metadata describes the account. A printed refusal can also
// be an ordinary game error, even in a signed-in session.
function signedOutOnline(name) {
	return readExpected(name, false, true)?.header.some(line => line.startsWith("# engine:")
		&& line.split(/[;(),]/).some(part => part.trim() === "online and signed out"));
}

// Match tests/parity.rs parity_words: only the first header supplies options.
export function loopbackWords(probe) {
	return probe.match(/^[^\S\r\n]*--[^\S\r\n]*parity:([^\r\n]*)/m)?.[1].trim().split(/\s+/).filter(Boolean) ?? [];
}

// A paired probe's `r-engine run --run-context loopback`: the harness's Server and Client run the probe's two sides; the client
// prints both sides' lines (loopback.luau), then `@done`.
export function rEngineRunLoopback(name, scratch) {
	const harness = path.join(scratch, `${name}.luau`);
	// (several clients: each runs the client's half and client 1, which prints every side's lines, ends the run)
	const clients = loopbackClients(name);
	const done = clients > 1 ? `if P.client == 1 then __LoopbackRealPrint("@done") end` : `__LoopbackRealPrint("@done")`;
	const words = loopbackWords(fs.readFileSync(path.join(PROBES_LOOPBACK, `${name}.luau`), "utf8"));
	const keys = words.includes("keys");
	const playerScripts = keys || words.includes("player-scripts");
	const keyboard = keys ? fs.readFileSync(path.join(HERE, "keys.luau"), "utf8") : "";
	const text = `return {\n\tServer = function(Context)\n${loopbackText(name, "server")}\nend,\n\tClient = function(Context)\n${keyboard}${loopbackText(name, "client")}\n${done}\nend,\n}\n`;
	const undrawn = undrawnClients(name);
	const roster = [];
	if (clients > 1) roster.push("--client-profile", loopbackRoster(clients, undrawn));
	else if (loopbackWeb(name)) roster.push("--client-profile", WEB_PROFILE);
	else if (signedOutOnline(name)) roster.push("--client-profile", JSON.stringify({ identity: { userId: 0 }, web: { users: {} } }));
	if (undrawn && clients === 1) roster.push("--client-profile", UNDRAWN_PROFILE);
	if (playerScripts) roster.push("--client-profile", JSON.stringify({ playerScripts: true }));
	const physics = keys || loopbackPhysics(name) ? ["--physics", "on"] : [];
	const mouse = keys || loopbackMouse(name) ? ["--mouse"] : [];
	// The spawn capture has a supporting floor with its top at Y = 0 (character_tools makes its own).
	let place;
	if (loopbackJointsOff(name)) place = ["--rojo", JOINTS_OFF];
	else if (loopbackTerrainColors(name)) place = ["--rojo", TERRAIN_COLORS];
	else if (loopbackSignals(name)) place = ["--rojo", path.join(HERE, "places", `signals-${loopbackSignals(name)}.project.json`)];
	else if (loopbackStreaming(name)) place = ["--rojo", path.join(HERE, "places", `streaming-${loopbackStreaming(name)}.project.json`)];
	else if (loopbackProject(name)) place = ["--rojo", path.join(HERE, "places", `${loopbackProject(name)}.project.json`)];
	else if (name === "character_spawn") place = ["--rojo", BASEPLATE];
	else place = ["--roots", emptyRoot(scratch)];
	if (loopbackBarePlace(name)) place.push("--snapshot", BARE_PLACE);
	return { harness, text, seconds: loopbackSeconds(name), args: [...place, "--seconds", String(loopbackSeconds(name)), "--run-context", "loopback", ...roster, ...physics, ...mouse, "--animations", `${ANIMATIONS};${CLIPS}`] };
}

// The probes' project: a folder with nothing in it
export function emptyRoot(scratch) {
	const empty = path.join(scratch, "empty");
	fs.mkdirSync(empty, { recursive: true });
	return empty;
}

// How long a run in a process of its own may take on the clock before this process stops it, in milliseconds: the
// process's own cap (its `--max-wall-seconds`, else R_ENGINE_MAX_WALL_SECONDS, else watchdog.rs's ten minutes and 20 s for
// each of the run's seconds) and half a minute for its start and its end. A run without a cap of its own (0) is held to
// the same default: a process that neither ends nor is stopped would hold this one, and whatever runs it, for ever.
// R_ENGINE_RUN_TIMEOUT_MS overrides it (tests, callers).
export function aloneTimeoutMs(run, environment = process.env) {
	const override = Number(environment.R_ENGINE_RUN_TIMEOUT_MS?.trim() || NaN);
	if (Number.isFinite(override) && override > 0) return Math.min(2_147_483_647, Math.ceil(override));
	const at = run.args.indexOf("--max-wall-seconds");
	const named = at >= 0 ? Number(run.args[at + 1]) : NaN;
	const fromEnvironment = Number(environment.R_ENGINE_MAX_WALL_SECONDS?.trim() || NaN);
	const fallback = 600 + 20 * run.seconds;
	const own = Number.isFinite(named) ? named : Number.isFinite(fromEnvironment) ? fromEnvironment : fallback;
	return Math.min(2_147_483_647, Math.ceil((own > 0 ? own : fallback) * 1000) + 30_000);
}

// One run (rEngineRun's or rEngineRunLoopback's) in an `r-engine run` process of its own, its harness written to its file: the printed
// lines (the run's own `@done` dropped), the errors and warnings scripts and the engine reported (output, not failures: a
// real engine reports them too), and why the run failed if it did. The process is stopped when it outlasts
// aloneTimeoutMs: the run is then reported as failed, like one that crashed.
// What r-engine runs with: public-asset-worker.mjs as its asset worker when none is set, so a cloud font family's faces download
// by asset delivery's public route, with no credentials, and measure as themselves (src/text_measure_cloud.rs). An
// R_ENGINE_ASSET_WORKER that is set, even to nothing, stays. And with no CPU-time backstop (watchdog.rs host_backstop): the work clock
// alone times the scripts of a probe with a script timeout, so a slow or shared host prints what any other does.
export function runEnvironment(environment = process.env, worldPhase) {
	environment = { ...environment, R_ENGINE_HOST_BACKSTOP: "0" };
	if (worldPhase !== undefined) {
		environment.R_ENGINE_PHYSICS_WORLD_PHASE = worldPhase;
		delete environment.R_ENGINE_PHYSICS_BIRTH_TICKS;
	}
	if (environment.R_ENGINE_ASSET_WORKER !== undefined) return environment;
	return { ...environment, R_ENGINE_ASSET_WORKER: process.execPath, R_ENGINE_ASSET_WORKER_ARGS: `'${path.join(HERE, "public-asset-worker.mjs")}'` };
}

// The profile fields an engine said it doesn't know, by engine: the merge train runs main's engine with a change's runner, whose
// profiles may name a field the same change adds. That engine runs without it, as its own runner ran it.
const UNKNOWN_FIELDS = new Map();

// The profile field a failed run's message says its engine doesn't know (client_profile.rs `known`), as a path: ["game", "published"]
export function unknownField(error) {
	return /client profile inline: (\w+(?:\.\w+)*) is not a client profile field\b/.exec(error ?? "")?.[1].split(".");
}

// A run's arguments with the inline profile's `fields` left out
export function withoutFields(args, fields) {
	const at = args.indexOf("--client-profile") + 1;
	if (at === 0 || !fields?.length || !args[at].startsWith("{")) return args;
	const profile = JSON.parse(args[at]);
	for (const field of fields) {
		const section = field.slice(0, -1).reduce((value, key) => value?.[key], profile);
		if (section) delete section[field.at(-1)];
	}
	return args.with(at, JSON.stringify(profile));
}

function runAlone(rEngine, run) {
	const ran = runOnce(rEngine, { ...run, args: withoutFields(run.args, UNKNOWN_FIELDS.get(rEngine)) });
	const field = unknownField(ran.errors[0]);
	const known = UNKNOWN_FIELDS.get(rEngine) ?? [];
	if (!field || known.some(other => other.join(".") === field.join("."))) return ran;
	UNKNOWN_FIELDS.set(rEngine, [...known, field]);
	return runAlone(rEngine, run);
}

function runOnce(rEngine, run) {
	fs.writeFileSync(run.harness, run.text);
	const timeout = aloneTimeoutMs(run);
	const result = spawnSync(rEngine, ["run", "--harness", run.harness, ...run.args], {
		encoding: "utf8", maxBuffer: 256 * 1024 * 1024, windowsHide: true, timeout, killSignal: "SIGKILL", env: runEnvironment(process.env, run.worldPhase),
	});
	if (result.error?.code === "ETIMEDOUT") {
		return { lines: [], messages: [], errors: [`r-engine did not end within ${Math.round(timeout / 100) / 10} s on the clock and was stopped`] };
	}
	let summary;
	try {
		summary = JSON.parse((result.stdout || "").trim().split("\n").at(-1));
	} catch {
		return { lines: [], messages: [], errors: [`r-engine exited ${result.status}: ${(result.stderr || "").trim().split("\n").slice(-3).join(" / ")}`] };
	}
	return readSummary(summary, run.args);
}

// One probe through `r-engine run`, in a process of its own
export function runInREngine(name, rEngine, scratch, server = false, realAssets = false) {
	return runAlone(rEngine, rEngineRun(name, scratch, server, realAssets));
}

// One paired probe through `r-engine run --run-context loopback`, in a process of its own
export function runInREngineLoopback(name, rEngine, scratch) {
	return runAlone(rEngine, rEngineRunLoopback(name, scratch));
}

// Apply the recorder's identity substitution to this play profile's prints only.
// Keep signs, punctuation, and numbers that merely contain these digits.
export function playPrint(line, profile) {
	return profile === STUDIO_PLAY_PROFILE || profile === STUDIO_PLAY_SERVER_PROFILE || profile === ON_DEMAND_SERVER_PROFILE
		? line.replace(PLAYER_ID, "0") : line;
}

// A run's summary read: its printed lines (its `@done` dropped), the other output lines, and why it failed if it did
function readSummary(summary, args) {
	const at = args.indexOf("--client-profile");
	const profile = at < 0 ? null : args[at + 1];
	const lines = [];
	const errors = [];
	const messages = [];
	for (const entry of summary.output || []) {
		if (entry.kind === "print" && entry.message !== "@done") {
			const msg = playPrint(String(entry.message), profile);
			if (msg.indexOf("\n") < 0) lines.push(msg);
			else for (const part of msg.split("\n")) lines.push(part);
		} else if (entry.kind !== "print") {
			const msg = String(entry.message);
			const nl = msg.indexOf("\n");
			messages.push(`${entry.side ? `${entry.side} ` : ""}${entry.kind}: ${nl < 0 ? msg : msg.slice(0, nl)}`);
		}
	}
	if (!summary.done) errors.push(`the probe did not finish (status ${summary.status}${summary.failure ? `: ${summary.failure}` : ""})`);
	return { lines, messages, errors };
}

// The exit codes an `r-engine run` prints its summary with (docs/cli.md "Exit codes"): it finished, its harness or a frame
// failed, or its script timeouts stopped it. With any other a run of its own prints none (a wall-clock cap, a crash).
const SUMMARY_EXITS = [0, 1, 126];

// How many of a batch's runs go on at once: the probes do not share a clock or a DataModel (each has its own engine and
// VM), so they only share the processors. One more for every BATCH_WORKER_RUNS runs, to BATCH_WORKERS and the processors:
// each holds an engine's memory, and with few runs the process's own start is most of the time (measured on 4 processors,
// 23 probes: 1 worker 0.69 s and 86 MB in the process, 2 workers 0.51 s and 93 MB, 4 workers 0.42 s and 107 MB; all 228
// probes with 4 workers 29 s, 67 s as a process each; on 16 processors, all 346 client probes with 4 workers 55.5 s, with
// 12 workers 20.7 s, and the same lines, byte for byte, in every probe of the three sets). R_ENGINE_PARITY_WORKERS=<n> sets
// the cap instead (4 was the cap before).
const BATCH_WORKERS = 12;
const BATCH_WORKER_RUNS = 12;
export function batchWorkers(runs, processors = os.availableParallelism(), cap = workerCap(process.env.R_ENGINE_PARITY_WORKERS)) {
	return Math.max(1, Math.min(cap, processors, Math.ceil(runs / BATCH_WORKER_RUNS)));
}

// R_ENGINE_PARITY_WORKERS' cap on a batch's workers, a whole number from 1 up; BATCH_WORKERS without one
export function workerCap(value) {
	const cap = Number(value?.trim() || NaN);
	return Number.isSafeInteger(cap) && cap >= 1 ? cap : BATCH_WORKERS;
}

// A batch's jobs in the order its workers take them: a run with a script timeout (timeout=<seconds>) first, as it keeps
// its worker busy until its work clock passes the limit, again and again (timeout_points: 13.6 s of one core, against 26 s
// of cores for the client set's 345 other probes together, measured in one batch), so the batch ends when the longest run
// does rather than that long after a worker reached it. The rest keep their order; results are read by id, so the order
// changes no output.
export function longestFirst(jobs) {
	const timed = (job) => job.args.includes("--script-timeout");
	return [...jobs.filter(timed), ...jobs.filter(job => !timed(job))];
}

// A run's arguments without `--max-output-bytes <n>`: what bounds a job's output inside a batch, where every job's
// output is held in one process and printed on one line
function withoutOutputCap(args) {
	const at = args.indexOf("--max-output-bytes");
	return at < 0 ? args : [...args.slice(0, at), ...args.slice(at + 2)];
}

// Several runs (rEngineRun's or rEngineRunLoopback's, either as an array preserving duplicates or as an object keyed by probe
// name) through ONE `r-engine run --batch` process, which reads the jobs from its standard input and each job's harness text
// from its job: no file is written, and the process starts once (a run of its own takes a process, on Windows a console
// host with it, and the engine's start for every probe). Each job is a run of its own in every other way: its own engine,
// VM and DataModel, the arguments a process of its own gets, an independent per-probe wall-clock cap, and a 256 MiB
// per-probe output cap matching `runAlone`.
//
// An explicit supervisor wall-clock timeout guards the batched `spawnSync` call so a stuck batch process cannot hang
// indefinitely and falls back cleanly to one-shot `runAlone` execution.
//
// A probe is read from the batch only when its job ended as a run of its own ends with a summary (SUMMARY_EXITS). Any
// other probe (its job hit the cap or output cap, the batch timed out, crashed or printed nothing, was killed, or is an
// older r-engine's that knows no job text) runs again in a process of its own, so what is reported for it is what `--no-batch`
// reports.
export function runBatch(rEngine, runs) {
	const asArray = Array.isArray(runs);
	const items = asArray
		? runs.map((run, index) => ({ id: String(index), run }))
		: Object.keys(runs).map(name => ({ id: name, run: runs[name] }));
	const byId = Object.create(null);
	// --batch shares its environment. Jobs with a recorded clock share a process only with that clock.
	const groups = new Map();
	for (const item of items) {
		const phase = item.run.worldPhase;
		if (!groups.has(phase)) groups.set(phase, []);
		groups.get(phase).push(item);
	}
	for (const [phase, group] of groups) {
		if (group.length < 2) continue;
		// (a process's own cap, watchdog.rs: R_ENGINE_MAX_WALL_SECONDS, else ten minutes and 20 s for each of the run's seconds; 0 is none)
		const fromEnvironment = Number(process.env.R_ENGINE_MAX_WALL_SECONDS?.trim() || NaN);
		const workers = batchWorkers(group.length);
		let maxCapSeconds = 0;
		const jobs = group.map(({ id, run }) => {
			const cap = Number.isFinite(fromEnvironment) ? fromEnvironment : 600 + 20 * run.seconds;
			if (cap > maxCapSeconds) maxCapSeconds = cap;
			return {
				id,
				harness: run.text,
				args: [
					"--harness", run.harness,
					...withoutFields(run.args, UNKNOWN_FIELDS.get(rEngine)),
					...(run.args.includes("--max-output-bytes") ? [] : ["--max-output-bytes", String(256 * 1024 * 1024)]),
					...(cap > 0 && !run.args.includes("--max-wall-seconds") ? ["--max-wall-seconds", String(cap)] : []),
				],
			};
		});
		// Explicit supervisor timeout on the batched process: R_ENGINE_BATCH_TIMEOUT_MS overrides for tests/callers, else
		// derived from the waves of jobs times the per-job cap plus startup/teardown headroom (minimum 30 s).
		const envTimeoutMs = Number(process.env.R_ENGINE_BATCH_TIMEOUT_MS?.trim() || NaN);
		const waves = Math.ceil(jobs.length / workers);
		const perJobMs = maxCapSeconds > 0 ? maxCapSeconds * 1000 : 1200 * 1000;
		const supervisorTimeoutMs = Number.isFinite(envTimeoutMs) && envTimeoutMs > 0
			? envTimeoutMs
			: Math.min(2_147_483_647, Math.max(30_000, waves * perJobMs + 30_000));
		const result = spawnSync(rEngine, ["run", "--batch", "-"], {
			input: JSON.stringify({ workers, jobs: longestFirst(jobs) }),
			env: runEnvironment(process.env, phase),
			maxBuffer: 1024 * 1024 * 1024,
			timeout: supervisorTimeoutMs,
			windowsHide: true,
			// (Windows: with no console of its own the process needs no console host started for it; r-engine ends when this
			// process is gone, which a console's Ctrl+C would otherwise tell it)
			detached: process.platform === "win32",
		});
		let results = [];
		if (!result.error && result.status === 0 && result.stdout) {
			try {
				const raw = result.stdout.toString("utf8");
				let end = raw.length;
				while (end > 0 && raw.charCodeAt(end - 1) <= 32) end--;
				const nl = raw.lastIndexOf("\n", end - 1);
				results = JSON.parse(nl < 0 ? raw.slice(0, end) : raw.slice(nl + 1, end)).results || [];
			} catch {
				results = [];
			}
		}
		const runsById = new Map(jobs.map(job => [job.id, job.args]));
		for (const entry of results) {
			if (entry && runsById.has(entry.id) && entry.summary && SUMMARY_EXITS.includes(entry.code)) {
				byId[entry.id] = readSummary(entry.summary, runsById.get(entry.id));
			}
		}
	}
	// (a process of its own is bounded by its own buffer, as `--no-batch` runs are: a job's output cap is the batch's)
	for (const { id, run } of items) {
		if (byId[id]) continue;
		const known = UNKNOWN_FIELDS.get(rEngine);
		byId[id] = runAlone(rEngine, { ...run, args: withoutOutputCap(run.args) });
		// (an engine that turned out not to know a field of the profiles: the others go through a batch again, without it)
		if (UNKNOWN_FIELDS.get(rEngine) !== known) {
			Object.assign(byId, runBatch(rEngine, Object.fromEntries(items.filter(other => !byId[other.id]).map(other => [other.id, other.run]))));
			break;
		}
	}
	if (asArray) return items.map(({ id }) => byId[id]);
	return byId;
}

// One probe through r-interface, which adds a GUI layout and a renderer to r-engine: `r-interface render` of the body as
// a fixture, in play mode on the probe's device, on the capture client's screen (1920x1080 at scale 1 under a 58 px
// top-bar inset, as a probe's coordinates line prints it), for 5 s of game time or the probe's "-- parity: r-interface-time=<s>".
// R_INTERFACE_BIN picks an r-interface build, as for r-interface itself.
export function runInRInterface(name, checkout, scratch) {
	const fixture = path.join(scratch, `${name}.luau`);
	fs.writeFileSync(fixture, `return function(Target)\n${HARNESS_PRINT}\n${body(name)}\n${HARNESS_FLUSH}\nend\n`);
	const out = path.join(scratch, `${name}-r-interface`);
	const options = probeOptions(name);
	const device = String(options.device || "desktop");
	const time = String(Number(options["r-interface-time"]) > 0 ? Number(options["r-interface-time"]) : 5);
	const result = spawnSync(process.execPath, [path.join(checkout, "cli", "r-interface.mjs"), "render", "--fixture", fixture, "--mode", "play",
		"--device", device, "--topbar-inset", "58", "--viewport", "1920x1080", "--scale", "1", "--time", time, "--out", out], {
		encoding: "utf8", cwd: checkout, maxBuffer: 256 * 1024 * 1024, windowsHide: true,
	});
	let scene;
	try {
		scene = JSON.parse(fs.readFileSync(path.join(out, "scene.json"), "utf8"));
	} catch {
		return { lines: [], messages: [], errors: [`r-interface exited ${result.status}: ${(result.stderr || "").trim().split("\n").slice(-3).join(" / ")}`] };
	}
	const lines = [];
	const messages = [];
	let done = false;
	for (const entry of scene.diagnostics?.output || []) {
		if (entry.kind === "print" && entry.message === "@done") done = true;
		else if (entry.kind === "print") lines.push(...String(entry.message).split("\n"));
		else messages.push(`${entry.kind}: ${String(entry.message).split("\n")[0]}`);
	}
	return { lines, messages, errors: done ? [] : [`the probe did not finish within r-interface's ${time} seconds (a longer probe says "-- parity: r-interface-time=<s>")`] };
}

// A line diff (longest common subsequence), as [kind, expectedIndex, actualIndex] with kind " ", "-" or "+".
//
// The lines the two start with in common are paired first and no table is made for them: the walk below pairs two equal
// lines it stands at whatever the table says, and the table's other entries are about the lines after them only, so the
// result is the one a table of all the lines gives. Equal outputs, which nearly every probe's are, take a pass over
// their lines and no table at all (a table of two 10,000-line outputs was 400 MB).
export function diffLines(expected, actual) {
	const n = expected.length, m = actual.length;
	let start = 0;
	while (start < n && start < m && expected[start] === actual[start]) start++;
	const out = [];
	for (let index = 0; index < start; index++) out.push([" ", index, index]);
	if (start === n && start === m) return out;
	// (rows and columns `start` and after: the entries the walk reads from there on)
	const table = Array.from({ length: n + 1 }, (_, row) => row < start ? null : new Uint32Array(m + 1));
	for (let i = n - 1; i >= start; i--) {
		for (let j = m - 1; j >= start; j--) {
			table[i][j] = expected[i] === actual[j] ? table[i + 1][j + 1] + 1 : Math.max(table[i + 1][j], table[i][j + 1]);
		}
	}
	let i = start, j = start;
	while (i < n || j < m) {
		if (i < n && j < m && expected[i] === actual[j]) {
			out.push([" ", i++, j++]);
		} else if (j < m && (i === n || table[i][j + 1] >= table[i + 1][j])) {
			out.push(["+", null, j++]);
		} else {
			out.push(["-", i++, null]);
		}
	}
	return out;
}

// Compare a probe's lines with the expected ones: every expected line r-engine did not print is a difference, unless
// known.json lists it (by the start of the expected line) as a known one.
export function compare(name, expected, actual, known) {
	const notes = known[name] || [];
	const diff = diffLines(expected, actual);
	const missing = diff.filter(([kind]) => kind === "-").map(([, i]) => expected[i]);
	const extra = diff.filter(([kind]) => kind === "+").map(([, , j]) => actual[j]);
	const knownLines = [];
	const unknownLines = [];
	for (const line of missing) {
		const note = notes.find(entry => line.startsWith(entry.line));
		(note ? knownLines : unknownLines).push(line);
	}
	const stale = notes.filter(entry => !missing.some(line => line.startsWith(entry.line))).map(entry => entry.line);
	return { total: expected.length, same: expected.length - missing.length, known: knownLines, unknown: unknownLines, extra, stale, diff };
}

function pad(text, width) {
	text = String(text);
	return text.length >= width ? text : text + " ".repeat(width - text.length);
}

function capture(names, server = false, loopback = false) {
	let command;
	try {
		command = captureCommand();
	} catch (error) {
		console.error(`parity: --capture: ${error.message}`);
		process.exit(2);
	}
	// (a top-bar probe runs in the capture's Studio play test, whose client runs its core scripts; one that waits for a gamepad's press
	// does not: the capture command presses nothing. README.md)
	const topbar = names.filter(name => !loopback && probeOptions(name).topbar === "gamepad");
	for (const name of topbar) console.error(`parity: ${name}: a top-bar probe that waits for a gamepad's press, left out: the capture command gives none (README.md)`);
	// (a probe captured in Studio's edit session, as a plugin's code, which no capture command runs: README.md says how)
	const studio = names.filter(name => !loopback && probeOptions(name).capture === "studio");
	for (const name of studio) console.error(`parity: ${name}: captured in a Studio edit session by hand, left out (README.md)`);
	// (a probe of what the capture command's engine lacks, a Studio beta's members or a published place, captured in a Studio play
	// test: README.md says how)
	const hand = names.filter(name => probeOptions(name, loopback).capture === "hand");
	for (const name of hand) console.error(`parity: ${name}: captured in a Studio play test by hand, left out (README.md)`);
	names = names.filter(name => !topbar.includes(name) && !studio.includes(name) && !hand.includes(name));
	if (!names.length) return;
	const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-"));
	const input = path.join(scratch, "bodies.json");
	const output = path.join(scratch, "outputs.json");
	// (a paired probe gives each side's whole text: the server's runs as a server Script, the client's as the client's job)
	const entry = name => loopback ? { name, loopback: true, server: loopbackText(name, "server"), client: loopbackText(name, "client") }
		: server ? { name, body: body(name), server: true } : { name, body: body(name) };
	fs.writeFileSync(input, JSON.stringify(names.map(entry)));
	const result = spawnSync(`${command} "${input}" "${output}"`, { stdio: "inherit", shell: true, windowsHide: true, cwd: REPO });
	if (result.status !== 0 || !fs.existsSync(output)) {
		console.error(`parity: the capture command failed (exit ${result.status})`);
		process.exit(1);
	}
	const captured = JSON.parse(fs.readFileSync(output, "utf8"));
	const folder = loopback ? EXPECTED_LOOPBACK : server ? EXPECTED_SERVER : EXPECTED;
	fs.mkdirSync(folder, { recursive: true });
	for (const name of names) {
		const entry = captured.probes?.[name];
		if (!entry || !entry.ok) {
			console.error(`parity: ${name}: not captured (${entry ? entry.error : "missing"})`);
			process.exitCode = 1;
			continue;
		}
		const fault = ERROR_IS_THE_ANSWER[`${loopback ? "loopback" : server ? "server" : "client"}/${name}`] ? null : recordingFault(entry.lines);
		if (fault) {
			console.error(`parity: ${name}: not written: ${fault}`);
			process.exitCode = 1;
			continue;
		}
		const header = [`# engine: ${entry.engine || captured.engine || "unknown"}`, `# captured: ${captured.date || new Date().toISOString().slice(0, 10)}`];
		fs.writeFileSync(path.join(folder, `${name}.txt`), [...header, ...entry.lines].join("\n") + "\n");
		console.log(`parity: ${name}: ${entry.lines.length} lines`);
	}
	fs.rmSync(scratch, { recursive: true, force: true });
}

function main() {
	const args = process.argv.slice(2);
	const options = { rEngine: defaultREngine(), rInterface: null, diff: false, json: null, capture: false, writeKnown: false, server: false, loopback: false, realAssets: false, batch: true, names: [] };
	for (let index = 0; index < args.length; index++) {
		const arg = args[index];
		if (arg === "--r-engine") options.rEngine = args[++index];
		else if (arg === "--r-interface") options.rInterface = args[++index];
		else if (arg === "--no-batch") options.batch = false;
		else if (arg === "--diff") options.diff = true;
		else if (arg === "--json") options.json = args[++index];
		else if (arg === "--lines") {
			options.lines = args[++index];
			if (!options.lines) throw new Error("--lines needs an output file");
		}
		else if (arg === "--capture") options.capture = true;
		else if (arg === "--write-known") options.writeKnown = true;
		else if (arg === "--server") options.server = true;
		else if (arg === "--loopback") options.loopback = true;
		else if (arg === "--real-assets") options.realAssets = true;
		else if (arg.startsWith("-")) throw new Error(`unknown option ${arg}`);
		else options.names.push(arg);
	}
	if (options.server && options.loopback) throw new Error("--loopback runs both sides; leave out --server");
	if (options.realAssets && (options.loopback || options.rInterface || options.capture || options.writeKnown)) throw new Error("--real-assets runs r-engine's client or server probes, and writes nothing");
	// (--real-assets: the probes that name an id a stand-in is for)
	const ids = standInIds();
	const loadsStandIn = name => ids.some(id => fs.readFileSync(path.join(PROBES, `${name}.luau`), "utf8").includes(id));
	const names = options.names.length ? options.names : options.loopback ? loopbackProbeNames() : probeNames().filter(name => (!options.server || serverProbe(name)) && (!options.realAssets || loadsStandIn(name)));
	if (options.capture) return capture(names, options.server, options.loopback);
	if (!options.rEngine && !options.rInterface) throw new Error("no r-engine: build it (cargo build --release) or pass --r-engine <exe>");
	if (options.rInterface && options.writeKnown) throw new Error("--write-known records r-engine's differences, not r-interface's");
	if (options.rInterface && options.server) throw new Error("--server runs r-engine as a server; r-interface hosts a client");
	if (options.rInterface && options.loopback) throw new Error("--loopback runs r-engine's own loopback");
	// (known.json lists r-engine's differences: through r-interface every line must match)
	const known = options.rInterface ? {} : readKnown(options.server, options.loopback);
	const host = options.rInterface ? "r-interface" : "r-engine";
	const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-parity-"));
	// (r-engine's probes go through one process: runBatch; `--no-batch` gives each a process of its own, as r-interface's have.
	// Pass an array rather than an object map so duplicate explicit probe names are preserved and run each time.)
	const batched = options.rInterface || !options.batch
		? null
		: runBatch(options.rEngine, names.map(name => (options.loopback ? rEngineRunLoopback(name, scratch) : rEngineRun(name, scratch, options.server, options.realAssets))));
	const rows = [];
	let failed = 0;
	for (let index = 0; index < names.length; index++) {
		const name = names[index];
		const expected = readExpected(name, options.server, options.loopback);
		const ran = options.rInterface ? runInRInterface(name, options.rInterface, scratch) : batched ? batched[index] : options.loopback ? runInREngineLoopback(name, options.rEngine, scratch) : runInREngine(name, options.rEngine, scratch, options.server, options.realAssets);
		if (!expected) {
			// (a client or server probe may wait for its recording; a paired one may not: tests/parity.rs fails it, so this does)
			const missing = options.loopback ? `tools/parity/expected/loopback/${name}.txt` : null;
			if (missing) failed++;
			rows.push({ name, status: "no expected output", missing, ran });
			continue;
		}
		ran.lines = asRecorded(ran.lines, name, expected.script);
		// (the lines left out of the comparison are left out of what is saved too: a byte comparison of two runs ignores them)
		if (expected.skip.length) ran.lines = notCompared(ran.lines, expected.skip);
		const result = compare(name, expected.lines, ran.lines, known);
		const status = ran.errors.length ? "error" : result.unknown.length ? "diff" : result.known.length ? "known" : "pass";
		if (status === "diff" || status === "error") failed++;
		rows.push({ name, status, result, ran, header: expected.header });
	}
	fs.rmSync(scratch, { recursive: true, force: true });
	console.log(`${pad("probe", 22)} ${pad("status", 8)} ${pad("lines", 6)} ${pad("same", 6)} ${pad("known", 6)} ${pad("diff", 6)}`);
	for (const row of rows) {
		const r = row.result;
		console.log(`${pad(row.name, 22)} ${pad(row.status, 8)} ${pad(r ? r.total : "-", 6)} ${pad(r ? r.same : "-", 6)} ${pad(r ? r.known.length : "-", 6)} ${pad(r ? r.unknown.length : "-", 6)}`);
		if (row.missing) console.log(`    no expected file: ${row.missing} (record it: run.mjs --loopback --capture ${row.name}); a paired probe lands only with one`);
		for (const error of row.ran.errors) console.log(`    error: ${error}`);
		if (r && r.stale.length) console.log(`    known.json entries that now match (remove them): ${r.stale.join(" | ")}`);
		if (r && (r.known.length || r.unknown.length) && !headerSource(row.header)) console.log(`    ${NO_SOURCE}`);
		// (on the real asset: a load that failed here, which is why its lines differ)
		if (options.realAssets) for (const message of row.ran.messages.filter(text => text.includes("Failed to load animation"))) console.log(`    ${message}`);
	}
	const totals = rows.reduce((sum, row) => {
		if (row.result) {
			sum.lines += row.result.total;
			sum.same += row.result.same;
			sum.known += row.result.known.length;
			sum.diff += row.result.unknown.length;
		}
		return sum;
	}, { lines: 0, same: 0, known: 0, diff: 0 });
	console.log(`${pad("total", 22)} ${pad(failed ? "FAIL" : "ok", 8)} ${pad(totals.lines, 6)} ${pad(totals.same, 6)} ${pad(totals.known, 6)} ${pad(totals.diff, 6)}`);
	if (options.diff) {
		for (const row of rows) {
			if (!row.result || (!row.result.unknown.length && !row.result.known.length)) continue;
			console.log(`\n--- ${row.name} (expected: real engine, -; ${host}, +)`);
			const { diff } = row.result;
			const expected = readExpected(row.name, options.server, options.loopback).lines;
			for (const [kind, i, j] of diff) {
				if (kind === "-") console.log(`- ${expected[i]}`);
				else if (kind === "+") console.log(`+ ${row.ran.lines[j]}`);
			}
		}
	}
	if (options.writeKnown) {
		// every expected line r-engine does not print, keeping the reason already written for it (probes not run keep theirs)
		const next = Object.fromEntries(Object.entries(known).filter(([name]) => !rows.some(row => row.name === name && row.result)));
		for (const row of rows) {
			if (!row.result) continue;
			const lines = [...row.result.known, ...row.result.unknown];
			if (!lines.length) continue;
			next[row.name] = lines.map(line => {
				const old = (known[row.name] || []).find(entry => line.startsWith(entry.line));
				return { line, why: old ? old.why : "not fixed yet" };
			});
		}
		const sorted = Object.fromEntries(Object.keys(next).sort().map(name => [name, next[name]]));
		const knownFile = options.loopback ? KNOWN_LOOPBACK : options.server ? KNOWN_SERVER : KNOWN;
		fs.writeFileSync(knownFile, JSON.stringify(sorted, null, "\t") + "\n");
		console.log(`parity: wrote ${Object.values(sorted).reduce((sum, list) => sum + list.length, 0)} known differences to ${path.basename(knownFile)}`);
	}
	if (options.lines) {
		fs.writeFileSync(options.lines, JSON.stringify(rows.map(row => [row.name, row.ran.lines, row.ran.errors])));
	}
	if (options.json) {
		fs.writeFileSync(options.json, JSON.stringify(rows.map(row => ({ name: row.name, status: row.status, errors: row.ran.errors, total: row.result?.total, same: row.result?.same, known: row.result?.known, unknown: row.result?.unknown, extra: row.result?.extra })), null, "\t"));
	}
	process.exitCode = failed ? 1 : 0;
}

if (isMain(import.meta.url)) main();
