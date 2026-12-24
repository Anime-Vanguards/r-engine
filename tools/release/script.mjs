import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

// The real path of a file, links resolved by the OS. Rust's canonicalize gives Windows paths a `\\?\` verbatim prefix, and
// Node 22.23.4 (the CI runner's) fails on that spelling with EISDIR, `lstat 'C:'`, as it does on a verbatim drive root.
// A file URL carries no prefix, so the path goes through one first.
export function realPath(file) {
	return fs.realpathSync.native(pathToFileURL(file));
}

// Whether the module at `moduleUrl` (import.meta.url) was started as the script, rather than imported by a test.
// The two are compared by real path: started through a linked folder (a symlink, or a junction on Windows), Node names
// the module by its real path and `process.argv[1]` by the linked one, so comparing the spellings never matches.
export function isMain(moduleUrl) {
	if (!process.argv[1]) return false;
	const script = path.resolve(process.argv[1]);
	try {
		return realPath(fileURLToPath(moduleUrl)) === realPath(script);
	} catch {
		// a path that does not exist has no real path to resolve, so only the plain spellings can match
		return moduleUrl === pathToFileURL(script).href;
	}
}
