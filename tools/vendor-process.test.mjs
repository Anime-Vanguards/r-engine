import assert from "node:assert/strict";
import childProcess from "node:child_process";
import { test } from "node:test";
import { applyPatchText, extract } from "./vendor-process.mjs";

// Keep the real spawnSync and its pipes. Shorten the deadline and stand in for the tool with a child
// that ignores SIGTERM, and exits by itself after a minute if the deadline stops working: long after
// it, so a busy PC never lets the child end first.
for (const [action, invoke] of [
	["tar extracting source.tar.gz", () => extract("cache/source.tar.gz", ".")],
	["git apply topic.patch", () => applyPatchText("patch\r\n", ".", "topic.patch")],
]) {
	test(`${action} stops a stalled child and names the input`, t => {
		const spawn = childProcess.spawnSync;
		const stub = t.mock.method(childProcess, "spawnSync", (_command, _args, options) => {
			assert.equal(options.timeout, 120_000);
			assert.equal(options.killSignal, "SIGKILL");
			const stall = "process.on('SIGTERM', () => {}); setTimeout(() => process.exit(17), 60_000)";
			return spawn(process.execPath, ["-e", stall], { ...options, timeout: 250 });
		});
		assert.throws(invoke, { message: `${action} timed out after 120 s` });
		assert.equal(stub.mock.callCount(), 1);
	});
}

test("a rejected patch keeps git's diagnostic", t => {
	t.mock.method(childProcess, "spawnSync", (_command, args, options) => {
		assert.deepEqual(args, ["-c", "core.autocrlf=false", "apply", "--whitespace=nowarn", "-"]);
		assert.equal(options.input, "patch\n");
		return { status: 1, stderr: "patch failed at line 7\n" };
	});
	assert.throws(() => applyPatchText("patch\r\n", ".", "topic.patch"), /git apply topic.patch exited 1: patch failed at line 7/);
});
