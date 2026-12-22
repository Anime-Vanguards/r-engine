// Only local work on a single archive or patch. The builds and tests after a bump can take much longer.
import childProcess from "node:child_process";
import fs from "node:fs";
import path from "node:path";

// Windows' own bsdtar: Git Bash puts GNU tar first on PATH, which reads "C:\..." as a remote host
const TAR = process.platform === "win32" && fs.existsSync(path.join(process.env.SystemRoot || "C:\\Windows", "System32", "tar.exe"))
	? path.join(process.env.SystemRoot || "C:\\Windows", "System32", "tar.exe") : "tar";

const TIMEOUT = 120_000;

function run(action, command, args, options) {
	// spawnSync waits for the child to exit even after the timeout. A stuck child can ignore SIGTERM.
	const result = childProcess.spawnSync(command, args, { ...options, windowsHide: true, timeout: TIMEOUT, killSignal: "SIGKILL" });
	if (result.error?.code === "ETIMEDOUT")
		throw new Error(`${action} timed out after ${TIMEOUT / 1000} s`);
	if (result.error) throw new Error(`${action}: ${result.error.message}`);
	if (result.status !== 0) {
		const reason = result.signal ? `killed by ${result.signal}` : `exited ${result.status}`;
		throw new Error(`${action} ${reason}${result.stderr?.trim() ? ": " + result.stderr.trim() : ""}`);
	}
}

export function extract(archive, cwd, { strip = true, files = [] } = {}) {
	const args = ["-xzf", archive, ...(strip ? ["--strip-components=1"] : []), "-C", cwd, ...files];
	run(`tar extracting ${path.basename(archive)}`, TAR, args, { cwd, stdio: ["ignore", "inherit", "inherit"] });
}

export function applyPatchText(text, cwd, name) {
	// With core.autocrlf=true (Git for Windows' default) git apply rewrites the archive's LF files to CRLF.
	run(`git apply ${name}`, "git", ["-c", "core.autocrlf=false", "apply", "--whitespace=nowarn", "-"], {
		cwd, input: text.replaceAll("\r\n", "\n"), encoding: "utf8",
	});
}
