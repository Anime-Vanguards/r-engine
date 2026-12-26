// Installs of the executables the process tests run: r-engine, and on Windows node itself as the mock asset worker.
//
// Each executable is staged once and every install is a hard link to it. A virus scanner reads every new copy of an
// executable in full (Windows Defender: half a second to two seconds of CPU and of wall time for each copy of r-engine or node,
// many at once when the checks run side by side), and a hard link to a file it has read is no new file to it.
// tests/standalone.rs stages r-engine and node for all of its scripts and names the folder in R_ENGINE_TEST_STAGE; a script run
// alone stages its own, a link where the source is on the temporary folder's volume, else one copy. The checks also set
// R_ENGINE_SERVICE_LINK=1, so the services they start run from a link in their state dir instead of a copy of their own.
import { spawn } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { realPath } from "../tools/release/common.mjs";
import { removeTestFolder } from "../tools/release/smoke.mjs";

const WINDOWS = process.platform === "win32";

// `dest` as a hard link to `source`, else a copy: across volumes, or where this user may not link the file (node under
// Program Files: making a link needs write access to the file)
export function linkOrCopy(source, dest) {
	try {
		fs.linkSync(source, dest);
	} catch (error) {
		if (error.code !== "EXDEV" && error.code !== "EPERM" && error.code !== "EACCES") throw error;
		fs.copyFileSync(source, dest);
	}
}

let stageDir = null;
const staged = new Map();

// The staged file `name` of `source`: the one in R_ENGINE_TEST_STAGE, else this process's own
function stagedFile(name, source) {
	let file = staged.get(name);
	if (file) return file;
	file = process.env.R_ENGINE_TEST_STAGE && path.join(process.env.R_ENGINE_TEST_STAGE, name);
	if (!file || !fs.existsSync(file)) {
		stageDir ??= realPath(fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-test-stage-")));
		file = path.join(stageDir, name);
		linkOrCopy(source, file);
		if (!WINDOWS) fs.chmodSync(file, 0o755);
	}
	staged.set(name, file);
	return file;
}

// The r-engine under test (R_ENGINE_TEST_BINARY) installed at `dest`
export function installREngine(dest) {
	linkOrCopy(stagedFile(WINDOWS ? "r-engine.exe" : "r-engine", process.env.R_ENGINE_TEST_BINARY), dest);
	if (!WINDOWS) fs.chmodSync(dest, 0o755);
}

// This node installed at `dest` (Windows: an executable runs under its own name, so the worker is node itself)
export function installNode(dest) {
	linkOrCopy(stagedFile("node.exe", process.execPath), dest);
}

// Runs `executable` and resolves with its status and output; a command still running after `timeout` ms is ended and gives an error.
// The error has what the command had printed, and the longest this process went without its own turn of every 100 ms: near the limit,
// the whole machine stood still; near nothing, only the command did.
export function spawnAsync(executable, args, { cwd, env, timeout = 120_000 }) {
	return new Promise((resolve) => {
		const child = spawn(executable, args, { cwd, env, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
		let stdout = "";
		let stderr = "";
		let timedOut = false;
		let turn = performance.now(), longestGap = 0;
		const turns = setInterval(() => {
			longestGap = Math.max(longestGap, performance.now() - turn);
			turn = performance.now();
		}, 100);
		// (Node handles a limit that ran out before the exits that came in the meantime: after another check kept this process busy
		// for long, a command that ended in time would count as too slow. By the setImmediate those exits are in.)
		const timer = setTimeout(() => setImmediate(() => {
			if (child.exitCode !== null || child.signalCode !== null) return;
			timedOut = true;
			child.kill();
		}), timeout);
		child.stdout.setEncoding("utf8");
		child.stderr.setEncoding("utf8");
		child.stdout.on("data", (chunk) => { stdout += chunk; });
		child.stderr.on("data", (chunk) => { stderr += chunk; });
		child.once("error", (error) => {
			clearTimeout(timer);
			clearInterval(turns);
			resolve({ status: null, stdout, stderr, error });
		});
		child.once("close", (status) => {
			clearTimeout(timer);
			clearInterval(turns);
			const error = timedOut ? new Error(`command timed out after ${timeout} ms: ${args.join(" ")}\n(this process waited ${Math.round(longestGap)} ms at most for a turn due every 100 ms; the command had printed: ${JSON.stringify(stdout)}, ${JSON.stringify(stderr)})`) : null;
			resolve({ status, stdout, stderr, error });
		});
	});
}

// Removes this process's own stage, if it made one (the caller's `after`)
export async function removeStage() {
	if (stageDir) await removeTestFolder(stageDir);
	stageDir = null;
	staged.clear();
}
