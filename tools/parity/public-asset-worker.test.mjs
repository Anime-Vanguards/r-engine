// The public asset worker against a made-up asset delivery (its fetch replaced before it starts): no request leaves the machine.
//   node --test tools/parity/public-asset-worker.test.mjs
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import readline from "node:readline";
import test from "node:test";
import { fileURLToPath } from "node:url";

const WORKER = path.join(path.dirname(fileURLToPath(import.meta.url)), "public-asset-worker.mjs");

// The worker's replies to these asset ids, with `server` (the source of a function of the url and its count) for its fetch and
// its waits a thousand times shorter
async function replies(server, ids) {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "public-asset-worker-"));
	const stub = path.join(dir, "stub.mjs");
	fs.writeFileSync(stub, `const counts = new Map(), later = globalThis.setTimeout, now = Date.now; let passed = 0;
globalThis.setTimeout = (done, ms) => { passed += ms; return later(done, ms / 1000); }; Date.now = () => now() + passed;
const serve = ${server}; globalThis.fetch = async url => { const n = (counts.get(url) ?? 0) + 1; counts.set(url, n); return serve(String(url), n); };`);
	const worker = spawn(process.execPath, ["--import", `file:///${stub.replaceAll("\\", "/").replace(/^\//, "")}`, WORKER], { stdio: ["pipe", "pipe", "inherit"] });
	for (const id of ids) worker.stdin.write(`${JSON.stringify({ command: "asset", uri: `rbxassetid://${id}`, out: path.join(dir, String(id)) })}\n`);
	worker.stdin.end();
	const out = [];
	for await (const line of readline.createInterface({ input: worker.stdout })) out.push(JSON.parse(line));
	const files = ids.map(id => fs.existsSync(path.join(dir, String(id))) ? fs.readFileSync(path.join(dir, String(id)), "utf8") : null);
	fs.rmSync(dir, { recursive: true });
	return { out, files };
}

test("an asset refused as asked too often is asked for again until it comes", async () => {
	const server = `(url, n) => url.includes("assetdelivery") ? (n < 4 ? new Response("", { status: 429, headers: n === 1 ? { "retry-after": "5" } : {} }) : Response.json({ location: "https://files/" + url.split("/").at(-1) })) : (n < 2 ? new Response("", { status: 429 }) : new Response("font " + url.split("/").at(-1)))`;
	const { out, files } = await replies(server, [11, 12]);
	assert.deepEqual(out.map(reply => reply.error), [undefined, undefined]);
	assert.deepEqual(files, ["font 11", "font 12"]);
});

test("only an explicit missing asset becomes the provider's not-found warning", async () => {
	const server = 'url => Response.json({ errors: [{ code: url.endsWith("/31") ? 404 : 403, message: "Request asset was not found", customErrorCode: 14 }] })';
	const { out, files } = await replies(server, [31, 32]);
	assert.equal(out[0].error, "rbxassetid://31: Request asset was not found");
	assert.match(out[1].error, /asset delivery gave no location/);
	assert.deepEqual(files, [null, null]);
});

test("one refused for a whole minute is an error, and one that is not public is an error at once", async () => {
	const server = `(url, n) => url.endsWith("/21") ? new Response("", { status: 429 }) : n > 1 ? new Response("", { status: 500 }) : new Response("", { status: 403 })`;
	const { out, files } = await replies(server, [21, 22]);
	assert.match(out[0].error, /asset delivery answered 429/);
	assert.match(out[1].error, /not public \(asset delivery answered 403\)/);
	assert.deepEqual(files, [null, null]);
});
