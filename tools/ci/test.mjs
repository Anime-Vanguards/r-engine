// Tests of the CI tools (the test runner, its entry and the compile cache) and of what the workflow must keep:
// node --test tools/ci/test.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { command } from "../release/common.mjs";
import { BASE_KEY_INPUTS, cacheKey, download, parseEnvironment, sccachePin, stop } from "./compile-cache.mjs";
import { OWN_JOBS, RUN_MS, jobOf, parseTestList, partition, readWeights, run, shares } from "./test-runner.mjs";

const WORKFLOW = fs.readFileSync(new URL("../../.github/workflows/ci.yml", import.meta.url), "utf8");
const RELEASE_WORKFLOW = fs.readFileSync(new URL("../../.github/workflows/release.yml", import.meta.url), "utf8");

// Where cargo runs planted's binary (the r-engine-test-planted package's folder), and the package name it sets there
const cwd = path.resolve("tests/planted");
const env = { CARGO_PKG_NAME: "r-engine-test-planted" };
const planted = path.resolve("target/release/deps/planted-0123abcd.exe");
// Standalone's binary belongs to the engine's package, which cargo runs in the repository's root
const standalone = path.resolve("target/release/deps/standalone-0123abcd.exe");
const engineEnv = { CARGO_PKG_NAME: "r-engine" };
// A folder that is also named planted, but belongs to another package
const otherPackage = path.resolve("tools/planted");

// A fake spawn that answers every call with `result` and records the arguments it was called with
function fakeSpawn(result) {
	const calls = [];
	const spawn = (file, args) => {
		calls.push(args);
		return result;
	};
	return { calls, spawn };
}

test("the slices of the live list hold every test exactly once, for new and similar names too", () => {
	const names = parseTestList("a::first: test\r\na::first_extended: test\r\nz: test\r\nnew_test: test\r\n");
	for (const count of [1, 2, 3, 4, 7]) {
		const slices = Array.from({ length: count }, (_, index) => partition(names, index, count));
		assert.deepEqual(slices.flat().sort(), names);
		assert.equal(new Set(slices.flat()).size, names.length);
	}
});

test("the slow tests are dealt out longest first, each to the shard with the least time so far", () => {
	const names = parseTestList(["s1", "s2", "s3", "s4", "f1", "f2"].map(name => `${name}: test`).join("\n"));
	const weights = new Map([["s1", 100000], ["s2", 60000], ["s3", 50000], ["s4", 40000]]);
	const [first, second] = shares(names, weights, 2);
	// 100 alone; 60 + 50 beside it; 40 to the first (100 < 110); the two fast ones to the second (110 + 2 x RUN_MS < 140)
	assert.deepEqual(first.names, ["s1", "s4"]);
	assert.deepEqual(second.names, ["f1", "f2", "s2", "s3"]);
	assert.equal(second.ms, 110000 + 2 * RUN_MS);
	// a time for a test that is gone changes nothing, and every listed test is in exactly one slice
	const withGone = new Map([...weights, ["gone", 500000]]);
	assert.deepEqual(shares(names, withGone, 2), shares(names, weights, 2));
	for (const count of [1, 3, 5, 9]) assert.deepEqual(shares(names, weights, count).flatMap(share => share.names).sort(), names);
});

test("the measured times are read per binary as milliseconds, and a time that is not a number of seconds fails", () => {
	const weights = readWeights();
	assert.deepEqual(Object.keys(weights).sort(), Object.keys(OWN_JOBS).sort());
	assert.ok(weights.planted.size >= 10 && weights.standalone.size >= 2, "the slow tests have times");
	for (const table of Object.values(weights)) for (const ms of table.values()) assert.ok(Number.isInteger(ms) && ms >= 0);
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-ci-weights-"));
	try {
		const bad = path.join(dir, "weights.json");
		fs.writeFileSync(bad, JSON.stringify({ planted: { "a::b": "slow" } }));
		assert.throws(() => readWeights(bad), /planted a::b/);
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a list that is empty, repeats a name or does not read as libtest's fails, and so does a bad shard", () => {
	for (const text of ["", "a: test\na: test", "a: test\nunknown", "--skip: test"]) assert.throws(() => parseTestList(text));
	for (const [index, count] of [[-1, 3], [3, 3], [0, 0], [0.5, 3], [0, NaN]]) assert.throws(() => partition([], index, count));
});

test("core skips only the two test binaries with jobs of their own and passes everything else through", () => {
	assert.equal(jobOf(planted, "r-engine-test-planted"), "planted");
	assert.equal(jobOf(standalone, "r-engine"), "standalone");
	// the same target in another package, each other's package, no package name, and other targets of the two packages
	assert.equal(jobOf(planted, "another-package"), "core");
	assert.equal(jobOf(planted, "r-engine-profile-view"), "core");
	assert.equal(jobOf(planted, "r-engine"), "core");
	assert.equal(jobOf(standalone, "r-engine-test-planted"), "core");
	assert.equal(jobOf(planted, undefined), "core");
	assert.equal(jobOf(standalone, undefined), "core");
	assert.equal(jobOf(path.resolve("target/release/deps/engine-0123abcd.exe"), "r-engine-test-planted"), "core");
	assert.equal(jobOf(path.resolve("target/release/deps/standalone_more-0123abcd.exe"), "r-engine"), "core");

	for (const [binary, packageEnv] of [[planted, env], [standalone, engineEnv]]) {
		const skipped = fakeSpawn({ status: 23 });
		assert.equal(run(["core", binary], { cwd, env: packageEnv, spawn: skipped.spawn, log() {} }), 0);
		assert.deepEqual(skipped.calls, []);
	}
});

test("building the engine alone enables the same default features on its crates as building the workspace", () => {
	const { packages, workspace_default_members } = workspace();
	const root = packages.find(p => p.name === "r-engine");
	const members = new Set(workspace_default_members);
	for (const crate of packages) {
		if (!members.has(crate.id) || !crate.features.default || !root.dependencies.some(d => d.name === crate.name && d.kind === null)) continue;
		assert.ok(root.features.default.includes(crate.name + "/default"), crate.name);
		// Avoid pulling in an extra feature in a package build, including when a member changes its defaults.
		for (const feature of crate.features.default) assert.ok(root.features.default.includes(feature), crate.name + "/" + feature);
	}
});

test("the library part runs directly and only the integration part uses the core runner", () => {
	const job = jobText("test");
	const args = /part: library tests\r?\n +args: (.+)\r?$/m.exec(job)?.[1];
	assert.equal(args, "-p 'r-engine-tests-*' -p r-engine-test-mode -p r-engine-luau -p r-engine-profile-view --lib");
	const selected = [], enabled = [];
	for (const { name, targets } of workspace().packages) {
		if (name.startsWith("r-engine-tests-") || name === "r-engine-test-mode" || name === "r-engine-luau" || name === "r-engine-profile-view") selected.push(name);
		if (targets.some(t => t.kind.includes("lib") && t.test)) enabled.push(name);
	}
	assert.deepEqual(selected.sort(), enabled.sort(), "select each library with tests and no empty test executables");
	assert.match(job, /part: integration tests and binaries\r?\n +args: >-\r?\n +--bins --test '\*'\r?\n +--config ".*runner=\['node','\$entry','core'\]"/);
	assert.match(job, /^ +cargo test --release --locked --no-fail-fast \$\{\{ matrix\.args \}\}\r?$/m);
});

test("the workflow has jobs for both test binaries that core skips", () => {
	const modes = [...WORKFLOW.matchAll(/runner=\['node','\$entry','(\w+)'/g)].map(match => match[1]);
	assert.deepEqual(modes.sort(), ["core", ...Object.keys(OWN_JOBS)].sort());
});

test("planted and standalone run as single jobs without leftover shard matrix conditions", () => {
	const plantedJob = WORKFLOW.split(/^  planted:\r?\n/m)[1].split(/^  standalone:\r?\n/m)[0];
	const standaloneJob = WORKFLOW.split(/^  standalone:\r?\n/m)[1];
	for (const [mode, job] of [["planted", plantedJob], ["standalone", standaloneJob]]) {
		assert.doesNotMatch(job, /^\s+matrix:/m, `${mode} runs in one job`);
		assert.doesNotMatch(job, /strategy\.job-(?:index|total)/, `${mode} has no matrix-only strategy expressions`);
		assert.ok(job.includes(`runner=['node','$entry','${mode}','0','1']`), `${mode} runs shard 0 of 1`);
	}
});

let metadata;
function workspace() {
	return metadata ??= JSON.parse(command("cargo", ["metadata", "--no-deps", "--format-version", "1", "--locked"]));
}

// The split libraries share src/, so a directory does not identify a file's crate. List the files with examples
// alongside their owners and fail closed on a new one. The four examples displayed on individual items are tested
// from lib.rs, where all the crates are available.
const exampleOwners = new Map([
	["crates/r-engine-luau/src/lib.rs", "r-engine-luau"],
	["src/lib.rs", "r-engine"],
	["src/styles/in_engine.rs", "r-engine-engine"],
	["src/styles/mod.rs", "r-engine-gui"],
]);

// Read Rust comments and literals as whole tokens. In particular a /* inside a string does not
// start a comment, and a */ inside a nested comment does not end the surrounding documentation.
function* rustTokens(source) {
	const tokens = /\/\/[^\n]*|\/\*|\b[bc]?r(#*)"[\s\S]*?"\1|"(?:\\[\s\S]|[^"\\])*"|'(?:\\.|[^'\\])'|(?:r#)?\w+|\S/g;
	const delimiters = /\/\*|\*\//g;
	let match;
	while ((match = tokens.exec(source))) {
		let text = match[0];
		if (text === "/*") {
			delimiters.lastIndex = tokens.lastIndex;
			let depth = 1;
			while (depth) {
				const next = delimiters.exec(source);
				assert.ok(next, "unclosed Rust block comment");
				depth += next[0] === "/*" ? 1 : -1;
			}
			tokens.lastIndex = delimiters.lastIndex;
			text = source.slice(match.index, tokens.lastIndex);
			if (!/^\/\*(?:!|\*(?![*/]))/.test(text)) continue;
		}
		if (text.startsWith("//") && !/^\/\/(?:!|\/(?!\/))/.test(text)) continue;
		yield text;
	}
}

function docString(token) {
	if (/^r#*"/.test(token)) return token.slice(token.indexOf('"') + 1, token.lastIndexOf('"'));
	if (!token.startsWith('"')) return null;
	return token.slice(1, -1).replace(/\\(?:\n\s*|x([\da-f]{2})|u\{([\da-f_]+)\}|.)/gi, (escape, hex, unicode) => {
		if (hex || unicode) return String.fromCodePoint(parseInt((hex || unicode).replaceAll("_", ""), 16));
		return escape[1] === "\n" ? "" : ({ n: "\n", r: "\r", t: "\t" })[escape[1]] ?? escape[1];
	});
}

function hasExample(source) {
	let startsBlock = true;
	function markdown(text) {
		for (const raw of text.split("\n")) {
			let line = raw;
			let container = false;
			// Strip CommonMark blockquote and list item prefixes (each marker consumes one space).
			for (;;) {
				const stripped = line.replace(/^ {0,3}(?:> ?|(?:[-+*]|\d{1,9}[.)]) )/, "");
				if (stripped === line) break;
				line = stripped;
				container = true;
			}
			// Count indentation conservatively before rustdoc removes any common left margin.
			if (/~~~|```/.test(line) || ((startsBlock || container) && /^(?: {4}| *\t)/.test(line) && line.trim())) return true;
			const trimmed = line.trim();
			// Blank lines, ATX/Setext headings, and thematic breaks can precede an indented code block directly.
			startsBlock = !trimmed
				|| /^ {0,3}#{1,6}(?:[ \t]|$)/.test(line)
				|| /^ {0,3}(?:=+|-+)[ \t]*$/.test(line)
				|| /^ {0,3}(?:(?:-[ \t]*){3,}|(?:\*[ \t]*){3,}|(?:_[ \t]*){3,})$/.test(line);
		}
		return false;
	}
	const tokens = rustTokens(source.replaceAll("\r\n", "\n"));
	let previous;
	for (const token of tokens) {
		if (token.startsWith("//")) {
			if (markdown(token.slice(3))) return true;
		} else if (token.startsWith("/*")) {
			if (markdown(token.slice(3, -2).replace(/^[ \t]*\*(?!\/)/gm, ""))) return true;
		} else if ((token === "doc" || token === "r#doc") && ["[", ",", "("].includes(previous)) {
			// Includes cfg_attr(..., doc = ...). Only a complete string literal is safe to inspect.
			if (tokens.next().value === "=") {
				const text = docString(tokens.next().value ?? "");
				if (text === null || !["]", ",", ")"].includes(tokens.next().value) || markdown(text)) return true;
			}
		} else {
			startsBlock = true;
		}
		previous = token;
	}
	return false;
}

function docArgs() {
	const selected = /^ +run: cargo test --release --locked --doc (.+)$/m.exec(jobText("test"))?.[1];
	assert.ok(selected);
	return selected.trim().split(/\s+/);
}

test("the doctest selection keeps every external dependency and its resolved features", t => {
	const local = new Set(workspace().packages.map(pkg => pkg.name));
	function features(args) {
		const tree = command("cargo", ["tree", "--locked", "--prefix", "none", "--format", "{p}|{f}", ...args]);
		const rows = tree.trim().split(/\r?\n/).map(line => line.replace(/ \(\*\)$/, ""));
		return [...new Set(rows.filter(row => row.includes("|") && !local.has(row.split(" ")[0])))].sort();
	}
	const expected = features([]);
	assert.ok(expected.length > 0);
	assert.deepEqual(features(docArgs()), expected);
	t.diagnostic(`Matched ${expected.length} external package and feature combinations`);
});

test("every documented example belongs to a library whose doctests CI runs", t => {
	const enabled = workspace().packages.filter(p => p.targets.some(t => t.doctest)).map(p => p.name).sort();
	assert.deepEqual(docArgs(), enabled.flatMap(name => ["-p", name]));
	// The profile viewer also enables dependency features that the examples share with the workspace build.
	assert.deepEqual([...new Set(exampleOwners.values()), "r-engine-profile-view"].sort(), enabled);
	const libraries = workspace().packages.filter(p => workspace().workspace_default_members.includes(p.id) && p.targets.some(target => target.kind.includes("lib")));
	t.diagnostic(`Running doctests for ${enabled.length} of ${libraries.length} default libraries`);

	const root = fileURLToPath(new URL("../../", import.meta.url));
	const lib = fs.readFileSync(path.join(root, "src/lib.rs"), "utf8");
	const found = [];
	function scan(dir) {
		for (const entry of fs.readdirSync(path.join(root, dir), { withFileTypes: true })) {
			const file = dir + "/" + entry.name;
			if (entry.isDirectory() && ![".cache", "target"].includes(entry.name)) scan(file);
			if (!entry.isFile() || !file.endsWith(".rs")) continue;
			const source = fs.readFileSync(path.join(root, file), "utf8").replace(
				/#!?\[cfg_attr\(not\(doctest\), doc = include_str!\("((?:\.\.\/)+docs\/examples\/[^"]+)"\)\)\]/g,
				(attr, include) => {
					const relative = path.relative(path.join(root, "src"), path.resolve(root, path.dirname(file), include)).replaceAll("\\", "/");
					return lib.includes(`#![cfg_attr(doctest, doc = include_str!("${relative}"))]`) ? "" : attr;
				},
			);
			if (hasExample(source)) found.push(file);
		}
	}
	const dirs = new Set(["src"]);
	for (const pkg of workspace().packages) {
		const dir = path.relative(root, path.dirname(pkg.manifest_path));
		if (dir) dirs.add(dir.replaceAll("\\", "/"));
	}
	for (const dir of dirs) scan(dir);
	assert.deepEqual(found.sort(), [...exampleOwners.keys()].sort(), "enable doctests for the owning crate and include it in the CI doctest step");
});

test("the doctest guard rejects fenced and indented examples and unevaluated doc expressions", () => {
	for (const example of [
		"/// ```rust", "  //! ~~~ignore", "/** ```rust\n1\n``` */", "/*! ~~~rust\n1\n~~~ */",
		"/** prose /* nested /* again */ */\n * ```rust\n * 1\n * ```\n */",
		"/// prose\n///\n///     let x = 1;", "//!\tlet x = 1;", "/*! prose\n *\n *     1\n */",
		"/// # Example\n///     assert!(true);", "/// >     assert!(true);", "/// -     assert!(true);",
		"/// Example\n/// ===\n///     assert!(true);",
		'#[doc = "prose\n\n```rust\n1\n```"]', '#![doc = "prose\\n\\n    1"]', '#[doc = r##"prose\n\n~~~rust\n1\n~~~"##]',
		'#[doc = include_str!("example.md")]', '#![doc=include_str! ("example.md")]', '#[doc = concat!(include_str!("x.md"))]',
		'#[doc = "prose".trim()]', '#[doc = EXAMPLE]', '#[cfg_attr(feature = "x", doc = my_docs!())]',
	]) assert.ok(hasExample(example), example);
	for (const prose of [
		"/// A reference to `code`.", "//! prose\n//!    continuation", "/** Plain /* nested */ prose. */",
		'#[doc = "prose\\nmore prose"]', '#![doc = r#"some "quoted" prose"#]', 'let s = r#"/// ```"#;', "/* /** ~~~ */ */",
	]) assert.ok(!hasExample(prose), prose);
});

test("building one library crate skips r-engine-deps and crates that can build alongside it", () => {
	const packages = new Map(workspace().packages.map(pkg => [pkg.name, pkg]));
	function excludes(start, forbidden, { allTargets = false } = {}) {
		assert.ok(packages.has(start), `missing workspace crate ${start}`);
		// Iterating a Map visits the paths we add as we go. Cargo gives the package's name even for a
		// renamed dependency. Include optional and target-specific edges so the check covers every build.
		const paths = new Map([[start, start]]);
		for (const [name, route] of paths) {
			for (const dep of packages.get(name).dependencies) {
				// --all-targets builds the selected package's dev dependencies. Its dependencies' tests stay out.
				if (dep.kind === "dev" && !(allTargets && name === start)) continue;
				if (paths.has(dep.name)) continue;
				const next = `${route} -> ${dep.name}`;
				assert.ok(!forbidden.includes(dep.name), `unexpected build dependency: ${next}`);
				// --no-deps still names external crates on each workspace edge.
				if (packages.has(dep.name)) paths.set(dep.name, next);
			}
		}
	}
	function independent(...names) {
		const group = names.map(name => `r-engine-${name}`);
		for (const start of group) excludes(start, group);
	}

	// The root warms all outside dependencies together. Checking one of its library crates should build only what it uses.
	const root = packages.get("r-engine");
	assert.ok(root.dependencies.some(dep => dep.kind === null && dep.name === "r-engine-deps" && !dep.optional), "missing dependency warm-up at the root");
	for (const { name, kind } of root.dependencies) {
		if (kind === null && packages.has(name) && name !== "r-engine-deps") excludes(name, ["r-engine-deps"]);
	}

	// A focused check of these crates, including their tests, shouldn't build the VM or warm the full library.
	const vm = ["r-engine-vm", "r-engine-deps", "lune-roblox", "r-engine-luau", "luau0-src"];
	const plan = JSON.parse(fs.readFileSync(new URL("../../split.json", import.meta.url), "utf8"));
	assert.equal(plan.package, root.name);
	assert.deepEqual(plan.standaloneChecks, ["r-engine-support", "r-engine-base", "r-engine-io", "r-engine-project", "r-engine-run-api", "r-engine-solver", "r-engine-profiler"]);
	for (const name of [...plan.standaloneChecks, "r-engine-test-mode", "r-engine-test-solver", "r-engine-tests-in-world"]) excludes(name, vm, { allTargets: true });
	assert.deepEqual(packages.get("r-engine-support").dependencies, [], "support uses only the standard library");

	// No subsystem may pull a sibling into its build, even through a shared dependency.
	independent("physics", "script", "world", "anim", "assets", "gui", "sound", "services", "guiserv", "lualib", "motion", "record", "sync", "top");
	independent("base", "io", "solver", "profiler");
	independent("vm", "io", "solver", "profiler");
	independent("vm", "project");
	excludes("r-engine-tests-in-rest", ["r-engine", "r-engine-engine", "r-engine-deps", "r-engine-test-help", "lune-roblox"], { allTargets: true });
	excludes("r-engine-test-base", ["r-engine", "r-engine-engine", "r-engine-deps", "lune-roblox"], { allTargets: true });
	independent("luacore", "kinds");
	independent("script", "physics");
	independent("script", "world");
	independent("sound", "anim", "gui", "top");
	independent("lualib", "guiserv");
	independent("sound", "script");
	for (const name of ["lualib", "motion", "sync"]) independent("record", name);
	const direct = name => packages.get("r-engine-" + name).dependencies.filter(dep => dep.kind !== "dev" && packages.has(dep.name)).map(dep => dep.name);
	for (const name of ["base", "io"]) assert.deepEqual(direct(name), ["r-engine-support"]);
	assert.deepEqual(direct("vm").sort(), ["r-engine-base", "r-engine-luau"]);
	assert.deepEqual(direct("project").sort(), ["r-engine-base", "r-engine-io"]);
	assert.deepEqual(direct("run-api"), ["r-engine-project"]);
	for (const name of ["project", "solver", "physics"]) assert.ok(!direct("gui").includes("r-engine-" + name), name);
	for (const name of ["physics", "world", "services", "guiserv", "lualib", "motion", "sync", "record"]) independent("top", name);
});

test("outside libraries cannot pull Luau into data, IO or project builds", () => {
	// Unlike metadata --no-deps, tree follows external packages too. Include build scripts, tests,
	// optional dependencies and all platforms, even on a runner that builds just one target.
	const selected = ["base", "io", "project", "run-api"].flatMap(name => ["-p", "r-engine-" + name]);
	const tree = command("cargo", ["tree", "--locked", "--target", "all", "--all-features", ...selected,
		"--edges", "normal,build,dev", "--prefix", "none", "--format", "{p} {f}"]);
	assert.doesNotMatch(tree, /^(?:r-engine-luau|luau0-src|lune-roblox|r-engine-vm) /m);
	assert.match(tree, /^num-traits .*\bi128\b/m);
	const base = command("cargo", ["tree", "--locked", "-p", "r-engine-base", "--prefix", "none", "--format", "{p} {f}"]);
	assert.match(base, /^num-traits \S+ default,i128,std$/m);
});

test("the production library stays within its direct dependency and build depth budgets", () => {
	const plan = JSON.parse(fs.readFileSync(new URL("../../split.json", import.meta.url), "utf8"));
	const members = new Map(workspace().packages.map(pkg => [pkg.name, pkg]));
	// Include optional and target-specific edges. Starting at the public package keeps test-help out of both budgets.
	const depths = new Map();
	let edges = 0;
	function depth(name) {
		if (depths.has(name)) return depths.get(name);
		const deps = new Set(members.get(name).dependencies.filter(dep => dep.kind !== "dev" && members.has(dep.name)).map(dep => dep.name));
		edges += deps.size;
		const length = 1 + Math.max(0, ...Array.from(deps, depth));
		depths.set(name, length);
		return length;
	}
	const longest = depth(plan.package);
	for (const name of ["base", "io", "vm", "project", "solver", "profiler"]) {
		const length = depths.get("r-engine-" + name);
		assert.ok(length <= plan.maxFoundationDepth, name + " depth " + length + " exceeds " + plan.maxFoundationDepth);
	}
	assert.ok(!depths.has("r-engine-test-help"));
	assert.ok(plan.maxDirectEdges <= 85);
	assert.ok(plan.maxDepth <= 7);
	assert.ok(edges <= plan.maxDirectEdges, edges + " direct internal dependencies exceed " + plan.maxDirectEdges);
	assert.ok(longest <= plan.maxDepth, longest + " packages on the longest production path exceed " + plan.maxDepth);
});

test("the focused Base and Solver cases run only when selected", () => {
	const { packages, workspace_default_members } = workspace();
	// The integration job selects every test of the default members.
	for (const name of ["base", "solver"]) {
		const suite = packages.find(pkg => pkg.name === `r-engine-test-${name}`);
		assert.ok(suite, `missing standalone ${name} tests`);
		assert.ok(!workspace_default_members.includes(suite.id));
		assert.deepEqual(suite.targets.map(target => [target.name, target.kind, target.test]), [[name, ["test"], false]]);
		assert.ok(suite.dependencies.every(dep => dep.kind === "dev"));
		assert.ok(WORKFLOW.includes(`cargo check --release --locked -p ${suite.name} --test ${name}`));
	}
});

test("the standalone animation math tests need only glam, including build and dev dependencies", () => {
	const animation = workspace().packages.find(pkg => pkg.name === "r-engine-test-animation");
	assert.ok(animation, "missing standalone animation tests");
	assert.deepEqual(new Set(animation.dependencies.map(dep => dep.name)), new Set(["glam"]));
});

// The runner knows a test binary by its package and its file's name, and cargo names the file after the target alone.
// A binary, example or bench of the same package with the same name would read as the same: core would skip its tests,
// and the job of its own, which asks cargo for the test target, would never run them.
test("each test binary with a job of its own is a test target, and the only target of that name in its package", () => {
	const { packages } = workspace();
	for (const { packageName, target } of Object.values(OWN_JOBS)) {
		const targets = packages.find(candidate => candidate.name === packageName)?.targets ?? [];
		// in a file's name cargo writes a hyphen of the target's name as an underscore
		const kinds = targets.filter(candidate => candidate.name.replaceAll("-", "_") === target).map(candidate => candidate.kind);
		assert.deepEqual(kinds, [["test"]], `the targets of ${packageName} named ${target}`);
	}
});

// A test binary named planted that is not r-engine-test-planted's: core runs it and returns its exit code, a shard rejects it
function checkRunsInCoreOnly(packageEnv) {
	const passedThrough = fakeSpawn({ status: 23 });
	const options = { cwd: otherPackage, env: packageEnv, spawn: passedThrough.spawn };
	assert.equal(run(["core", planted, "--list", "--format", "terse"], options), 23);
	assert.deepEqual(passedThrough.calls, [["--list", "--format", "terse"]]);
	assert.throws(() => run(["planted", "0", "3", planted], options), /different test target/);
	assert.equal(passedThrough.calls.length, 1);
}

test("core runs the planted binary of another package in a folder also named planted, and a shard rejects it", () => {
	checkRunsInCoreOnly({ CARGO_PKG_NAME: "another-package" });
});

test("core runs the planted binary when cargo gives no package name, and a shard rejects it", () => {
	checkRunsInCoreOnly({});
});

test("a standalone shard runs its slice by exact name on libtest's threads and rejects any other test binary", () => {
	const calls = [];
	const spawn = (file, args) => {
		calls.push(args);
		return calls.length === 1 ? { status: 0, stdout: "slow: test\nquick: test\nquicker: test\n" } : { status: 23 };
	};
	const options = { cwd: path.resolve("."), env: engineEnv, spawn, log() {}, weights: { planted: new Map(), standalone: new Map([["slow", 120000]]) } };
	assert.equal(run(["standalone", "1", "2", standalone], options), 23);
	assert.deepEqual(calls, [["--list", "--format", "terse"], ["--exact", "quick", "quicker"]]);
	// planted's binary, a standalone target of another package or of no known package, and standalone's binary in a planted shard
	assert.throws(() => run(["standalone", "0", "2", planted], { ...options, env }), /different test target/);
	assert.throws(() => run(["standalone", "0", "2", standalone], { ...options, env: { CARGO_PKG_NAME: "another-package" } }), /different test target/);
	assert.throws(() => run(["standalone", "0", "2", standalone], { ...options, env: {} }), /different test target/);
	assert.throws(() => run(["planted", "0", "3", standalone], options), /different test target/);
	assert.throws(() => run(["standalone", "2", "2", standalone], options), /shard index/);
	assert.equal(calls.length, 2);
});

test("a planted shard lists the binary, runs its slice by exact name on libtest's threads and exits with the tests' code", () => {
	const calls = [];
	const spawn = (file, args, options) => {
		calls.push(args);
		assert.equal(file, planted);
		assert.equal(options.cwd, cwd);
		if (calls.length === 1) return { status: 0, stdout: "a: test\na_extra: test\nb: test\nc: test\n" };
		return { status: 17 };
	};
	assert.equal(run(["planted", "0", "3", planted], { cwd, env, spawn, log() {} }), 17);
	assert.deepEqual(calls, [["--list", "--format", "terse"], ["--exact", "a", "c"]]);
});

test("a failed listing, a signal, a launch error or a bad argument cannot turn a shard green", () => {
	const argv = ["planted", "0", "3", planted];
	assert.equal(run(argv, { cwd, env, spawn: () => ({ status: 7 }) }), 7);
	assert.equal(run(argv, { cwd, env, spawn: () => ({ status: null, signal: "SIGTERM" }) }), 1);
	assert.throws(() => run(argv, { cwd, env, spawn: () => ({ error: new Error("cannot start") }) }), /cannot start/);
	assert.throws(() => run(argv, { cwd, env, spawn: () => ({ status: 0, stdout: "broken list" }) }), /unrecognized/);
	assert.throws(() => run(["planted", "0", "3", path.resolve("target/release/deps/engine-0123abcd.exe")], { cwd, env }), /different test target/);
	assert.throws(() => run(["unknown", planted]), /runner mode/);
	assert.throws(() => run(["core"]), /missing test binary/);
});

test("a shard with no tests runs nothing, and the arguments for the binary come before the names", () => {
	const only = fakeSpawn({ status: 0, stdout: "only: test\n" });
	assert.equal(run(["planted", "2", "3", planted], { cwd, env, spawn: only.spawn, log() {} }), 0);
	assert.equal(only.calls.length, 1);
	assert.equal(run(["planted", "0", "3", planted, "--list", "--format", "terse"], { cwd, env, spawn: only.spawn, log() {} }), 0);
	assert.deepEqual(only.calls[2], ["--exact", "--list", "--format", "terse", "only"]);
});

// node stands in for the test binary, and the entry runs as cargo starts it, as a separate process
test("the entry runs the test binary and exits with its code, whether that is 0 or not", () => {
	const entry = fileURLToPath(new URL("./test-entry.mjs", import.meta.url));
	for (const code of [0, 23]) {
		const script = `console.log("test binary ran"); process.exitCode = ${code};`;
		const result = spawnSync(process.execPath, [entry, "core", process.execPath, "-e", script], { encoding: "utf8", windowsHide: true });
		assert.ifError(result.error);
		assert.equal(result.stdout.trim(), "test binary ran");
		assert.equal(result.stderr, "");
		assert.equal(result.status, code);
	}
});

// A fake fetch that gives `answers` in turn, and the last one from then on, and records the addresses it was asked
// for. An answer that is an Error is thrown.
function fakeFetch(...answers) {
	const calls = [];
	const get = async (url) => {
		const answer = answers[Math.min(calls.length, answers.length - 1)];
		calls.push(url);
		if (answer instanceof Error) throw answer;
		return answer;
	};
	return { calls, get };
}

test("a download whose SHA-256 is not the pinned one fails at once, with no second attempt", async () => {
	const pin = { url: "https://releases.example/sccache.zip", sha256: createHash("sha256").update("the release archive").digest("hex") };
	const other = fakeFetch(new Response("another archive"));
	const options = { get: other.get, pause: () => assert.fail("it waited for another attempt"), log() {} };
	await assert.rejects(download(pin, options), /sccache\.zip: checksum mismatch/);
	assert.equal(other.calls.length, 1);
});

test("the environment script's variables are read as cmd prints them", () => {
	const printed = "INCLUDE=C:\\VC\\include;C:\\Kits\\ucrt\r\nVCToolsVersion=14.44.35207\r\nPROMPT=$P$G=\r\n\r\n";
	assert.deepEqual(parseEnvironment(printed), { INCLUDE: "C:\\VC\\include;C:\\Kits\\ucrt", VCToolsVersion: "14.44.35207", PROMPT: "$P$G=" });
});

test("the cache key follows a vendored file's bytes and name and the compilers' versions, and nothing else", (t) => {
	const root = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-compile-cache-"));
	t.after(() => fs.rmSync(root, { recursive: true, force: true }));
	const source = path.join(root, "vendor", "vm", "lvm.cpp");
	fs.mkdirSync(path.dirname(source), { recursive: true });
	fs.writeFileSync(source, "int a;");
	fs.writeFileSync(path.join(root, "Cargo.lock"), "version = 4");
	fs.writeFileSync(path.join(root, "README.md"), "not an input");
	const key = (compiler = "19.44.35207") => cacheKey(root, ["vendor", "Cargo.lock"], ["rustc 1.90.0", compiler]);

	const first = key();
	assert.match(first, /^compile-cache-[0-9a-f]{32}$/);
	// a file that is no input, and an input's modification time, leave the key as it is
	fs.writeFileSync(path.join(root, "README.md"), "still not an input");
	fs.utimesSync(source, new Date(0), new Date(0));
	assert.equal(key(), first);

	assert.notEqual(key("19.45.0"), first);
	fs.writeFileSync(source, "int b;");
	const edited = key();
	assert.notEqual(edited, first);
	fs.renameSync(source, path.join(root, "vendor", "vm", "lgc.cpp"));
	assert.notEqual(key(), edited);
	assert.match(cacheKey(root, ["Cargo.lock"], ["rustc 1.90.0"], "r-engine-release-sccache"), /^r-engine-release-sccache-[0-9a-f]{32}$/);
});

test("sccache pins cover Windows x64, Linux x64 and macOS arm64 with SHA-256 digests", () => {
	for (const [platform, arch, exe] of [["win32", "x64", "sccache.exe"], ["linux", "x64", "sccache"], ["darwin", "arm64", "sccache"]]) {
		const pin = sccachePin(platform, arch);
		assert.equal(pin.exe, exe);
		assert.match(pin.sha256, /^[0-9a-f]{64}$/);
		assert.match(pin.url, /^https:\/\/github\.com\/mozilla\/sccache\/releases\/download\/v0\.19\.0\//);
	}
	assert.throws(() => sccachePin("freebsd", "x64"), /no pinned sccache/);
});

test("stopping prints sccache's statistics, and a job in which no server is running is told so and passes", () => {
	// what `stop` prints when sccache answers its --stop-server with `result`
	function stopped(result) {
		const lines = [];
		const fake = fakeSpawn(result);
		stop({ env: { RUSTC_WRAPPER: "C:\\tools\\sccache.exe" }, spawn: fake.spawn, log: line => lines.push(line) });
		assert.deepEqual(fake.calls, [["--stop-server"]]);
		return lines.join("\n");
	}
	assert.match(stopped({ status: 0, stdout: "Stopping sccache server...\nCache hits   120\n", stderr: "" }), /Cache hits   120/);
	// sccache 0.19.0's answer when no server is running
	const refused = "sccache: error: couldn't connect to server\nsccache: caused by: No connection could be made because the target machine actively refused it. (os error 10061)\n";
	assert.match(stopped({ status: 2, stdout: "Stopping sccache server...\n", stderr: refused }), /^compile cache: no sccache server is running/);

	// any other failure of sccache, one that could not be started, and a job in which `start` did not run fail the step
	const unread = { status: 2, stdout: "Stopping sccache server...\n", stderr: "sccache: error: failed to read response\n" };
	assert.throws(() => stopped(unread), /--stop-server: exit 2: sccache: error: failed to read response/);
	assert.throws(() => stopped({ status: null, signal: "SIGTERM", stdout: "", stderr: "" }), /--stop-server: exit null/);
	assert.throws(() => stopped({ error: new Error("spawnSync sccache.exe ENOENT") }), /--stop-server: spawnSync sccache\.exe ENOENT/);
	assert.throws(() => stop({ env: {}, spawn: () => assert.fail("sccache was started") }), /RUSTC_WRAPPER is not set/);
});

test("every job sets up the compile cache before it restores the two caches, and stops it after its tests", () => {
	// (all but the pages job, which builds nothing: the next test)
	const jobs = WORKFLOW.split(/^jobs:/m)[1].split(/^  \w+:\r?\n/m).slice(1).filter(job => !job.includes("actions/deploy-pages@"));
	assert.equal(jobs.length, 3);
	for (const job of jobs) {
		const steps = ["compile-cache.mjs start", "Restore the compile cache", "Swatinem/rust-cache@", "cargo test", "compile-cache.mjs stop"];
		const order = steps.map(step => job.indexOf(step));
		assert(order.every(at => at >= 0), "a job is missing one of the steps");
		assert.deepEqual(order, [...order].sort((a, b) => a - b));
	}
});

// A job of the workflow: its text from its key to the next job's
function jobText(name) {
	const after = WORKFLOW.split(new RegExp(`^  ${name}:\\r?\\n`, "m"))[1];
	assert(after, `a ${name} job`);
	return after.split(/^  [\w-]+:\r?\n/m)[0];
}

test("the pages job publishes the built parity page from main alone, checks out nothing and may write only to Pages", () => {
	const [upload, pages, check] = ["pages-upload", "pages", "pages-check"].map(jobText);
	for (const job of [upload, pages, check]) {
		assert.match(job, /\(github\.event_name == 'push' \|\| github\.event_name == 'workflow_dispatch'\) && github\.ref == 'refs\/heads\/main'/);
		// (a failed publish does not fail the workflow)
		assert.match(job, /^    continue-on-error: true\r?\n/m);
		assert.doesNotMatch(job, /actions\/checkout@/);
	}
	// (a rerun's Pages artifact must not share a name with the first attempt's, and the publish job takes the name the upload used)
	assert.match(upload, /name: parity-page\r?\n/);
	assert.match(upload, /outputs:\r?\n      artifact: github-pages-\$\{\{ github\.run_attempt \}\}\r?\n/);
	assert.match(upload, /upload-pages-artifact@[\s\S]*name: github-pages-\$\{\{ github\.run_attempt \}\}/);
	assert.match(pages, /artifact_name: \$\{\{ needs\.pages-upload\.outputs\.artifact \}\}/);
	// deploy-pages looks for the artifact once, so the upload job ends only when a download by name has found it: its last
	// try is neither conditional on success nor allowed to fail
	const tries = upload.split(/^      - /m).filter(step => step.includes("download-artifact@") && step.includes("name: github-pages-${{ github.run_attempt }}"));
	assert.equal(tries.length, 3);
	assert.deepEqual(tries.map(step => step.includes("continue-on-error: true")), [true, true, false]);
	assert.match(pages, /^    needs: pages-upload\r?\n/m);
	// the publish job has the deploy action and nothing else, and it alone may write to Pages: the other two have no
	// permission at all
	assert.match(pages, /permissions:\r?\n      pages: write\r?\n      id-token: write\r?\n    environment:/);
	assert.doesNotMatch(pages, /actions\/checkout@|run:/);
	assert.deepEqual(pages.match(/uses: [^@\s]+/g), ["uses: actions/deploy-pages"]);
	assert.equal(WORKFLOW.split("pages: write").length, 2);
	for (const job of [upload, check]) assert.match(job, /^    permissions: \{\}\r?\n/m);
	// the check says so when the page was not published, and fails
	assert.match(check, /^    needs: pages\r?\n/m);
	assert.match(check, /PUBLISHED: \$\{\{ needs\.pages\.outputs\.url \}\}/);
	assert.match(pages, /outputs:\r?\n      url: \$\{\{ steps\.deploy\.outputs\.page_url \}\}/);
	assert.match(check, /::error title=The live parity page is out of date::/);
});

test("the source checks run once, in the standalone job, before any step that a failed download or restore could skip them with", () => {
	const standaloneJob = WORKFLOW.split(/^  standalone:\r?\n/m)[1];
	const firstCacheStep = standaloneJob.indexOf("compile-cache.mjs start");
	for (const check of ["run: node tools/vendor.mjs --check", "run: node --test tools/ci/test.mjs"]) {
		assert.equal(WORKFLOW.split(check).length, 2, check);
		const at = standaloneJob.indexOf(check);
		assert(at >= 0 && at < firstCacheStep, `${check} comes before the caches`);
	}
	const vendorRestore = standaloneJob.split(/^      - /m).find(step => step.includes("Restore the vendored archives cache"));
	assert(vendorRestore, "standalone job restores the vendored archives cache");
	assert.match(vendorRestore, /continue-on-error: true/);
	assert.match(vendorRestore, /hashFiles\('patches\/luau\/upstream\.json', 'tools\/vendor\.mjs'\)/);
	assert(standaloneJob.indexOf("Restore the vendored archives cache") < standaloneJob.indexOf("run: node tools/vendor.mjs --check"));
});

test("only main stores the compile and vendored archive caches, and sccache never gets the workflow's token", () => {
	const stores = WORKFLOW.split(/^      - /m).filter(step => step.includes("actions/cache/save@"));
	assert.equal(stores.length, 2);
	for (const store of stores) {
		assert.match(store, /if: \$\{\{ github\.ref == 'refs\/heads\/main' && /);
	}
	assert(WORKFLOW.split(/^  planted:/m)[0].includes("Store the compile cache"), "the compile cache store step belongs to the test job");
	assert(WORKFLOW.split(/^  standalone:\r?\n/m)[1].includes("Store the vendored archives cache"), "the vendored archive store step belongs to the standalone job");
	// the whole cache action would also store at the end of any job that missed, a pull request's included
	assert(!WORKFLOW.includes("uses: actions/cache@"));
	// sccache's own GitHub storage needs the runner's cache token in the environment of the build
	assert.doesNotMatch(WORKFLOW, /SCCACHE_GHA|ACTIONS_RUNTIME_TOKEN|ACTIONS_CACHE_URL|ACTIONS_RESULTS_URL/);
	// every action is pinned to a full commit SHA
	for (const line of WORKFLOW.split("\n").filter(line => line.includes("uses:"))) assert.match(line, /@[0-9a-f]{40}\b/);
});

test("every workspace manifest enters both CI and release cache keys, and Part 2 stores the shared CI caches", () => {
	const { packages, workspace_root: workspaceRoot } = workspace();
	const manifests = packages.map(pkg => path.relative(workspaceRoot, pkg.manifest_path).replaceAll("\\", "/"));
	const releaseKeyLine = RELEASE_WORKFLOW.split(/\r?\n/).find(line => line.includes("tools/release/build-cache.mjs "));
	assert.ok(releaseKeyLine, "release.yml calls build-cache.mjs");
	for (const manifest of manifests) {
		assert.ok(BASE_KEY_INPUTS.includes(manifest), `compile-cache.mjs BASE_KEY_INPUTS is missing ${manifest}`);
		assert.ok(releaseKeyLine.includes(manifest), `release.yml build-cache.mjs call is missing ${manifest}`);
	}

	const testJob = WORKFLOW.split(/^  test:\r?\n/m)[1].split(/^  planted:\r?\n/m)[0];
	const plantedJob = WORKFLOW.split(/^  planted:\r?\n/m)[1].split(/^  standalone:\r?\n/m)[0];
	const standaloneJob = WORKFLOW.split(/^  standalone:\r?\n/m)[1];
	// Part 2 (job-index == 1) builds the workspace libraries and all external deps, so it owns both shared cache writes.
	assert.match(testJob, /save-if: \$\{\{ github\.ref == 'refs\/heads\/main' && strategy\.job-index == 1 \}\}/);
	assert.match(testJob, /Store the compile cache[\s\S]*?strategy\.job-index == 1/);
	// Planted runs Clippy and the counter service and never writes back to rust-cache.
	assert.match(plantedJob, /components: clippy/);
	assert.match(plantedJob, /save-if: false/);
	for (const check of ["run: cargo clippy --release --locked --all-targets", "run: cargo test --release --locked --manifest-path tools/hw-counters/Cargo.toml"]) {
		assert.equal(WORKFLOW.split(check).length, 2, `${check} runs once`);
		assert.ok(plantedJob.includes(check), `${check} belongs to the planted job`);
		assert.ok(!standaloneJob.includes(check), `${check} is not duplicated in standalone`);
	}
	assert.doesNotMatch(standaloneJob, /components: clippy/);
});

test("the resource budgets run once, last in Part 2, after the caches are stored, writing only under the runner's temp folder", () => {
	const testJob = WORKFLOW.split(/^  test:\r?\n/m)[1].split(/^  planted:\r?\n/m)[0];
	const steps = testJob.split(/^      - /m);
	const index = name => steps.findIndex(step => step.startsWith(`name: ${name}\n`) || step.startsWith(`name: ${name}\r\n`));
	const budgets = steps[index("Resource budgets")];
	const figures = steps[index("Keep the resource figures")];
	assert.ok(budgets && figures, "the test job has the resource budget steps");
	assert.equal(WORKFLOW.split("tools/resources/measure.mjs").length, 2, "the budgets run once");
	// after the release build, sccache's stop and the compile cache's store, so a red budget never keeps a cache from being
	// saved; the two are the job's last steps
	const order = ["Build release binaries", "Compile cache statistics", "Store the compile cache", "Resource budgets", "Keep the resource figures"].map(index);
	assert.ok(order.every(at => at > 0), "a step is missing");
	assert.deepEqual(order, [...order].sort((a, b) => a - b));
	assert.equal(index("Keep the resource figures"), steps.length - 1, "the figures are the job's last step");
	for (const step of [budgets, figures]) assert.match(step, /if: \$\{\{ !cancelled\(\) && strategy\.job-index == 1 \}\}/);
	// what it writes goes under runner.temp, passed through env (no context in the script itself)
	assert.match(budgets, /FIGURES: \$\{\{ runner\.temp \}\}\/resource-figures/);
	assert.match(budgets, /WORK: \$\{\{ runner\.temp \}\}\/resource-budgets/);
	assert.match(budgets, /--work \$env:WORK --out "\$env:FIGURES\/run\.json"/);
	// the tools' own tests write through the OS temp folder
	assert.match(budgets, /TEMP: \$\{\{ runner\.temp \}\}\r?\n {10}TMP: \$\{\{ runner\.temp \}\}/);
	assert.doesNotMatch(budgets.split(/^        run: \|/m)[1], /\$\{\{/);
	assert.doesNotMatch(budgets + figures, /actions\/cache|CARGO_|RUSTFLAGS/);
	assert.match(figures, /uses: actions\/upload-artifact@[0-9a-f]{40} /);
});
