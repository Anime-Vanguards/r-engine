// An asset worker for parity runs (docs/engine.md "External asset worker protocol"): it downloads an asset by Roblox asset
// delivery's public route alone, the request r-interface's assets make first (its docs/assets.md), with no API key, cookie or
// broker of any kind. An asset that route refuses (401 or 403: not public) is an error, which the run reports. run.mjs starts it
// for r-engine when R_ENGINE_ASSET_WORKER is not set, so cloud font families measure with their own faces (src/text_measure_cloud.rs).
// Asset delivery answers 429 to a burst of requests (about twenty fonts on an empty cache): the worker then waits as long as it
// asks, or a doubling time, and asks again, for up to a minute, inside the 90 s r-engine waits for a reply.
//
//   node tools/parity/public-asset-worker.mjs [--offline]
//
// Requests and replies are one JSON object a line: {"command": "asset", "uri": "rbxassetid://<id>[?version=<v>]", "out": "<file>"}
// gets {"file": "<file>"} or {"error": "<text>"}; {"command": "catalog", ...} gets {"bundles": []}.

import fs from "node:fs";
import path from "node:path";
import readline from "node:readline";
import zlib from "node:zlib";

const OFFLINE = process.argv.includes("--offline");
const DELIVERY = "https://assetdelivery.roblox.com/v1/assetId/";
const PATIENCE_MS = 60_000;

// `url`'s answer, asked for again while the server says it is asked too often
async function polite(url, options) {
	const until = Date.now() + PATIENCE_MS;
	for (let pause = 2_000; ; pause *= 2) {
		const answer = await fetch(url, options);
		if (answer.status !== 429) return answer;
		const asked = Number(answer.headers.get("retry-after")) * 1000;
		const wait = asked > 0 ? asked : pause;
		if (Date.now() + wait > until) return answer;
		await new Promise(done => setTimeout(done, wait));
	}
}

// The asset's bytes by the public route: its location from asset delivery, then the file from there
async function download(uri) {
	const match = /^rbxassetid:\/\/(\d+)(?:\?version=(\d+))?$/.exec(uri);
	if (!match) throw new Error(`${uri}: not an asset id this worker reads`);
	const [, id, version] = match;
	const answer = await polite(DELIVERY + id + (version ? `?version=${version}` : ""), { redirect: "follow" });
	if (answer.status === 401 || answer.status === 403) throw new Error(`${uri}: not public (asset delivery answered ${answer.status})`);
	if (!answer.ok) throw new Error(`${uri}: asset delivery answered ${answer.status}`);
	const located = await answer.json();
	if (!located.location && Array.isArray(located.errors) && located.errors.length === 1
		&& located.errors[0]?.code === 404 && located.errors[0].message === "Request asset was not found") {
		throw new Error(`${uri}: Request asset was not found`);
	}
	if (!located.location) throw new Error(`${uri}: asset delivery gave no location (${JSON.stringify(located.errors ?? located)})`);
	const file = await polite(located.location);
	if (!file.ok) throw new Error(`${uri}: its file's server answered ${file.status}`);
	const bytes = Buffer.from(await file.arrayBuffer());
	// (a gzip body the server did not mark as encoded)
	return bytes[0] === 0x1f && bytes[1] === 0x8b ? zlib.gunzipSync(bytes) : bytes;
}

async function answer(request) {
	if (request.command === "catalog") return { bundles: [] };
	if (request.command !== "asset") return { error: `unknown command ${request.command}` };
	if (OFFLINE) return { error: `${request.uri}: offline` };
	const bytes = await download(request.uri);
	fs.mkdirSync(path.dirname(request.out), { recursive: true });
	const part = `${request.out}.part-${process.pid}`;
	fs.writeFileSync(part, bytes);
	fs.renameSync(part, request.out);
	return { file: request.out };
}

const lines = readline.createInterface({ input: process.stdin });
let queue = Promise.resolve();
lines.on("line", line => {
	if (!line.trim()) return;
	queue = queue.then(async () => {
		let reply;
		try {
			reply = await answer(JSON.parse(line));
		} catch (error) {
			reply = { error: String(error?.message ?? error) };
		}
		process.stdout.write(JSON.stringify(reply) + "\n");
	});
});
