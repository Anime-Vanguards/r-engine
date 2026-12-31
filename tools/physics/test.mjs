import assert from "node:assert/strict";
import test from "node:test";
import { spawnSync } from "node:child_process";
import { here, studio, preludeHash, frameClockPreludeHash, cohortRanges, rEngineRun, scenarios, scenariosAsync, scenariosDirect, setupYieldReplay, parseScenario, secondClient } from "./scenario.mjs";
import { windowRate } from "./cohorts.mjs";
import { parseTrace, compare, checkCadence, clockDivergence } from "./trace.mjs";
import { birthMeasurement, creationInventory, heartbeatWait, stepMeasurement, timeResidue, setupDeltas, setupYields } from "./birth.mjs";
import { compareBirthPhases, effectivePhase, phaseGroups } from "./birth-comparison.mjs";
import { close32, rotationExcess, spacing } from "./precision.mjs";
import { prepareTimeComparison } from "./time-alignment.mjs";
import { base32, fromBase32, checkTruthClients, decode, expandFixture, fixture, isRecorded, matchingRecording, prefetchTruths, recordedFixture, restoreStoredCapture, serializeFixture, staleTruth, timingTakes } from "./truth.mjs";
import { importArgs } from "./import.mjs";
import { markdown, options, regression, rowStores, runPhysicsBatchAsync, timingSelection, updateKnown } from "./run.mjs";
import { explainedRegressions, notComparableLines, regressions, regressionLines } from "./regressions.mjs";
import { scoreDistributions } from "./score-distribution.mjs";
import { performance, timingWindow } from "./performance.mjs";
import { atReferenceClock, measureREngine, qualifyTiming, timingFlag, timingHost } from "./timing-host.mjs";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { rowFile, rowMemory, rowMeta } from "./row-file.mjs";
import { comparableRows, indexEntry, indexPath, readIndex, writeIndex } from "./board-index.mjs";
import { getRow, openPack, putRow } from "./score-pack.mjs";
import { rawSessions } from "./truth-slab.mjs";
import { DatabaseSync } from "node:sqlite";
import { replaysAlone, skippedRun, standInRun } from "./pass1-skip.mjs";
import { jobQueue, joinPool, machineBudget, takeOverLock } from "./board-pool.mjs";
import { exclusiveSession, sessionYield, yieldOff } from "./session-yield.mjs";
import { createHash, randomBytes } from "node:crypto";
import { pathToFileURL } from "node:url";

const s = { name: "test/cube", context: "server", frames: 2, tags: new Set(), hash: "fixture" };

test("a board written from the row file is the board JSON.stringify gives, with rows read back on use", () => {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "row-file-"));
	const store = rowFile(path.join(dir, "rows.jsonl"));
	try {
		const full = [
			{ name: "b", status: "diverged", perf: undefined, max: { position: 2 }, clocks: [{ take: 1 }], sides: { server: { alignment: { method: "time" }, note: "é " } } },
			{ name: "a", status: "error", error: "missing truth", perf: undefined },
			{ name: "c", status: "exact", sides: { client: { max: -0 } }, clocks: null },
		];
		for (const row of full) store.add(row);
		assert.deepEqual(store.rows.map(r => r.name), ["b", "a", "c"]);
		assert.equal(store.rows[0].sides.server.alignment.method, "time");
		assert.deepEqual(store.rows[0].clocks, [{ take: 1 }]);
		assert.equal(store.rows[2].sides.client.max, 0);
		assert.equal(store.rows[2].clocks, null);
		assert.ok(!("sides" in store.rows[1]));
		const sorted = [store.rows[1], store.rows[0], store.rows[2]];
		const report = { scoreVersion: 3, solver: "legacy", totals: { exact: 1 }, rows: sorted, distributions: { rows: [] } };
		store.write(path.join(dir, "board", "scoreboard.json"), report);
		const expected = JSON.stringify({ ...report, rows: [full[1], full[0], full[2]] }) + "\n";
		assert.equal(fs.readFileSync(path.join(dir, "board", "scoreboard.json"), "utf8"), expected);
		assert.throws(() => store.write(path.join(dir, "other.json"), { rows: [{ name: "x" }] }), /must come from this row file/);
	} finally {
		store.close();
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a clients=2 loopback scene runs a second player that does nothing and keeps its own truth", () => {
	const parse = header => parseScenario(here, path.join(here, "scenarios", "test", "two.luau"), `-- physics: frames=3 ${header}\nPH.run()\n`);
	const two = parse("context=loopback clients=2"), one = parse("context=loopback");
	assert.equal(two.clients, 2);
	assert.ok(!("clients" in one));
	for (const header of ["context=client clients=2", "context=server clients=2", "context=loopback clients=3", "context=loopback clients=x"])
		assert.throws(() => parse(header), /clients=2 needs context=loopback/);
	const run = rEngineRun(two, os.tmpdir());
	const at = run.args.indexOf("--client-profile");
	assert.deepEqual(JSON.parse(run.args[at + 1]), [{}, { identity: { name: secondClient } }]);
	assert.match(run.text, new RegExp(`Client = function\\(Context\\)\\nif game:GetService\\("Players"\\)\\.LocalPlayer\\.Name == "${secondClient}" then return end\\n`));
	assert.ok(!rEngineRun(one, os.tmpdir()).args.includes("--client-profile"));
	const truth = clients => ({ takes: [0, 1].map(() => ({ server: { ...(clients ? { clients } : {}) }, client: { ...(clients ? { clients } : {}) } })) });
	assert.doesNotThrow(() => checkTruthClients(two, truth(2)));
	assert.throws(() => checkTruthClients(two, truth()), /without the scene's 2 clients/);
	assert.doesNotThrow(() => checkTruthClients(one, truth()));
});

test("the loopback client's first physics sample follows the server's by three frames", async t => {
	const exe = process.env.R_ENGINE_BIN || path.join(here, "../../target/release", process.platform === "win32" ? "r-engine.exe" : "r-engine");
	if (!fs.existsSync(exe)) return t.skip("set R_ENGINE_BIN to a built r-engine");
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "physics-start-"));
	t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
	fs.mkdirSync(path.join(dir, "empty"));
	const scene = { ...s, context: "loopback", text: 'PH.note("start", math.round(workspace.DistributedGameTime * 60))\nPH.run()' };
	const [run] = await runPhysicsBatchAsync(exe, [scene], dir, ["--physics", "on"]);
	assert.deepEqual(run.errors, []);
	const lines = run.chunks.join("\n");
	assert.match(lines, /^server> n0 start 1$/m);
	assert.match(lines, /^client> n0 start 4$/m);
});

test("a partial trajectory shows off-grid checkpoint differences without counting a full-run peak", () => {
	const note = gap => ({frame:240, label:"max-hinge-gap", scope:"authored checkpoint outside shared time",
		rEngine:[gap], roblox:[["0.00037"]]});
	const row = {name:"chaos/test-chain", context:"server", status:"diverged", timeCoverage:"partial",
		first:{frame:1}, max:{position:.975}, sides:{server:{alignment:{coverage:"partial",lastGridFrame:11,requestedFrames:240},
			birthPhase:{groups:[{result:{notes:[note("208")]}},{result:{notes:[note("241")]}}]}}}};
	const out = markdown({rows:[row],totals:{exact:0,diverged:1,"within-spread":0,error:0}});
	assert.match(out, /1 diverged \(1 with incomplete time coverage\)/);
	assert.match(out, /diverged — incomplete time coverage; server shared through PH11\/240/);
	assert.match(out, /PH240 max-hinge-gap outside shared time \(r-engine 208 to 241, Studio 0\.00037\)/);
	const total = scoreDistributions([row],{rows:[]}).groups[0];
	assert.equal(total.firstDivergences,1);
	assert.equal(total.measuredPeaks,0);
	assert.deepEqual(total.under,[0,0,0,0]);
});

test("score distributions use strict cutoffs, measured first PHs and the same recorded inputs", () => {
	const peaks = [0,.001,.01,.1,1,1];
	const rows = peaks.map((position,i) => ({
		name:"test/"+i, source:"s"+i, fixture:"f", cohort:"published", packages:["CORE","COLLIDE"],
		status:i===0?"exact":"diverged", first:i===0?null:{frame:[0,0,60,61,62,70][i]}, max:{position}
	}));
	rows.push({name:"test/missing",status:"error",max:{position:0},first:{frame:0},packages:["CORE"]});
	rows.push({name:"test/no-pose",status:"diverged",max:{position:null},first:{frame:63},packages:["CORE"]});
	const prior = rows.slice(0,6).map(row=>({...row, max:{position:.05}, first:{frame:60}}));
	prior[3].source = "different scene";
	prior[4].fixture = "different take";
	// a prior board from a CRLF checkout: its fixture is the CRLF bytes' hash, fixtureLF the LF one the rows carry
	Object.assign(prior[1], {fixture:"crlf", fixtureLF:"f"});
	prior[5].roles = {server:{method:"physical",coverage:"partial",throughPH:10}};
	const report = scoreDistributions(rows,{source:"01234567",rows:prior});
	const all = report.groups.find(g=>g.kind==="total");
	assert.deepEqual(all.under,[1,2,3,4]);
	assert.equal(all.measuredPeaks,6);
	assert.equal(all.medianPeak,.055);
	assert.equal(all.firstDivergences,6);
	assert.equal(all.medianFirstPH,61.5);
	assert.equal(all.afterPH60,4);
	assert.equal(all.afterPH60Share,4/6);
	assert.equal(all.comparison.matchedCases,3);
	assert.deepEqual(all.comparison.delta.under,[1,2,0,0]);
	assert.equal(report.groups.find(g=>g.name==="COLLIDE").cases,6);
	assert.deepEqual(report.largest.slice(0,2).map(r=>r.name),["test/4","test/5"]);
	assert.equal(report.largest.length,6);
});

test("the free witness distinguishes fine, half and coarse integrations at equal callback deltas", () => {
	const schedules = [[1,1,1,1], [4], [], [2,2], [1,4]];
	let x=0, y=12, vy=0, tick=0;
	const at=()=>({p:[x,y,3],v:[15,vy,0],g:240,distributedGameTime:String(tick/240)});
	const initial=at(), samples=[];
	let first;
	for (const steps of schedules) {
		for (const stride of steps) { vy-=stride; y+=vy*stride/240; x+=stride/16;tick+=stride; }
		first??=at();
		samples.push([x,Math.fround(y),3,15,vy,0,240,240,Math.fround(1/60),tick/240,1].join(","));
	}
	const w={version:2,sampleFormat:2,signal:"Heartbeat",sceneDgt:"0",born:initial,ph0:initial,ph1:first,
		preGravity:240,setupPosts:0,dt:Math.fround(1/60),samples:samples.join(" ")};
	const measured=stepMeasurement(w,5);
	assert.deepEqual(measured.ticks,[4,4,0,4,5]);
	assert.deepEqual(measured.integrations.map(v=>[v.count,v.fine,v.half,v.coarse]),[[4,4,0,0],[1,0,0,1],[0,0,0,0],[2,0,2,0],[2,1,0,1]]);
	assert.deepEqual(measured.held,[3]);assert.deepEqual(measured.unknown,[]);
	assert.ok(Math.abs(measured.sumSquared[0]-4)<.002);assert.ok(Math.abs(measured.sumSquared[1]-16)<.002);
	assert.equal(birthMeasurement(w).nominalPredictionConfirmed,true);
	assert.equal(timeResidue("19.587500000000002"),1);
	assert.equal(timeResidue(""),null);
	assert.deepEqual(creationInventory({strings:["Part"],times:["0.0125"],rows:[[1,1,0,1,1,1],[1,3,0,1,1,1]]},5).residues,[3]);
	const bad=[...samples];bad[2]=bad[2].replace(/,1$/,",0");
	assert.deepEqual(stepMeasurement({...w,samples:bad.join(" ")},5).unknown,[3]);
	assert.throws(()=>stepMeasurement(w,5,Array(5).fill(.025)),/different PH/);
});

test("the birth witness assigns only a measured, nominal first gravity interval", () => {
	const at = (x, vy, g = 96) => ({ p: [x, 1024, 16384], v: [15, vy, 0], g });
	for (const n of [4, 5, 6, 7]) {
		const witness = { version: 1, signal: "Heartbeat", born: at(0, 0), setupPosts: 0,
			ph0: at(0, 0), ph1: at(n / 16, -n * 96 / 240), preGravity: 96, dt: Math.fround(1 / 60) };
		const measured = birthMeasurement(witness);
		assert.equal(measured.ticks, n);
		assert.equal(measured.horizontalTicks, n);
		assert.equal(birthMeasurement({ ...witness, ph0: at(0, 0, 0) }).ticks, null);
		assert.equal(birthMeasurement({ ...witness, ph1: at(n / 16, -n * 96 / 240, 32) }).ticks, null);
		assert.equal(birthMeasurement({ ...witness, setupPosts: 1 }).ticks, null);
		assert.equal(birthMeasurement({ ...witness, dt: 1 / 120 }).ticks, null);
		assert.equal(birthMeasurement({ ...witness, ph1: at(n / 16, -n * 96 / 240 - .001) }).ticks, null);
	}
	assert.throws(() => birthMeasurement(null), /Incomplete physics birth witness/);
});

test("each r-engine birth phase uses only the native takes measured in that phase", () => {
	const at = (x, vy) => ({ p: [x, 1024, 16384], v: [15, vy, 0], g: 96 });
	function native(ticks, sessionId) {
		const witness = {version:1, signal:"Heartbeat", born:at(0,0), setupPosts:0, ph0:at(0,0),
			ph1:at(ticks / 16,-ticks * 96 / 240), preGravity:96, dt:1/60 };
		return {birth:{...birthMeasurement(witness), clockId:"test-clock", sessionId}};
	}
	const clocks = [native(5,"a"), native(7,"b"), native(5,"c")];
	const yielded = native(4,"setup").birth.witness;
	yielded.born = {...yielded.born, p:[0,1025,16384]};
	yielded.setupPosts = 3;
	const groupWithSetup = phaseGroups([{birth:{...birthMeasurement(yielded), clockId:"test-clock", sessionId:"setup"},
		recordedCreationResidue:1, setupSchedule:[1/60,1/60,1/60]}]).cohorts;
	assert.equal([...groupWithSetup.values()][0].height, 1025);
	const aligned = { coverage: "full", method:"verified 60 Hz", lastGridFrame:2 };
	const group = (ticks, indices) => {
		assert.deepEqual(indices, ticks === 5 ? [0,2] : [1]);
		const quantities = {position:ticks,linear:0,angular:0,rotation:0};
		return { status:ticks === 7 ? "diverged" : "exact", first:ticks === 7 ? {frame:1} : null,
			max:quantities,final:quantities,spread:quantities,alignment:aligned,events:{matched:1,missing:0,extra:0} };
	};
	const clock = n => ({method:"Adaptive",source:"override",birthTicks:n});
	const noCrossPhase = () => assert.fail("cross-phase comparison");
	const compare = (native, requested, effective) => compareBirthPhases(native, requested, effective, group, noCrossPhase, () => aligned);
	const full = compare(clocks,null,clock);
	assert.equal(full.status,"diverged"); assert.equal(full.max.position,7); assert.equal(full.first.birthTicks,7);
	assert.deepEqual(full.first.nativeTakes,[2]); assert.equal(full.events.matched,2);
	assert.deepEqual(full.birthPhase.groups.map(g=>g.sessions),[["a","c"],["b"]]);
	const selected=compare(clocks,5,clock);
	assert.equal(selected.status,"exact");assert.equal(selected.birthPhase.groups[0].status,"exact");assert.deepEqual(selected.birthPhase.excluded,[7]);
	assert.equal(compare(clocks,6,clock).error,"incomplete birth-phase coverage");
	assert.equal(compare(clocks,null,()=>null).first,null);
	assert.equal(compare([clocks[0],{},clocks[2]],null,clock).error,"incomplete birth-phase coverage");
	assert.equal(compare(clocks,5,()=>({method:"Adaptive",source:"default",birthTicks:5})).max.position,null);
	assert.ok(effectivePhase({method:"Fixed",source:"fixed",birthTicks:4},4));
	assert.ok(!effectivePhase({method:"Fixed",source:"fixed",birthTicks:4},6));
});
const row = (frame, x = 0, sign = 1) => `f${frame} cube ${x} 0 0 0 0 0 ${sign} 0 0 0 0 0 0`;
const lines = values => [...values, "PH-END " + values.length].join("\n");
const trace = (values, frames = 2) => parseTrace(lines(values), frames);
const cube = x => [row(0), row(1, x), row(2, x)];

const clocked = (observation, dt) => ({ ...observation, motionClock: dt ? { source: "PostSimulation", dt } : { source: "verified frame clock" } });

test("physical holds must match and unknown or missing witnesses cannot inherit callback time", () => {
	const scene={...s,frames:4}, base=trace([0,1,2,3,4].map(f=>row(f)),4);
	const physical=ticks=>({...base,motionClock:{source:"measured fine steps",ticks,dt:Array(4).fill(1/60)}});
	const a=physical([5,4,0,4]), b=physical([4,4,4,4]);
	const same=compare(scene,a,[a,a]);
	assert.equal(same.status,"exact");assert.equal(same.alignment.commonSeconds,13/240);
	assert.deepEqual(same.alignment.takes[0].physical.heldFrames,[3]);
	const lost=compare(scene,b,[a,a]);
	assert.equal(lost.alignment.coverage,"partial");assert.equal(lost.alignment.lastGridFrame,2);
	assert.equal(lost.alignment.takes[0].physical.assessedThroughPH,2);
	const bad=compare(scene,b,[physical([4,null,4,4])]);
	assert.equal(bad.alignment.lastGridFrame,1);assert.deepEqual(bad.alignment.takes[0].physical.unknownFrames,[2]);
	assert.equal(compare(scene,base,[a]).alignment.lastGridFrame,0);
	assert.equal(compare(scene,b,[a,clocked(base,Array(4).fill(1/60))]).alignment.lastGridFrame,0);
});

test("normal motion and between-take spread share the r-engine clock; exact samples keep their values", () => {
	const scene = { ...s, frames: 4 };
	const sample = xs => trace(xs.map((x, i) => row(i, x)), 4);
	const actual = sample([0,1,2,3,4]);
	const takes = [[0,1.25,2,3,4], [0,0.75,2,3,4]].map(xs =>
		clocked(sample(xs), xs.slice(1).map((x,i) => Math.fround((x-xs[i])/60))));
	const result = compare(scene, actual, takes);
	assert.equal(result.status, "exact");
	assert.equal(result.spread.position, 0);
	assert.equal(result.max.position, 0);
	assert.equal(result.alignment.takes[0].interpolatedSamples, 1);
	assert.equal(result.alignment.coverage, "full");
	const failure = compare(scene, sample([0,1,7,3,4]), takes);
	assert.equal(failure.first.frame, 2);
	assert.deepEqual(failure.first.time.robloxSources[0].sourceFrames, [2,2]);
	const fixed = compare(scene, actual, [clocked(actual), clocked(actual)]);
	assert.equal(fixed.alignment.method, "verified 60 Hz");
	assert.equal(fixed.alignment.takes[0].interpolatedSamples, 0);
	assert.deepEqual(fixed.items, compare(scene, actual, [actual, actual]).items);
});

test("rotation crosses 180 degrees on the short arc and direct knots preserve their sign bits", () => {
	const scene = { ...s, frames: 2 };
	const shape = (degrees, scale) => {
		const a = degrees * Math.PI / 360;
		return [0,0,0, 0,Math.sin(a)*scale,0,Math.cos(a)*scale, 0,0,0,0,0,0];
	};
	const rows = new Map([[0,shape(179,2)], [1,shape(181,-3)], [2,shape(183,1)]]);
	rows.get(1)[0] = -0;
	const tr = { items: new Map([["cube",{ kind: "f", rows }]]), notes: new Map(), events: new Map() };
	const p = prepareTimeComparison(scene.frames, tr, [clocked(tr,[1/30,1/60])]);
	const sampled = p.takes[0].items.get("cube").rows;
	assert.ok(Math.abs(sampled.get(1)[4] - 1) < 1e-14);
	assert.ok(Math.abs(sampled.get(1)[6]) < 1e-14);
	assert.strictEqual(sampled.get(2), rows.get(1));
	assert.equal(Object.is(sampled.get(2)[0], -0), true);
	const rotating = angles => ({ ...tr, items: new Map([["cube",{ kind:"f", rows:new Map(angles.map((a,i)=>[i,shape(a,1)])) }]]) });
	const smallArc = clocked(rotating([0,3.6,4.8]),[1.5/60,0.5/60]);
	assert.equal(compare(scene,rotating([0,2.4,4.8]),[smallArc,smallArc]).status,"exact");
});

test("the first reconstructed ballistic discrepancy identifies both native samples", () => {
	const pose=t=>-196.2*t*t/2;
	const actual=trace([0,1,2].map((f)=>row(f,pose(f/60))));
	const coarse=clocked(trace([0,2,3].map((f,i)=>row(i,pose(f/60)))),[1/30,1/60]);
	const result=compare(s,actual,[coarse,coarse]);
	assert.equal(result.first.frame,1);
	assert.ok(Math.abs(result.max.position-0.02725)<1e-12);
	assert.deepEqual(result.first.time.robloxSources[0],{sourceFrames:[0,1],seconds:[0,1/30],weight:0.5});
});

test("clock quantization preserves direct impulse knots, measured irregular deltas and a short final interval", () => {
	const empty = { items: new Map(), notes: new Map(), events: new Map() };
	const dt = Array(420).fill(0.0166666675);
	dt[1] = 0.0125000011;
	dt[2] = Math.fround(5 / 240);
	const aligned = prepareTimeComparison(420, empty, [clocked(empty, dt)]);
	assert.equal(aligned.summary.commonSeconds, 7);
	assert.equal(aligned.summary.takes[0].interpolatedSamples, 1);
	dt[419] = 3 / 240;
	const short = prepareTimeComparison(420, empty, [clocked(empty, dt)]);
	assert.equal(short.frames, 419);
	assert.equal(short.summary.takes[0].durationSeconds, 419.75 / 60);
	const irregular = prepareTimeComparison(2, empty, [clocked(empty,[0.017,0.016])]);
	assert.equal(irregular.summary.takes[0].durationSeconds, 0.033);
});

test("partial support excludes later movement, roots and discrete events and cannot certify a match", () => {
	const scene = { ...s, frames: 4, tags: new Set(["chaotic"]) };
	const lines = [0,1,2,3,4].map(f => row(f, f > 2 ? 10 : 0));
	const actual = trace([...lines, "f3 late gone", "f4 late gone", "e4 touch floor"], 4);
	const ref = clocked(trace([0,1,2,3,4].map(f => row(f)),4), Array(4).fill(1/120));
	const result = compare(scene, actual, [ref,ref]);
	assert.equal(result.alignment.lastGridFrame, 2);
	assert.equal(result.alignment.rEngine.tailEvents, 1);
	assert.equal(result.items.cube.outcome.rEngine.moved, false);
	assert.equal(result.items.late, undefined);
	assert.deepEqual(result.alignment.rEngine.unassessedItems, ["late"]);
	assert.equal(result.status, "error");
	assert.equal(result.assessedStatus, "exact");
	const unavailable = { ...ref, motionClock: { source: "unavailable" } };
	assert.equal(compare(scene,actual,[unavailable,unavailable]).alignment.lastGridFrame, 0);
	const control = trace(["n0 parts 0"],4);
	assert.equal(compare(scene,control,[clocked(control,Array(4).fill(1/120))]).status, "exact");
	const pastMidpoint = clocked(trace([row(0), "f1 cube gone", "f2 cube gone", "f3 cube gone", "f4 cube gone"],4), Array(4).fill(1/30));
	const transition = prepareTimeComparison(4, actual, [pastMidpoint]);
	assert.equal(transition.summary.takes[0].uncertainLifecycleSamples, 1);
	assert.equal(transition.takes[0].items.get("cube").rows.get(2), null);
});

test("event intervals preserve multiplicity and offsets while notes retain their authored PH", () => {
	const scene = { ...s, frames: 4 };
	const a = trace(["e1 touch floor","e3 touch floor","n1 action yes"],4);
	const b = trace(["e1 touch floor","e2 touch floor","n1 action yes"],4);
	const ref = clocked(b,[1/30,1/60,1/60,1/60]);
	const result = compare(scene,a,[ref,ref]);
	assert.equal(result.status,"within-spread");
	assert.equal(result.events.matched,2);
	assert.deepEqual(result.eventDetails[0].offsetSeconds[0],[-2/60,1/60]);
	assert.deepEqual(result.notes,[]);
	const adjacent = clocked(trace(["e2 touch floor"],4), Array(4).fill(1/60));
	const missed = compare(scene,trace(["e1 touch floor"],4),[adjacent,adjacent]);
	assert.equal(missed.first.field,"event interval (seconds)");
	const omitted = compare(scene,trace(["e3 touch floor","n2 action yes"],4),[ref,ref]);
	assert.equal(omitted.events.missing,1);
	const crossing = clocked(trace(["e2 touch floor"],4),[3/60,2/60,1/60,1/60]);
	const boundary = compare(scene,trace(["e4 touch floor"],4),[crossing,crossing]);
	assert.equal(boundary.events.extra,0);
	assert.equal(boundary.alignment.takes[0].boundaryEvents,1);
	const disjoint = compare(scene,trace(["e1 touch floor"],4),[crossing,crossing]);
	assert.equal(disjoint.events.extra,1);
	assert.deepEqual(disjoint.eventDetails[0].extra,[1]);
	assert.equal(disjoint.status,"diverged");
	const late = compare(scene,trace(["e4 touch floor"],4),[clocked(trace(["e1 touch floor"],4),Array(4).fill(1/60))]);
	assert.equal(late.first.frame,1);
	assert.deepEqual(late.first.sourceFrames,{rEngine:4,roblox:[1]});
	const repeated = clocked(trace(["e1 touch floor","e3 touch floor"],4),[0.75,0.75,2,1.5].map(t=>t/60));
	const best = compare(scene,trace(["e2 touch floor"],4),[repeated,repeated]);
	assert.deepEqual(best.eventDetails[0].missing,[0.75]);
	assert.ok(best.eventDetails[0].offsetSeconds[0][0] <= 0 && best.eventDetails[0].offsetSeconds[0][1] >= 0);
});

test("untimed checkpoints and late registrations remain diagnostics until the clock is known", () => {
	const scene={...s,frames:4}, a=trace(["n0 ok 1","n4 end 8","f4 thing gone"],4);
	const ref={...trace(["n0 ok 1","n4 end 2","h4 thing gone"],4),motionClock:{source:"unavailable"}};
	const result=compare(scene,a,[ref,ref]);
	assert.equal(result.status,"error");
	assert.equal(result.first,null);
	assert.equal(result.notes[0].scope,"authored checkpoint outside shared time");
	assert.deepEqual(result.alignment.unassessedNoteFrames,[4]);
});

test("legacy motion uses only a complete series tied to its own role, clock and original aggregate", () => {
	const record = { trace:0, timing:{ from:1, wall:12, simulated:9 } };
	const timed = { role:"server", clock:"normal", timing:{ ...record.timing, series:[[1,10,1/60],[2,11,1/60]] } };
	const truth = { columns:[], traces:[{items:[],events:[],notes:[]}], takes:[{server:record}], timingTakes:[{server:timed}] };
	assert.equal(decode(s,truth,"server")[0].motionClock.source, "matched motion timing");
	for (const changed of [{role:"client"}, {clock:"frame"}, {timing:{...timed.timing,wall:13}}, {timing:{...timed.timing,series:[[2,11,1/60]]}}]) {
		assert.equal(decode(s,{...truth,timingTakes:[{server:{...timed,...changed}}]},"server")[0].motionClock.source, "unavailable");
	}
	const ambiguous = { ...timed, timing:{...timed.timing,series:[[1,10,1/30],[2,11,1/30]]} };
	assert.equal(decode(s,{...truth,timingTakes:[{server:timed},{server:ambiguous}]},"server")[0].motionClock.source, "unavailable");
	assert.throws(() => decode(s,{...truth,columns:[1/30],takes:[{server:{...record,clock:"frame",cadence:{dtColumn:0}}}]},"server"),/conflicts/);
});

test("short-lived bodies between two r-engine samples cannot certify a match", () => {
	const scene={...s,frames:4}, actual=trace([1,2,3,4].map(f=>"f"+f+" cube gone"),4);
	const native=clocked(trace([row(1),"f2 cube gone","f3 cube gone","f4 cube gone"],4),[0.25,0.25,0.5,3].map(f=>f/60));
	const result=compare(scene,actual,[native,native]);
	assert.equal(result.status,"error");
	assert.deepEqual(result.alignment.takes[0].unsampledRuns,[["cube",1,1,"present"]]);
});

test("r-engine timings use one worker and retain observed ratios when host load prevents comparison", () => {
	const previous = process.env.RAYON_NUM_THREADS;
	try {
		process.env.RAYON_NUM_THREADS = "4";
		const { value, host } = measureREngine(() => process.env.RAYON_NUM_THREADS);
		assert.equal(value, "1");
		assert.equal(host.workers, 1);
		assert.ok(host.schedulerStart.mode && host.schedulerEnd.mode);
		assert.equal(process.env.RAYON_NUM_THREADS, "4");
		assert.throws(() => measureREngine(() => { throw new Error("failed timing"); }), /failed timing/);
		assert.equal(process.env.RAYON_NUM_THREADS, "4");
	} finally {
		if (previous === undefined) delete process.env.RAYON_NUM_THREADS;
		else process.env.RAYON_NUM_THREADS = previous;
	}
	const sample = (cpuBusyPercent, mode = "active") => ({ host: { workers: 1, cpuBusyPercent,
		schedulerStart: { mode, interacting: true }, schedulerEnd: { mode, interacting: false } } });
	const clean = qualifyTiming({ ratio: 0.25 }, timingHost([sample(32), sample(74.99)]));
	const busy = qualifyTiming({ ratio: 123.4 }, timingHost([sample(19), sample(75)]));
	assert.equal(clean.ratio, 0.25);
	assert.deepEqual(clean.host.cpuBusyRange, [32, 74.99]);
	assert.equal(busy.ratio, null);
	assert.equal(busy.observedRatio, 123.4);
	assert.equal(timingFlag(busy), "High host load (75% CPU)");
	assert.equal(timingHost([sample(null)]).status, "unrecorded");
	assert.equal(timingHost([sample(15, "unknown")]).status, "unrecorded");
	// On a reserved core the core decides, whatever the host load.
	const onLane = quiet => ({ host: { ...sample(100).host, clock: { ghz: 4.5, referenceGhz: 5, scale: 0.9 }, lane: { reserved: true, quiet, run: "24",
		runInterruptPct: quiet ? 0.1 : 3.2, siblingBusyPct: 0.4, coreGhz: { run: 4.5 } } } });
	// 100 ms at 4.5 GHz is the work of 90 ms at the 5 GHz reference clock. The measured time stays the time; the
	// restated one goes beside it, and only when every run has a clock reading.
	const timed = host => ({ wall: { server: 100 }, simulated: 1, host });
	assert.ok(Math.abs(atReferenceClock([timed(onLane(true).host), timed(onLane(true).host)], t => t.wall.server / t.simulated) - 90) < 1e-9);
	assert.equal(atReferenceClock([timed(onLane(true).host), timed(sample(20).host)], t => t.wall.server), null);
	assert.equal(atReferenceClock([], t => t.wall.server), null);
	assert.deepEqual(timingHost([onLane(true)]).lane.clockGhz, [4.5, 4.5]);
	const clockless = timingHost([onLane(true), { host: { ...onLane(true).host, clock: undefined } }]);
	assert.equal(clockless.status, "comparable", "a measured time needs no clock reading");
	assert.equal(clockless.lane.clockGhz, null);
	assert.equal(qualifyTiming({ ratio: 0.5 }, timingHost([onLane(true), onLane(true)])).ratio, 0.5);
	const laneBusy = qualifyTiming({ ratio: 0.5 }, timingHost([onLane(true), onLane(false)]));
	assert.equal(laneBusy.ratio, null);
	assert.equal(timingFlag(laneBusy), "Reserved core not quiet (3.2% interrupts, 0.4% other work on its sibling)");
	assert.equal(timingHost([onLane(true), sample(100)]).status, "heavy-load");
	const loose = { host: { ...sample(100).host, lane: { reserved: false, quiet: true } } };
	assert.equal(timingFlag(qualifyTiming({ ratio: 1 }, timingHost([loose]))), "High host load (100% CPU, timing lane not reserved)");
	const unrecorded = qualifyTiming({ ratio: 51 }, timingHost([]));
	assert.equal(unrecorded.ratio, null);
	const report = markdown({ totals: { exact: 3, diverged: 0, "within-spread": 0, error: 0 },
		rows: [clean, busy, unrecorded].map((perf, i) => ({ name: "test/" + i, status: "exact", perf })) });
	assert.match(report, /1 comparable single-worker timing/);
	assert.match(report, /High host load \(75% CPU\)/);
	assert.match(report, /Host conditions unavailable/);
	assert.doesNotMatch(report, /123\.4|\b51\b/);
});

test("a configured scheduler reports both ends of a run and rejects a stale status", t => {
	const file = path.resolve("test-scheduler-status.json");
	const read = fs.readFileSync.bind(fs), stat = fs.statSync.bind(fs);
	let state = { mode: "active", interacting: true }, updated = Date.now();
	t.mock.method(fs, "statSync", (f, ...args) => f === file ? { mtimeMs: updated } : stat(f, ...args));
	t.mock.method(fs, "readFileSync", (f, ...args) => f === file ? JSON.stringify(state) : read(f, ...args));
	const previous = process.env.R_ENGINE_PHYSICS_HOST_STATUS;
	process.env.R_ENGINE_PHYSICS_HOST_STATUS = file;
	try {
		const { host } = measureREngine(() => { state = { mode: "idle", interacting: false }; });
		assert.deepEqual(host.schedulerStart, { mode: "active", interacting: true });
		assert.deepEqual(host.schedulerEnd, { mode: "idle", interacting: false });
		assert.deepEqual(timingHost([{ host }]).schedulerModes, ["active", "idle"]);
		updated -= 60_000;
		assert.equal(measureREngine(() => {}).host.schedulerStart.mode, "unknown");
	} finally {
		if (previous === undefined) delete process.env.R_ENGINE_PHYSICS_HOST_STATUS;
		else process.env.R_ENGINE_PHYSICS_HOST_STATUS = previous;
	}
});

test("positive and negative zero retain their signs in constant and changing trace columns", () => {
	const scene = { ...s, frames: 5 };
	const captures = [["0", "-0", "-0", "-0", "0", "-0"], ["-0", "0", "0", "0", "-0", "0"]].map(values => {
		const samples = values.flatMap((x, i) => [
			row(i, x), row(i, "-0").replace("cube", "constant-negative"), row(i).replace("cube", "constant-positive"),
		]);
		return { studio, hash: s.hash, preludeHash, sides: { server: lines([...samples, "n1 label __r_engine_negative_zero__"]) } };
	});
	const original = fixture(scene, captures);
	const stored = expandFixture(JSON.parse(serializeFixture(original)));
	assert.deepStrictEqual(stored, original);
	for (const [i, take] of decode(scene, stored, "server").entries()) {
		const measured = parseTrace(captures[i].sides.server, scene.frames);
		for (const [name, item] of measured.items) assert.deepStrictEqual([...take.items.get(name).rows], [...item.rows]);
		assert.deepStrictEqual(take.notes, measured.notes);
	}
	// Takes whose creation tables share strings and rows store each list once and expand to the same tables.
	const table = (time, rows = [[1,1,0,1,1,2],[1,3,0,1,1,2]]) => [["Part", "Floor"], [time], rows];
	const tables = [table("1.5"), table("2.5"), table("3.5", [[1,1,0,1,1,2]])];
	const takes = [...original.takes, original.takes[0]];
	const withCreation = { ...original, takes: takes.map((take, i) => ({ ...take, server: { ...take.server, creation: { allocations: 2, table: tables[i] } } })) };
	const shared = JSON.parse(serializeFixture(withCreation));
	assert.equal(shared.creationParts.length, 3);
	assert.deepStrictEqual(shared.takes.map(t => t.server.creation.table), [[0, ["1.5"], 1], [0, ["2.5"], 1], [0, ["3.5"], 2]]);
	assert.deepStrictEqual(expandFixture(shared), withCreation);
	assert.throws(() => expandFixture({ ...shared, creationParts: [["Part"]] }), /shared creation table index/);
});

test("restoring signed zeros requires the original take order, event payloads and role", () => {
	const raw = (x, note = "0") => ({ studio, hash: s.hash, preludeHash,
		sides: { server: lines([...cube(x), "n1 value " + note, "e1 touched " + note]) } });
	const prior = fixture(s, [raw(0), raw(2)]);
	const signed = fixture(s, [raw("-0"), raw(2)]);
	assert.equal(matchingRecording(s, prior, [signed]), signed);
	const legacy = structuredClone(prior);
	for (const take of legacy.takes) { delete take.server.clock; delete take.server.role; }
	assert.equal(matchingRecording(s, legacy, [signed]), signed);
	assert.equal(matchingRecording(s, signed, [signed]), null);
	assert.throws(() => matchingRecording(s, prior, [prior, signed]), /more than one raw/);
	for (const raws of [[raw(2), raw(0)], [raw(1), raw(2)], [raw(0, "-0"), raw(2)],
		[{ ...raw(0), roles: { server: "another role" } }, raw(2)]])
		assert.throws(() => matchingRecording(s, prior, [fixture(s, raws)]), /no raw take set/);
});

test("raw sessions and archived fixtures of the frame-clock prelude are found as its fixtures are", async () => {
	const cache = fs.mkdtempSync(path.join(os.tmpdir(), "raw-sessions-"));
	const scene = { ...s, name: "test/raw-sessions", hash: "raw-sessions" };
	try {
		const raw = x => ({ studio, hash: scene.hash, preludeHash: frameClockPreludeHash, sides: { server: lines(cube(x)) } });
		const session = path.join(cache, studio, scene.hash, frameClockPreludeHash, "one");
		fs.mkdirSync(session, { recursive: true });
		for (const [i, x] of [1, 3].entries()) fs.writeFileSync(path.join(session, i + ".json"), JSON.stringify(raw(x)));
		assert.deepEqual(rawSessions(scene, cache), [], "an unfinished session");
		fs.writeFileSync(path.join(session, "complete.json"), JSON.stringify({ count: 2 }));
		assert.deepEqual(rawSessions(scene, cache), ["one"]);
		const kept = fixture(scene, [raw(1), raw(3)]);
		assert.equal(kept.preludeHash, frameClockPreludeHash, "a fixture names its captures' prelude");
		assert.equal(staleTruth(scene, kept), null);
		assert.throws(() => fixture(scene, [raw(1), { ...raw(3), preludeHash }]), /same prelude/);
		assert.throws(() => fixture(scene, [raw(1), { ...raw(3), preludeHash: "other" }]), /same prelude|keys differ/);
		// (restore finds the session: with nothing to change in the fixture it says so instead of asking for another cache)
		const file = path.join(here, "expected", scene.name + ".json");
		const read = fs.readFileSync, given = serializeFixture(kept);
		fs.readFileSync = (at, ...rest) => at === file ? given : read(at, ...rest);
		try { assert.equal(restoreStoredCapture(scene, cache, 2), false); }
		finally { fs.readFileSync = read; }
	} finally { fs.rmSync(cache, { recursive: true, force: true }); }
});

test("restoring a legacy timing aggregate checks the separately saved PH frames", () => {
	const raw = { studio, hash: s.hash, preludeHash, sides: { server: lines([
		...cube(0), "PH-PERF 1 0.001 0.016 unavailable", "PH-PERF 2 0.002 0.017 unavailable",
	]) + "\nPH-TIME 0.003 0.033 2" } };
	const measured = fixture(s, [raw, raw]);
	const old = structuredClone(measured);
	old.timingTakes = structuredClone(timingTakes(old));
	for (const take of old.takes) delete take.server.timing.series;
	assert.equal(matchingRecording(s, old, [measured]), null);
	const different = structuredClone(measured);
	different.takes[0].server.timing.series[0][1]++;
	assert.throws(() => matchingRecording(s, old, [different]), /no raw take set/);
});

test("complete frames, finite values and a counted footer are required", () => {
	assert.throws(() => parseTrace(row(0), 2), /footer/);
	assert.throws(() => trace([row(0), row(2)]), /missing/);
	assert.throws(() => trace([row(0), row(0), row(2)]), /duplicate/);
	assert.throws(() => trace([row(0), row(1).replace("0 0", "nan 0"), row(2)]), /finite/);
	assert.throws(() => trace(["PH-PERF 1 0.001 0.016 unavailable", ...cube(1)]), /performance/);
});

test("float rounding, quaternion sign, spread and the first divergent quantity", () => {
	const a = trace(cube(1)), b = trace(cube(3));
	assert.equal(compare(s, trace([row(0), row(1, 1 + 2 ** -23, -1), row(2, 1)]), [a,a]).status, "exact");
	assert.equal(compare(s, trace(cube(2)), [a,b]).status, "within-spread");
	const result = compare(s, trace(cube(4)), [a,b]);
	assert.equal(result.status, "diverged");
	assert.equal(result.first.frame, 1);
	assert.equal(result.items.cube.max.position, 3);
	assert.equal(result.items.cube.final.position, 3);
	assert.equal(result.items.cube.spread.position, 2);
});

test("component peaks keep the signed excess and the ordered Studio values at that frame", () => {
	const a = trace([row(0), row(1, 100), row(2, 1)]);
	const b = trace([row(0), row(1, -100), row(2, 2)]);
	const actual = trace([row(0), row(1, 101), row(2, -2)]);
	const item = compare(s, actual, [a,b]).items.cube;
	assert.deepEqual(item.componentExcess, { px: { frame: 2, component: "px", excess: -3, rEngine: -2, roblox: [1, 2] } });
	assert.deepEqual(compare(s, a, [a,b]).items.cube.componentExcess, {});
});

test("untagged towers compare the observed classes and count toppled and standing takes", () => {
	const scene = { ...s, frames: 3 };
	function tower(y, detour = 0) {
		const samples = [];
		for (let f = 0; f <= 3; f++) {
			samples.push(`f${f} base 0 1 0 0 0 0 1 0 0 0 0 0 0`);
			samples.push(`f${f} crown ${f === 1 ? detour : 0} ${f === 0 ? 19 : y} 0 0 0 0 1 0 0 0 0 0 0`);
		}
		return trace([...samples, "n3 base-height 1", "n3 top-height " + y], scene.frames);
	}
	const refs = [tower(1), tower(18.4), tower(18.6)];
	const r = compare(scene, tower(18.5, 90), refs);
	assert.equal(r.status, "within-spread");
	assert.equal(r.items.crown.trajectoryFirstFrame, 1);
	assert.equal(r.outcomeDistribution.rEngineClass, "standing");
	assert.deepEqual(r.outcomeDistribution.classes.map(c => [c.label,c.takes]), [["toppled",[1]],["standing",[2,3]]]);
	assert.equal(r.outcomeDistribution.targetTakes, 21);
	assert.equal(r.outcomeDistribution.needsMoreTakes, true);
	assert.equal(compare(scene, tower(9), refs).status, "diverged");
});

test("outcome scoring rejects an unobserved combination and handles different paths to one endpoint", () => {
	function bodies(x,y) {
		const first = [row(0), row(1,x), row(2,x)], second = [row(0),row(1,y),row(2,y)];
		return trace([...first, ...second.map(v => v.replace("cube", "other"))]);
	}
	const split = compare(s, bodies(10,10), [bodies(0,10), bodies(10,0)]);
	assert.equal(split.status, "diverged");
	assert.equal(split.outcomeDistribution.rEngineClass, null);
	const path = x => trace([row(0), row(1,x), row(2,0)]);
	const end = compare(s, path(6), [path(-8),path(8)]);
	assert.equal(end.status, "exact");
	assert.equal(end.outcomeDistribution.reason, "trajectory spread");
	assert.equal(end.outcomeDistribution.matchesObservedOutcomes, true);
	assert.equal(compare(s, path(6), [path(0),path(0)]).status, "diverged");
});

test("events preserve multiplicity and align an omitted early firing", () => {
	const part = cube(0);
	const a = trace([...part, "e0 touch floor", "e2 touch floor"]);
	const b = trace([...part, "e2 touch floor", "e2 touch wall"]);
	const result = compare(s, b, [a,a]);
	assert.deepEqual(result.events, { matched: 1, missing: 1, extra: 1 });
	assert.equal(result.first.frame, 0);
	assert.deepEqual(result.eventDetails.find(e => e.value === "floor").offsets, [0]);
	const mid = trace([...part, "e1 touch floor"]);
	assert.equal(compare(s, mid, [trace([...part, "e0 touch floor"]), trace([...part, "e2 touch floor"])]).status, "within-spread");
	const clock = dt => trace([...part, "e1 clock 1 " + dt]);
	assert.equal(compare(s, clock(0.016), [clock(0.015), clock(0.017)]).status, "within-spread");
	assert.equal(compare(s, clock(0.018), [clock(0.015), clock(0.017)]).first.field, "event payload");
});

test("same-frame events compare as a multiset only where Roblox's takes disagree on their order", () => {
	const ended = (...ids) => trace([...cube(0), ...ids.map(id => `e2 ended ${id}`)]);
	const varied = [ended(1, 2, 6), ended(6, 1, 2)];
	const any = compare(s, ended(2, 6, 1), varied);
	assert.notEqual(any.status, "diverged");
	assert.deepEqual(any.events, { matched: 3, missing: 0, extra: 0 });
	const other = compare(s, ended(2, 6, 7), varied);
	assert.equal(other.status, "diverged");
	assert.equal(other.first.field, "event payload");
	const fixed = compare(s, ended(1, 2, 6), [ended(6, 1, 2), ended(6, 1, 2)]);
	assert.equal(fixed.status, "diverged");
	assert.equal(fixed.first.field, "event payload");
});

test("a missing note, extra part or humanoid state difference cannot pass", () => {
	const a = trace([...cube(0), "n1 grounded true"]);
	assert.equal(compare(s, trace(cube(0)), [a,a]).status, "diverged");
	const h = value => trace([0,1,2].map(n => `h${n} rig ${value} Air 0 0 0 false`));
	assert.equal(compare(s, h("Jumping"), [h("Running"),h("Running")]).first.field, "humanoid");
	assert.equal(compare(s, trace(cube(0)), [h("Running"),h("Running")]).status, "diverged");
	const control = ["n0 control ready"];
	const notes = compare(s, trace([...control, "n1 value 4"]), [trace(control), trace([...control, "n1 value 2"])]);
	assert.equal(notes.max.position, null);
	assert.deepEqual(notes.first.roblox, [null, "2"]);
});

test("chaotic scenes compare movement, final positions, settling and speed statistics", () => {
	const scene = { ...s, frames: 8, tags: new Set(["chaotic"]) };
	const path = (x, last = 0) => trace(Array.from({ length: 9 }, (_, i) => row(i, i === 1 ? x : i === 8 ? last : 0)), 8);
	const a = path(1);
	const sameOutcome = compare(scene, path(-1), [a,a]);
	assert.equal(sameOutcome.status, "exact");
	assert.equal(sameOutcome.items.cube.firstFrame, null);
	assert.equal(sameOutcome.items.cube.trajectoryFirstFrame, 1);
	assert.equal(compare(scene, path(0), [a,a]).status, "diverged");
	assert.equal(compare(scene, path(-1, 2), [a,a]).first.frame, 8);
	const gone = x => trace([row(0), row(1, x), ...Array.from({ length: 7 }, (_, i) => `f${i + 2} cube gone`)], 8);
	const differentMovement = compare(scene, gone(2), [gone(0),gone(0)]);
	assert.equal(differentMovement.first.field, "moved");
	assert.equal(differentMovement.items.cube.firstFrame, 8);
});

test("compact fixtures round trip distinct takes, disappearances, late traces and events", () => {
	const a = [...cube(1), "f1 late gone", "f2 late gone", "n2 result true", "e1 touch floor"];
	const b = [...cube(2), "f1 late gone", "f2 late gone", "n2 result false"];
	const raw = arr => ({ studio, preludeHash, hash: s.hash, sides: { server: lines(arr) } });
	const data = fixture(s, [raw(a),raw(b),raw(a)]);
	assert.equal(data.traces.length, 2);
	const [first, second] = decode(s, JSON.parse(JSON.stringify(data)), "server");
	for (const [original, stored] of [[trace(a),first], [trace(b),second]]) {
		for (const key of ["items","events","notes"]) assert.deepEqual(stored[key], original[key]);
	}
	assert.throws(() => fixture(s, [raw(a), {...raw(b), hash:"old"}]), /keys differ/);
	const large = { ...data, columns: [...data.columns, Array.from({ length: 24000 }, (_, i) => i), "Running"] };
	const saved = JSON.parse(serializeFixture(large));
	assert.equal(saved.columns.at(-1), "Running");
	assert.equal(saved.columns.at(-2), null);
	assert.deepEqual(expandFixture(saved), large);
	assert.throws(() => expandFixture({ ...saved, columns: [] }), /numeric truth/);
});

test("CI protects earlier matches and rejects a failed capture of a known gap", () => {
	const known = { matched: ["flight"], gaps: { drop: "contact" } };
	assert.equal(regression({ name: "flight", status: "diverged" }, known, false), true);
	assert.equal(regression({ name: "drop", status: "error", error: "stale truth" }, known, true), true);
	assert.equal(regression({ name: "drop", status: "diverged" }, known, true), false);
	assert.equal(regression({ name: "new", status: "diverged" }, known, true), false);
	assert.equal(regression({ name: "scored", status: "diverged" }, known, true, true), true);
	assert.equal(regression({ name: "new", status: "error", error: "stale truth" }, known, true), true);
	assert.equal(regression({ name: "new", status: "diverged" }, known, false), false);
});

test("refreshing the full scoreboard protects previous matches and promotes fixed gaps", () => {
	const known = { matched: ["old"], gaps: { fixed: "old difference", missing: "known gap" } };
	const first = { side: "server", label: "box", frame: 2, field: "rotation" };
	const previous = { rows: [{ name: "prior", status: "exact" }] };
	const rows = [{ name: "old", status: "diverged", first }, { name: "prior", status: "error" },
		{ name: "fixed", status: "within-spread" }, { name: "missing", status: "error" },
		{ name: "fresh", status: "diverged", first }];
	const next = updateKnown(known, previous, rows);
	assert.deepEqual(next, { matched: ["fixed", "old", "prior"], gaps: { fresh: "server box differs at frame 2 (rotation).", missing: "known gap" } });
	assert.equal(regression(rows[0], next, true), true);
});

test("the native timing window excludes setup and settling, and counts skipped steps", () => {
	const tagged = { ...s, tags: new Set(["perf"]) };
	assert.deepEqual(timingSelection([s, tagged], true), [s, tagged]);
	assert.deepEqual(timingSelection([s, tagged], false), [tagged]);
	const untimed = { hash: s.hash, preludeHash, studio, sides: { server: lines(cube(0)) } };
	assert.equal(timingTakes(fixture(s, [untimed, untimed])).length, 0);
	const timed = { ...untimed, mode: "timing", clock: "normal", roles: { server: "server" },
		cadence: { server: { dt: [0.016,0.017], wall: [0,0.020] } }, sides: { server: lines([
			...cube(0), "PH-PERF 1 0.001 0.016 unavailable", "PH-PERF 2 0.002 0.017 unavailable",
		]) + "\nPH-TIME 0.003 0.033 2" } };
	const kept = timingTakes(fixture(s, [timed, timed]));
	assert.equal(kept.length, 2);
	assert.equal(kept[0].server.clock, "normal");
	assert.equal(kept[0].server.timing.simulated, 0.033);
	assert.deepEqual(kept[0].server.timing.series, [[1,1_000_000,0.016],[2,2_000_000,0.017]]);
	const scene = { ...s, frames: 4, perfFrom: 3 };
	const summary = { fps: 60, output: [
		{ kind: "print", message: "PH-FRAME 3", time: 24 / 60 }, { kind: "print", message: "PH-FRAME 4", time: 25 / 60 },
	], physicsTiming: { frames: [22,23,24,25].map(frame => ({ frame, dt: 1 / 60, wallNs: frame, skipped: frame === 23 })) } };
	const sample = timingWindow(scene, summary);
	assert.deepEqual([sample.first, sample.last, sample.frames, sample.skipped], [23,24,2,1]);
	assert.deepEqual(sample.series, [[3,23,1/60],[4,24,1/60]]);
	assert.equal(sample.wall.server, 47 / 1e6);
	assert.equal(sample.simulated, 2 / 60);
	const paired = { ...summary, output: [
		{ kind: "print", side: "server", message: "PH-FRAME 3", time: 23 / 60 },
		{ kind: "print", side: "server", message: "PH-FRAME 4", time: 24 / 60 },
		...summary.output.map(e => ({ ...e, side: "client" })),
	] };
	const loop = { ...scene, context: "loopback" };
	assert.equal(timingWindow(loop, paired, "client").wall.client, 47 / 1e6);
	assert.equal(timingWindow(loop, paired, "server").wall.server, 45 / 1e6);
	summary.physicsTiming.frames.splice(1,1);
	assert.throws(() => timingWindow(scene, summary), /incomplete/);
	const captured = lines(["n0 control 0", "PH-PERF 3 0.001 0.016 0.001 0 0 60", "PH-PERF 4 0.001 0.016 0.001 0 1 60"]) + "\nPH-TIME 0.002 0.032 2";
	assert.equal(parseTrace(captured, 4, 3).timing.from, 3);
	assert.throws(() => parseTrace(captured, 4, 1));
});

test("a timed comparison asks for an engine that times its physics", () => {
	const take = { server: { clock: "normal", timing: { simulated: 1 / 30, wall: 0.001, series: [[1, 1, 1 / 60], [2, 1, 1 / 60]] } } };
	assert.throws(() => performance({ ...s, perfFrom: 1 }, { takes: [], timingTakes: [take, take] }, process.execPath, os.tmpdir(), []), /Use an r-engine release with per-frame server physics timing/);
});

test("--previous names a board to compare with and --explained its regressions; no other option goes unread", () => {
	assert.equal(options(["run", "seed/ball-drop", "--previous", "before"]).previous, "before");
	assert.throws(() => options(["run", "seed/ball-drop", "--explained", "why.txt"]), /--explained <file> with --previous/);
	assert.throws(() => options(["run", "--workers", "1"]), /Invalid or incomplete option --workers/);
});

test("cohorts align by PH frame and normalize each measured window by its own simulated time", () => {
	assert.deepEqual(cohortRanges("rest@2-3,6-8", 2, 8), [
		{ label: "rest", first: 2, last: 3 }, { label: "6-8", first: 6, last: 8 },
	]);
	for (const bad of ["1-2,2-3", "0-2", "7-9", "2-1"])
		assert.throws(() => cohortRanges(bad, 1, 8), /cohorts/);
	const series = [[1,9_000_000,0.10],[2,1_000_000,0.02],[3,2_000_000,0.03]];
	assert.deepEqual(windowRate(series, 2, 3), { wallNs: 3_000_000, dt: 0.05, msPerSecond: 60 });
	assert.throws(() => windowRate(series, 2, 4), /missing PH timing/);
	assert.throws(() => windowRate([[2,1,0],[3,1,0.01]], 2, 3), /invalid timing/);
});

test("stored timing triples round trip without pose columns and reject a broken window", () => {
	const series = Array.from({ length: 240 }, (_, i) => [51+i, 300+(i%17)*100, 0.0166666675]);
	const take = { server: { timing: { frames: 240, from: 51, series } } };
	const raw = { format: 1, columns: [], takes: [take, take], timingTakes: [take, take] };
	const disk = JSON.parse(serializeFixture(raw));
	assert.equal(typeof disk.timingSeries, "string");
	assert.deepEqual(expandFixture(disk), raw);
	disk.takes[0].server.timing.from = 50;
	assert.throws(() => expandFixture(disk), /invalid packed PH/);
});

test("shared captures keep every PostSimulation delta and identify a slow take", () => {
	const atLimit = checkCadence([0.0166666675, 0.0333333351], [0, 0.05], 2);
	assert.deepEqual(atLimit.dt, [0.0166666675, 0.0333333351]);
	assert.equal(atLimit.slow, null);
	assert.equal(checkCadence([0.0375000015], [0.03], 1).slow.frame, 1);
	assert.equal(checkCadence([0.0166666675], [0.051], 1).slow.frame, 1);
	assert.throws(() => checkCadence([0.016], [0.016], 2), /deltas/);
	assert.throws(() => checkCadence([NaN], [0.016], 1), /invalid/);
});

test("the recorder skips repeated Heartbeats on each role's own game clock", t => {
	const script = `local workspace, signal = {}, {}
local game = {GetService = function() return {Heartbeat = signal} end}
${heartbeatWait}
local function check(events)
	local index = 0
	function signal:Wait()
		index += 1
		local event = events[index]
		workspace.DistributedGameTime = event[1]
		return event[2]
	end
	local previous
	for i, dt in {0.0166667, 0.0166666, 0.0166667} do
		local beat, now = waitHeartbeat(previous)
		assert(beat == dt and now == i / 60)
		previous = now
	end
	assert(index == #events)
end
check({{0, 0}, {1/60, .0166667}, {1/60, 0}, {1/60, .0166667}, {2/60, .0166666}, {3/60, .0166667}})
check({{1/60, .0166667}, {2/60, .0166666}, {2/60, 0}, {3/60, .0166667}})`;
	const exe = process.env.R_ENGINE_BIN || path.join(here, "../../target/release", process.platform === "win32" ? "r-engine.exe" : "r-engine");
	let run;
	if (fs.existsSync(exe)) {
		const dir = fs.mkdtempSync(path.join(os.tmpdir(), "r-engine-heartbeat-"));
		const file = path.join(dir, "clock.luau");
		try {
			fs.writeFileSync(file, script);
			run = spawnSync(exe, ["lune", file], { encoding: "utf8" });
		} finally {
			fs.rmSync(file, { force: true });
			fs.rmdirSync(dir);
		}
	} else {
		run = spawnSync("lune", ["run", "-"], { input: script, encoding: "utf8" });
		if (run.error?.code === "ENOENT") return t.skip("set R_ENGINE_BIN to a built r-engine or install Lune");
	}
	assert.ifError(run.error);
	assert.equal(run.status, 0, run.stderr || run.stdout);
});

test("chunked parseTrace and direct scenario lookup match synchronous paths", async () => {
	const rawLines = [
		"f0 cube 0 -0 1 0 0 0 1 1.5e-2 -2.25 0 0 0 0",
		"f1 cube 1 0 -0 0 0 0 1 0 0 0 0 0 0",
		"f2 cube gone",
		"n1 note 42",
		"e2 touch floor",
		"PH-END 5",
	];
	const joined = parseTrace(rawLines.join("\n"), 2);
	const chunked = parseTrace([rawLines.slice(0, 2).join("\n"), rawLines.slice(2).join("\n")], 2);
	assert.deepStrictEqual([...chunked.items.get("cube").rows], [...joined.items.get("cube").rows]);
	assert.deepStrictEqual(chunked.notes, joined.notes);
	assert.deepStrictEqual(chunked.events, joined.events);
	const prefixed = parseTrace([
		"client> f0 ignore 0 0 0 0 0 0 1 0 0 0 0 0 0\n" + rawLines.slice(0, 3).map(l => "server> " + l).join("\n"),
		rawLines.slice(3).map(l => "server> " + l).join("\n"),
	], 2, 1, "server> ");
	assert.deepStrictEqual([...prefixed.items.get("cube").rows], [...joined.items.get("cube").rows]);
	assert.throws(() => parseTrace(["f0 cube 0 0 0 0 0 0 1 0 0 0 0 0 0 99", "PH-END 1"], 0), /invalid f sample/);
	assert.throws(() => parseTrace(["f0 cube 0 0 0 0 0 0 0 0 0 0 0 0 0", "PH-END 1"], 0), /quaternion/);

	const syncAll = scenarios();
	const asyncAll = await scenariosAsync();
	assert.deepStrictEqual(asyncAll, syncAll);
	const directOne = scenariosDirect(["seed/ball-drop"]);
	assert.deepStrictEqual(directOne, syncAll.filter(x => x.name === "seed/ball-drop"));
	const directGroup = scenariosDirect(["seed"]);
	assert.deepStrictEqual(directGroup, syncAll.filter(x => x.name.startsWith("seed/")));
	assert.equal(scenariosDirect(["ball-drop"]), null);
});

test("a witness step count every take agrees on and r-engine misses is a divergence", () => {
	const clock = ticks => ({ motionClock: { source: "measured fine steps", ticks } });
	const takes = [clock([6,4,4,4]), clock([6,4,4,4])];
	assert.deepEqual(clockDivergence(clock([6,0,0,0]), takes), { frame: 2, label: "physics clock", field: "witness steps", rEngine: 0, roblox: [4,4] });
	// PH1 holds the creation phase's birth ticks; unknown or disputed frames prove nothing.
	assert.equal(clockDivergence(clock([7,4,4,4]), takes), null);
	assert.equal(clockDivergence(clock([6,null,4,4]), takes), null);
	assert.equal(clockDivergence(clock([6,0,4,4]), [clock([6,4,4,4]), clock([6,0,4,4])]), null);
});

test("repeatable traces use binary32 spacing and physical absolute floors", () => {
	const u = spacing(16);
	assert.ok(close32(16, 16 + 8 * u));
	assert.ok(!close32(16, 16 + 9 * u));
	assert.ok(close32(5.99725437, 5.99725485));
	assert.ok(close32(0, 2.13e-13));
	assert.ok(!close32(0, 1.1e-6));
	const quarter = [0, Math.SQRT1_2, 0, Math.SQRT1_2];
	assert.equal(rotationExcess(8 * spacing(90), quarter, 0, quarter, 0), 0);
	assert.ok(rotationExcess(9 * spacing(90), quarter, 0, quarter, 0) > 0);
	const identity = [0,0,0,1];
	assert.equal(rotationExcess(1e-5, identity, 0, identity, 0), 0);
	assert.ok(rotationExcess(1.1e-5, identity, 0, identity, 0) > 0);
	const raw = [0, 1, 2].map(i => row(i, 0));
	const negative = trace(raw.map(line => line.replace("cube 0 ", "cube -0 ")));
	const native = trace(raw);
	const result = compare(s, negative, [native, native]);
	assert.equal(result.status, "exact");
	assert.equal(result.precision.bitExact, false);
	assert.equal(result.precision.maxUlp.position, 0);
	assert.equal(compare(s, native, [native, native]).precision.bitExact, true);
});

test("a measured DGT selects a replay even when the solver's observed impulse differs", () => {
	const native = {worldPhase: 1};
	const rEngine = {phaseVersion: 2, worldPhase: 1, phaseSource: "override", measuredWorldPhase: 1,
		measuredBirthTicks: 5, scheduleConfirmed: true};
	assert.ok(effectivePhase(rEngine, 7, native));
	assert.ok(!effectivePhase({...rEngine, measuredWorldPhase: 3}, 7, native));
	assert.ok(!effectivePhase({...rEngine, scheduleConfirmed: false}, 7, native));
});

test("setup yields replay the measured durations and require every intervening callback", () => {
	const witness = {setupPosts: 2, sceneDgt: "1", ph0: {distributedGameTime: String(1+8/240)}};
	assert.deepEqual(setupDeltas(witness, [1, 1+3/240, 1+8/240]), [Math.fround(3/240), Math.fround(5/240)]);
	assert.equal(setupDeltas(witness, [1]), null);
	assert.deepEqual(setupDeltas({setupPosts: 0}), []);
});

test("horizontal travel measures zero-gravity time, preserves a hold and leaves moving strides unresolved", () => {
	const ph0 = {p:[0,12,3],v:[15,0,0],g:0};
	const samples = [[.375,12,3,15,0,0,0,0,1/60,.025,1],[.375,12,3,15,0,0,0,0,1/60,.042,1],
		[.625,12,3,15,0,0,24,24,1/60,.059,1]];
	const make = values => ({version:2,sampleFormat:2,signal:"Heartbeat",sceneDgt:"0.008333333333",
		ph0,born:ph0,ph1:{...ph0,p:[.375,12,3]},setupPosts:0,preGravity:0,dt:1/60,
		samples:values.map(row=>row.join(",")).join(" ")});
	const witness = make(samples);
	const birth = birthMeasurement(witness);
	assert.equal(birth.verticalTicks,null);
	assert.equal(birth.horizontalBirthTicks,6);
	const measured = stepMeasurement(witness,3);
	assert.deepEqual(measured.ticks,[6,0,4]);
	assert.deepEqual(measured.horizontalOnly,[1,2,3]);
	assert.deepEqual(measured.integrations,[null,{fine:0,half:0,coarse:0,count:0},null]);
	assert.deepEqual(stepMeasurement(witness,3,null,false).ticks,[null,null,null]);
	for (const [component,value] of [[0,.395],[1,14],[2,4],[3,12],[4,2],[5,1],[10,0]]) {
		const bad = samples.map(r=>[...r]);
		bad[0][component] = value;
		assert.equal(stepMeasurement(make(bad),3).ticks[0],null);
	}
	const scene={...s,frames:3};
	const observed={...trace([0,1,2,3].map(f=>row(f)),3),motionClock:{source:"measured fine steps",ticks:measured.ticks,integrations:measured.integrations,horizontalFrames:measured.horizontalOnly}};
	const result=compare(scene,observed,[observed,observed]);
	assert.equal(result.alignment.coverage,"full");
	assert.equal(result.alignment.takes[0].physical.channel,"horizontal displacement");
	assert.deepEqual(result.alignment.takes[0].physical.unresolvedStrideFrames,[1,3]);
});

test("per-body histories retain binary64 signs and reject an altered recording", async () => {
	const {inspectBodyHistory,exportBodyFrames}=await import("./body-history.mjs");
	const zlib=await import("node:zlib");
	const bytes=Buffer.alloc(9+18*8);
	bytes.writeUInt32LE(1,4); bytes[8]=31;
	for(let i=0;i<18;i++)bytes.writeDoubleLE(i===1?-0:i===2?1+2**-40:i,9+8*i);
	const packed=zlib.zstdCompressSync(bytes).toString("base64");
	const history={version:1,parts:1,samples:2,changes:1,blocks:1,data:[packed]};
	const seen=[]; inspectBodyHistory(history,r=>seen.push(r.state));
	assert.equal(seen[0].position[2],1+2**-40);
	assert.ok(Object.is(seen[0].position[1],-0));
	assert.throws(()=>inspectBodyHistory({...history,sha256:"invalid"}),/checksum/);
	const dir=fs.mkdtempSync(path.join(os.tmpdir(),"physics-history-"));
	const take=path.join(dir,"take.json"),out=path.join(dir,"frames.ndjson");
	try {
		const witness={samples:"0,0,0,15,0,0,0,0,0.016,0.016,1",ph0:{g:0},
			creations:{strings:["Part","probe"],rows:[[1,1,0,1,1,2]]},bodyStates:history};
		const raw={nativeSession:"native",birth:{server:witness}};
		fs.writeFileSync(take,JSON.stringify(raw));
		exportBodyFrames(take,"probe",out);
		const bytes=fs.readFileSync(out,"utf8");
		assert.match(bytes,/"-0"/);
		assert.throws(()=>exportBodyFrames(take,"probe",out),/EEXIST/);
		assert.equal(fs.readFileSync(out,"utf8"),bytes);
		witness.bodyStates={...history,sha256:"altered"};
		fs.writeFileSync(take,JSON.stringify(raw));
		const bad=path.join(dir,"bad.ndjson");
		assert.throws(()=>exportBodyFrames(take,"probe",bad),/checksum/);
		assert.ok(!fs.existsSync(bad));
		assert.deepEqual(fs.readdirSync(dir).sort(),["frames.ndjson","take.json"]);
	} finally {
		for (const name of fs.readdirSync(dir)) fs.unlinkSync(path.join(dir,name));
		fs.rmdirSync(dir);
	}
});

test("only an acknowledged clock fills empty setup frames using its measured game-time grid", () => {
	const dt = Math.fround(1/60);
	const witness = {setupPosts:3, sceneDgt:"7", ph0:{distributedGameTime:String(7+3*dt)}};
	assert.equal(setupDeltas(witness, []), null);
	assert.deepEqual(setupDeltas(witness, [], true), [dt,dt,dt]);
	assert.deepEqual(setupDeltas({...witness, setupPosts:2}, [], true), [dt,dt,dt]);
	assert.equal(setupDeltas({...witness, setupPosts:1}, [], true), null);
	assert.equal(setupDeltas(witness, [7+dt/2], true), null);
	assert.deepEqual(setupDeltas({...witness, setupTimes:[7+dt,7+2*dt,7+3*dt]}), [dt,dt,dt]);
});

test("setup frames spent in part-making Async calls are attributed to each call and replayed after it", () => {
	const t0 = 7, dt = 1/60, at = n => String(t0 + n * dt);
	const witness = { setupPosts: 3, sceneDgt: at(0), setupTimes: [at(1), at(2), at(3)] };
	// Floor and BallHull enter before any frame passes; LHull returns at once, LPrecise three frames later.
	const strings = ["Part", "Floor", "MeshPart", "LHull", "BallHull", "LPrecise", "BallPrecise"];
	const times = [at(0), at(3)];
	const rows = [[1,1,0,1,1,2], [1,3,0,1,1,2], [2,1,0,1,1,5], [3,3,0,1,3,4], [2,3,0,1,1,5], [4,1,0,2,1,7], [5,3,0,2,3,6], [4,3,0,2,1,7]];
	assert.deepEqual(setupYields(witness, [strings, times, rows]), [0, 3]);
	assert.deepEqual(setupYields({ setupPosts: 0 }, null), []);
	// Frames spent anywhere but such a call (here before the first part) leave the setup unattributed.
	assert.equal(setupYields(witness, [strings, [at(0), at(2)], rows]), null);
	assert.equal(setupYields({ ...witness, setupTimes: undefined }, [strings, times, rows]), null);
	// A MeshPart made through a constructor is no Async call.
	assert.equal(setupYields(witness, [strings, times, [...rows.slice(0, 5), [5,2,0,2,3,6], ...rows.slice(5)]]), null);

	const scene = 'local a = AssetService:CreateMeshPartAsync(Content.fromObject(m), { CollisionFidelity = f })\nlocal ok, holed = pcall(plate.SubtractAsync, plate, { cutter })\nlocal u = x.y:UnionAsync()';
	assert.equal(setupYieldReplay(scene, [0, 0]), scene);
	const replay = setupYieldReplay(scene, [0, 3, 1]);
	assert.match(replay, /__PhysicsYields, __PhysicsCall = \{0, 3, 1\}, 0/);
	assert.match(replay, /local a = __PhysicsYielding\(AssetService\.CreateMeshPartAsync\)\(AssetService, Content\.fromObject\(m\)/);
	assert.match(replay, /pcall\(__PhysicsYielding\(plate\.SubtractAsync\), plate, \{ cutter \}\)/);
	assert.match(replay, /local u = __PhysicsYielding\(x\.y\.UnionAsync\)\(x\.y\)/);
});

test("packed fixture fields are lowercase base32 text that round-trips every byte", () => {
	for (const length of [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 31, 32, 33, 1000]) {
		const bytes = Buffer.from(Array.from({ length }, (_, i) => (i * 151 + 7) & 255));
		const text = base32(bytes);
		assert.match(text, /^[a-z2-7]*$/);
		assert.equal(text.length, Math.ceil(length * 8 / 5));
		assert.deepEqual(fromBase32(text), bytes);
	}
	assert.throws(() => fromBase32("A"), /invalid base32/);
	assert.throws(() => fromBase32("ab"), /invalid base32/);
	const raw = { format: 1, columns: [[1.5, 2.5, 3.5]], takes: [] };
	const stored = JSON.parse(serializeFixture(raw));
	assert.equal(stored.textEncoding, "base32");
	assert.match(stored.floatColumns, /^[a-z2-7]+$/);
	assert.deepEqual(expandFixture(stored), expandFixture(JSON.parse(serializeFixture(raw))));
	assert.throws(() => expandFixture({ ...stored, textEncoding: "base91" }), /text encoding base91/);
});

test("a scene that stays diverged regresses when its peak error doubles past a floor or it diverges earlier", () => {
	const row = (name, status, frame, position, rotation, extra = {}) => ({ name, status, first: frame == null ? null : { frame }, max: { position, rotation }, ...extra });
	const base = [row("a/jump", "diverged", 10, 0.047, 1), row("a/noise", "diverged", 10, 0.01, 1), row("a/tail", "diverged", 10, 1, 1),
		row("a/turn", "diverged", 10, 0.2, 2), row("a/match", "exact", null, 0, 0), row("a/short", "diverged", 10, 0.1, 1, { timeCoverage: "partial" }),
		row("a/gone", "diverged", 10, 0.1, 1)];
	const candidate = [row("a/jump", "diverged", 10, 1.71, 1), row("a/noise", "diverged", 10, 0.05, 1), row("a/tail", "diverged", 12, 1.9, 1),
		row("a/turn", "diverged", 8, 0.2, 6), row("a/match", "diverged", 3, 0.2, 1), row("a/short", "diverged", 10, 0.9, 1),
		row("a/new", "diverged", 1, 9, 9)];
	assert.deepEqual(regressions(candidate, base).map(r => [r.name, r.kind]), [
		["a/jump", "peak position"], ["a/match", "lost match"], ["a/turn", "earlier divergence"], ["a/turn", "peak rotation"]]);
	assert.deepEqual(regressionLines(regressions(candidate, base)).slice(0, 2), ["a/jump: peak position 0.0470 → 1.71", "a/match: lost match exact → diverged"]);
	// (the same coverage on both sides, so a peak over a shorter window is never compared)
	assert.equal(regressions([row("a/short", "diverged", 10, 0.9, 1, { timeCoverage: "partial" })], base)[0].kind, "peak position");
});

test("a package explains a regression by scene or by scene and kind", () => {
	const found = [{ name: "a/jump", kind: "peak position" }, { name: "a/jump", kind: "peak rotation" }, { name: "a/turn", kind: "earlier divergence" }, { name: "a/walk", kind: "lost match" }];
	assert.deepEqual(explainedRegressions(found, "# CORE: the turn rate\r\na/turn\na/jump: peak rotation  # the yaw\n\n"), ["a/jump: peak rotation", "a/turn: earlier divergence"]);
});

test("regressions.mjs exits 1 only for an unexplained regression, takes a batch's explained files, and exits 2 when it cannot compare", () => {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "regressions-cli-"));
	try {
		const row = (name, position) => ({ name, status: "diverged", first: { frame: 10 }, max: { position, rotation: 1 } });
		const board = (file, rows, extra = {}) => { const p = path.join(dir, file); fs.writeFileSync(p, JSON.stringify({ solver: "legacy", studio: "0.749", scoreVersion: 3, rows, ...extra })); return p; };
		const base = board("base.json", [row("a/one", 0.05), row("a/two", 0.05)]);
		const candidate = board("candidate.json", [row("a/one", 2), row("a/two", 2)]);
		const why = (file, text) => { const p = path.join(dir, file); fs.writeFileSync(p, text); return p; };
		const cli = (...args) => spawnSync(process.execPath, [path.join(here, "regressions.mjs"), ...args], { encoding: "utf8" });
		assert.equal(cli(base, base).status, 0);
		assert.equal(cli(base, candidate).status, 1);
		assert.equal(cli(base, candidate, "--explained", why("one.txt", "a/one\n")).status, 1);
		// (from a checkout reached through a link, whose spelling Node resolves for the module but not for argv: the gate still runs)
		const linked = path.join(dir, "linked");
		fs.symlinkSync(here, linked, "junction");
		assert.equal(spawnSync(process.execPath, [path.join(linked, "regressions.mjs"), base, candidate], { encoding: "utf8" }).status, 1);
		const both = cli(base, candidate, "--explained", why("one.txt", "a/one\n"), "--explained", why("two.txt", "a/two: peak position\n"));
		assert.equal(both.status, 0, both.stdout + both.stderr);
		assert.match(both.stdout, /2 regressions, 0 unexplained/);
		// A scorer change, another solver or a missing file is no regression: the train must not revert on it.
		for (const args of [[base, board("v4.json", [row("a/one", 2)], { scoreVersion: 4 })], [base, board("other.json", [], { solver: "other" })],
			[base, path.join(dir, "missing.json")], [base, candidate, "--explained", path.join(dir, "missing.txt")], [base, candidate, "--explained"]]) {
			const run = cli(...args);
			assert.equal(run.status, 2, run.stderr);
			assert.match(run.stderr, /not compared/);
		}
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a loopback remote view is inferred from its lag, kept out of the exact comparison, and checked against the band", async () => {
	const { remoteViews, scoreRemoteViews } = await import("./remote-band.mjs");
	const { withSamplesFrom } = await import("./trace.mjs");
	const frames = 60, scene = { name: "test/remote", context: "loopback", frames, tags: new Set() };
	// The server simulates Body, moving 0.1 stud a frame from frame 5; a client shows it `lag` frames late.
	const x = f => Math.max(0, f - 5) * 0.1;
	const trace = at => {
		const rows = new Map();
		for (let f = 0; f <= frames; f++) rows.set(f, [at(f), 3, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
		return { items: new Map([["Body", { kind: "f", rows }]]) };
	};
	const server = trace(x), late = lag => trace(f => x(Math.max(0, f - lag)));
	const decoded = { server: [server, server], client: [late(7), late(8)] };
	const views = remoteViews(scene, decoded);
	assert.deepEqual(Object.keys(views.labels), ["Body"]);
	assert.equal(views.remote.server.size, 0);
	const remote = [...views.remote.client.get("Body")].sort((a, b) => a - b);
	assert.equal(remote[0], 6); // (the first frame the views part: the client still holds the spawn pose)
	assert.deepEqual(views.labels.Body[0].lags.filter(l => l.measured).map(l => l.lag).filter((v, i, a) => a.indexOf(v) === i), [7]);
	const band = { server: { lo: 14, hi: 25 }, client: { lo: 5, hi: 10 } };
	// r-engine showing the body 7 frames late is within the band; showing it at once (no receive buffer) is not.
	const within = scoreRemoteViews(scene, views, decoded, { server, client: late(7) }, band);
	assert.equal(within.row.status, "pass");
	assert.deepEqual(within.row, { status: "pass", bodies: 1, frames: remote.length });
	assert.deepEqual(within.sides.client.bodies.Body.owner, [[6, "server"]]);
	const instant = scoreRemoteViews(scene, views, decoded, { server, client: server }, band);
	assert.equal(instant.row.status, "fail");
	assert.equal(instant.sides.client.status, "outside");
	assert.ok(instant.sides.client.bodies.Body.worst.distance > 0.4);
	// No measured band in a direction fails that direction's views.
	assert.equal(scoreRemoteViews(scene, views, decoded, { server, client: late(7) }, { server: band.server, client: null }).row.status, "fail");
	// Masking: r-engine's and every take's remote samples become the first take's; the rest and the original stay.
	const rEngine = late(0), masked = withSamplesFrom(rEngine, decoded.client[0], views.remote.client, frames);
	assert.equal(masked.items.get("Body").rows.get(20)[0], x(13));
	assert.equal(masked.items.get("Body").rows.get(4)[0], rEngine.items.get("Body").rows.get(4)[0]);
	assert.equal(rEngine.items.get("Body").rows.get(20)[0], x(20));
});

test("a loopback row whose remote views leave their band regresses", () => {
	const row = band => ({ name: "a/loop", status: "diverged", first: { frame: 10 }, max: { position: 1, rotation: 1 }, ...(band ? { remoteBand: { status: band, bodies: 1, frames: 40 } } : {}) });
	assert.deepEqual(regressions([row("fail")], [row("pass")]).map(r => [r.kind, r.base, r.candidate]), [["remote band", "pass", "fail"]]);
	assert.equal(regressions([row("pass")], [row("fail")]).length, 0);
	assert.equal(regressions([row(null)], [row("pass")]).length, 0);
});

test("a loopback body's frames with no owner are counted, and a scene's owner note names one", async () => {
	const { remoteViews, unknownOwners } = await import("./remote-band.mjs");
	const frames = 40, scene = { name: "test/unknown", context: "loopback", frames, tags: new Set() };
	const x = f => Math.max(0, f - 5) * 0.1;
	const trace = (at, notes = []) => {
		const rows = new Map();
		for (let f = 0; f <= frames; f++) rows.set(f, [...at(f), 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
		return { items: new Map([["Body", { kind: "f", rows }]]), notes: new Map(notes.length ? [["owner:Body", notes]] : []) };
	};
	// The client shows the server's body 7 frames late, then from frame 25 somewhere no lag explains.
	const server = notes => trace(f => [x(f), 3, 0], notes);
	const client = trace(f => f < 25 ? [x(Math.max(0, f - 7)), 3, 0] : [x(f), 8, 0]);
	const plain = remoteViews(scene, { server: [server()], client: [client] });
	// (frame 25 itself fits a lag: its 5-stud jump widens that frame's match tolerance by half a step)
	assert.deepEqual(unknownOwners(plain), { frames: 15, bodies: { Body: 15 } });
	assert.equal(Math.max(...plain.remote.client.get("Body")), 24);
	const noted = remoteViews(scene, { server: [server([{ frame: 25, value: "server" }])], client: [client] });
	assert.equal(unknownOwners(noted), null);
	assert.equal(Math.max(...noted.remote.client.get("Body")), 40);
	assert.equal(noted.labels.Body[0].owner[30], "server");
	const none = remoteViews(scene, { server: [server([{ frame: 25, value: "none" }])], client: [client] });
	assert.equal(unknownOwners(none), null);
	assert.equal(Math.max(...none.remote.client.get("Body")), 24);
});

test("a peak over a shorter window than the base's still regresses; one over a longer window is not compared", () => {
	const row = (coverage, position) => ({ name: "a/x", status: "diverged", first: { frame: 5 }, max: { position, rotation: 0 }, ...(coverage ? { timeCoverage: coverage } : {}) });
	assert.equal(regressions([row("partial", 1)], [row(null, 0.1)]).length, 1);
	assert.equal(regressions([row(null, 1)], [row("partial", 0.1)]).length, 0);
});

test("a scene whose truth or source changed between the boards is not compared", () => {
	const row = (sha, source, position) => ({ name: "a/x", status: "diverged", source, reference: { sha256: sha }, first: { frame: 5 }, max: { position, rotation: 0 } });
	assert.equal(regressions([row("t1", "s", 1)], [row("t1", "s", 0.1)]).length, 1);
	assert.equal(regressions([row("t2", "s", 1)], [row("t1", "s", 0.1)]).length, 0);
	assert.equal(regressions([row("t1", "s2", 1)], [row("t1", "s", 0.1)]).length, 0);
});

test("two partial rows compare peaks only when the candidate scored no more of the run than the base", () => {
	const row = (seconds, position) => ({ name: "drop/x", status: "diverged", timeCoverage: "partial", first: { frame: 5 }, max: { position, rotation: 0 }, sides: { server: { alignment: { coverage: "partial", commonSeconds: seconds } } } });
	const longer = regressions([row(0.7083, 0.904)], [row(0.2083, 0.062)]);
	assert.equal(longer.length, 0);
	assert.deepEqual(longer.notComparable.map(r => r.kind), ["peak position"]);
	assert.equal(regressions([row(0.1833, 1.71)], [row(0.1833, 0.047)]).length, 1);
	assert.equal(regressions([row(0.1, 1.71)], [row(0.1833, 0.047)]).length, 1);
});

test("peaks compare group by group over the spans both boards scored", () => {
	const group = (key, seconds, position) => ({ scheduleKey: "s", worldPhase: key, ticks: 4, result: { alignment: { commonSeconds: seconds }, max: { position, rotation: 0 } } });
	const row = (groups, position) => ({ name: "drop/y", status: "diverged", timeCoverage: "partial", first: { frame: 8 }, max: { position, rotation: 0 },
		sides: { server: { alignment: { commonSeconds: groups[0].result.alignment.commonSeconds }, max: { position, rotation: 0 }, birthPhase: { groups } } } });
	// (two groups scored to frame 42 instead of 12: their 8.5-stud peaks lie where the base never scored)
	const base = row([group("a", 0.183, 0.0545), group("b", 0.212, 0.0579), group("c", 0.208, 0.0613)], 0.0613);
	const longer = regressions([row([group("a", 0.183, 0.0545), group("b", 0.713, 8.26), group("c", 0.708, 8.52)], 8.52)], [base]);
	assert.equal(longer.length, 0);
	assert.equal(longer.notComparable.length, 1);
	// (the same spans: a real rise)
	assert.equal(regressions([row([group("a", 0.183, 0.9), group("b", 0.212, 0.0579), group("c", 0.208, 0.0613)], 0.9)], [base])[0].kind, "peak position");
});

test("a group aligned differently on the two boards is not compared for divergence or peaks", () => {
	const steps = "matching measured physics steps", time = "measured physics time";
	const group = (phase, method, coverage, first, position, seconds = 2.367) => ({ worldPhase: phase, ticks: 4 + phase, scheduleKey: "s",
		result: { first: { frame: first }, max: { position, rotation: 0 }, alignment: { method, coverage, commonSeconds: seconds, lastGridFrame: 142 } } });
	const row = (groups, first, position) => ({ name: "drop/ball-scale-corner", status: "diverged", first: { frame: first }, max: { position, rotation: 0 },
		sides: { server: { birthPhase: { groups } } } });
	// (CORE q2 gate: phases 1 and 2 aligned by physics time, partly, on the base and by matching steps on the candidate)
	const base = row([group(0, steps, "full", 6, 0.08), group(1, time, "partial", 8, 0.07), group(2, time, "partial", 8, 0.07), group(3, steps, "full", 6, 0.08)], 6, 0.08);
	const candidate = row([group(0, steps, "full", 6, 0.08), group(1, steps, "full", 5, 0.9, 2.375), group(2, steps, "full", 5, 0.9, 2.375), group(3, steps, "full", 6, 0.08)], 5, 0.9);
	const found = regressions([candidate], [base]);
	assert.equal(found.length, 0);
	assert.deepEqual(found.notComparable.map(r => [r.kind, r.reason]), [["earlier divergence", "alignment"], ["peak position", "alignment"]]);
	// (scored alike, the same move is a regression)
	const moved = row([group(0, steps, "full", 4, 0.08), group(1, time, "partial", 8, 0.07), group(2, time, "partial", 8, 0.07), group(3, steps, "full", 6, 0.08)], 4, 0.08);
	assert.deepEqual(regressions([moved], [base]).map(r => [r.kind, r.base, r.candidate]), [["earlier divergence", 6, 4]]);
});

test("each not-comparable change says what the groups aligned alike did", () => {
	const steps = "matching measured physics steps", time = "measured physics time";
	const group = (phase, method, coverage, first, position) => ({ worldPhase: phase, ticks: 4 + phase, scheduleKey: "s",
		result: { first: { frame: first }, max: { position, rotation: 0 }, alignment: { method, coverage, commonSeconds: 2, lastGridFrame: 142 } } });
	const row = (name, groups, first, position) => ({ name, status: "diverged", first: { frame: first }, max: { position, rotation: 0 }, sides: { server: { birthPhase: { groups } } } });
	const base = [row("a/still", [group(0, steps, "full", 6, 0.08), group(1, time, "partial", 8, 0.07)], 6, 0.08),
		row("a/moved", [group(0, steps, "full", 6, 0.08), group(1, time, "partial", 8, 0.07)], 6, 0.08),
		row("a/none", [group(1, time, "partial", 13, 0.07)], 13, 0.07)];
	const candidate = [row("a/still", [group(0, steps, "full", 6, 0.08), group(1, steps, "full", 5, 0.07)], 5, 0.08),
		row("a/moved", [group(0, steps, "full", 6, 0.0800001), group(1, steps, "full", 5, 0.9)], 5, 0.9),
		row("a/none", [group(1, steps, "full", 1, 0.07)], 1, 0.07)];
	assert.deepEqual(notComparableLines(regressions(candidate, base).notComparable), [
		"a/moved: earlier divergence 6 → 5 (not comparable: alignment); 1 of 2 groups aligned alike, unchanged",
		"a/moved: peak position 0.0800 → 0.900 (not comparable: alignment); 1 of 2 groups aligned alike, moved: server wp0 0.0800 → 0.0800 (Δ 1.0e-7)",
		"a/none: earlier divergence 13 → 1 (not comparable: alignment); no group aligned alike on both boards",
		"a/still: earlier divergence 6 → 5 (not comparable: alignment); 1 of 2 groups aligned alike, unchanged"]);
});

test("the score cache stays off where a run must score from scratch, and keys a row on everything that can change it", async () => {
	const { rEngineEnvironment, sceneKey, scoreCacheOff, scorerDigest } = await import("./score-cache.mjs");
	assert.equal(scoreCacheOff({}, {}), null);
	for (const [opts, env] of [[{}, { AV_SCORE_CACHE: "0" }], [{ ci: true }, {}], [{ perf: true }, {}],
		[{}, { GATE_EXPLAINED: "why.txt" }], [{}, { AV_MERGE_TRAIN_CARGO_FREE: "1" }], [{}, { AV_MERGETRAIN: "1" }]]) assert.ok(scoreCacheOff(opts, env), JSON.stringify([opts, env]));
	assert.deepEqual(rEngineEnvironment({ R_ENGINE_B: "2", PATH: "x", R_ENGINE_A: "1" }), [["R_ENGINE_A", "1"], ["R_ENGINE_B", "2"]]);

	const scene = (name, text) => ({ name, context: "server", frames: 60, hash: "h-" + name, text });
	const ref = (hash, archived) => ({ hash, ...(archived === undefined ? {} : { archivedFile: "object", archivedBuf: archived }) });
	const base = sceneKey(scene("a/one", "x"), ["run"], ref("t1"));
	assert.equal(sceneKey(scene("a/one", "x"), ["run"], ref("t1")), base);
	for (const other of [sceneKey(scene("a/one", "y"), ["run"], ref("t1")), sceneKey(scene("a/one", "x"), ["run2"], ref("t1")),
		sceneKey(scene("a/one", "x"), ["run"], ref("t2")), sceneKey(scene("a/two", "x"), ["run"], ref("t1")),
		sceneKey(scene("a/one", "x"), ["run"], ref("t1", Buffer.from("full"))), sceneKey(scene("a/one", "x"), ["run"], ref("t1", null))]) assert.notEqual(other, base);
	assert.notEqual(sceneKey(scene("a/one", "x"), ["run"], ref("t1", Buffer.from("full"))), sceneKey(scene("a/one", "x"), ["run"], ref("t1", null)));
	assert.equal(sceneKey(scene("a/one", "x"), ["run"], { readErr: new Error("EACCES") }), null);

	// A scene or truth edit is not a scorer change: only the modules and Luau helpers beside run.mjs are.
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "score-cache-"));
	try {
		fs.mkdirSync(path.join(dir, "scenarios"));
		fs.writeFileSync(path.join(dir, "run.mjs"), "1");
		fs.writeFileSync(path.join(dir, "prelude.luau"), "1");
		fs.writeFileSync(path.join(dir, "scenarios", "a.luau"), "1");
		const before = scorerDigest(dir);
		fs.writeFileSync(path.join(dir, "scenarios", "a.luau"), "2");
		assert.equal(scorerDigest(dir), before);
		fs.writeFileSync(path.join(dir, "prelude.luau"), "2");
		assert.notEqual(scorerDigest(dir), before);
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a board scored from the score cache is byte-identical to one scored from scratch", (t) => {
	const rEngine = process.env.R_ENGINE_BIN || path.join(here, "../../target/release", process.platform === "win32" ? "r-engine.exe" : "r-engine");
	if (!fs.existsSync(rEngine)) return t.skip("set R_ENGINE_BIN to a built r-engine");
	// (scenes whose takes are all in the repository, so a checkout without the local archive scores them as CI does)
	const names = ["core-review/world-roots-client", "events/explosion-contact-shapes", "events/point-velocity", "filters/sensor-watched",
		"drop/block-corner-low", "bounce/ball-on-ball-glancing", "measure-constraints/pair-collision", "shapes/cylinder-on-cylinder"];
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "score-cache-board-"));
	try {
		const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^GATE_|^AV_MERGE_?TRAIN|^AV_SCORE_CACHE/i.test(k)));
		const board = (arm, extra) => {
			const run = spawnSync(process.execPath, [path.join(here, "run.mjs"), "run", "--solver", "legacy", ...names, "--r-engine", rEngine, "--out", path.join(dir, arm)],
				{ encoding: "utf8", env: { ...env, AV_SCORE_CACHE_DIR: path.join(dir, "cache"), AV_SCORE_PACK_DIR: path.join(dir, "pack"), AV_BOARD_POOL_DIR: path.join(dir, "pool"), ...extra } });
			assert.equal(run.status, 0, run.stdout + run.stderr);
			return { out: run.stdout, json: fs.readFileSync(path.join(dir, arm, "scoreboard.json")), md: fs.readFileSync(path.join(dir, arm, "scoreboard.md")) };
		};
		// (AV_BOARD_FAST=0: the board as it ran before the pool, the Pass 1 skip, the board store and the row store in memory)
		const fresh = board("fresh", { AV_SCORE_CACHE: "0", AV_BOARD_FAST: "0" }), fast = board("fast", { AV_SCORE_CACHE: "0" }), filled = board("filled", {}), cached = board("cached", {});
		assert.doesNotMatch(fresh.out + filled.out, /reused/);
		assert.match(cached.out, new RegExp(`${names.length} of ${names.length} scenes reused`));
		for (const other of [fast, filled, cached]) {
			assert.ok(other.json.equals(fresh.json), "scoreboard.json differs");
			assert.ok(other.md.equals(fresh.md), "scoreboard.md differs");
		}
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("the landing canary's scene lists select existing scenes that have truth for their solver", async (t) => {
	const { options, sceneList } = await import("./run.mjs");
	const list = "legacy.txt", truthRoot = path.join(here, "expected");
	const file = path.join(here, "canary", list);
	const names = sceneList(file);
	assert.equal(new Set(names).size, names.length, list + " lists a scene twice");
	assert.deepEqual(options(["run", "--scenes", file, "seed/ball-drop"]).names, [...names, "seed/ball-drop"]);
	for (const name of names) {
		assert.ok(fs.existsSync(path.join(here, "scenarios", name + ".luau")), `${list}: no scene ${name}`);
		assert.ok(fs.existsSync(path.join(truthRoot, name + ".json")), `${list}: ${name} has no truth for this solver`);
	}
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "canary-empty-"));
	t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
	const empty = path.join(dir, "empty.txt");
	fs.writeFileSync(empty, "# nothing\n\n");
	assert.throws(() => sceneList(empty), /lists no scenes/);
});

test("the row store in memory writes the board JSON.stringify gives, and a row added from its stored parts writes the same bytes", () => {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "row-memory-"));
	try {
		const described = [];
		const store = rowMemory(row => { described.push(row.name); return { md: "| " + row.name + " |" }; });
		const full = [
			{ name: "b", status: "diverged", perf: undefined, max: { position: 2, rotation: -0 }, clocks: [{ take: 1 }], sides: { server: { alignment: { method: "time" }, note: "é " } } },
			{ name: "a", status: "error", error: "missing truth", perf: undefined, missing: ["warn: x missing: y"] },
			{ name: "c", status: "exact", sides: { client: { max: -0 } }, clocks: null, value: NaN },
		];
		const added = full.map(row => store.add(row));
		assert.deepEqual(described, ["b", "a", "c"]);
		// (the in-memory row is what JSON gives back)
		assert.ok(Object.is(added[0].max.rotation, 0));
		assert.equal(added[2].value, null);
		assert.equal(added[0].sides.server.alignment.method, "time");
		assert.ok(!("perf" in added[1]));
		assert.equal(added[1][rowMeta].md, "| a |");
		// A second store takes row b back from its parts without describing it again.
		const again = rowMemory(() => { throw new Error("described again"); });
		const parts = store.stored(added[0]);
		const back = again.addStored(parts.frame, parts.meta, parts.fields);
		assert.deepEqual(back.sides, added[0].sides);
		assert.deepEqual(Object.keys(back), Object.keys(added[0]));
		const report = { scoreVersion: 4, solver: "legacy", totals: { exact: 1 }, rows: [added[1], added[0], added[2]] };
		const written = store.write(path.join(dir, "one", "scoreboard.json"), report);
		const text = fs.readFileSync(path.join(dir, "one", "scoreboard.json"));
		assert.equal(text.toString("utf8"), JSON.stringify({ ...report, rows: [full[1], full[0], full[2]] }) + "\n");
		assert.equal(written.size, text.length);
		assert.equal(written.sha256, sha256Hex(text));
		for (const [i, row] of [full[1], full[0], full[2]].entries()) assert.equal(text.toString("utf8", written.spans[i][0], written.spans[i][0] + written.spans[i][1]), JSON.stringify(row));
		const twice = again.write(path.join(dir, "two", "scoreboard.json"), { rows: [back] });
		assert.equal(fs.readFileSync(path.join(dir, "two", "scoreboard.json"), "utf8"), JSON.stringify({ rows: [full[0]] }) + "\n");
		assert.equal(twice.spans.length, 1);
		assert.throws(() => store.write(path.join(dir, "x.json"), { rows: [{ name: "x" }] }), /must come from this row store/);
	} finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

const sha256Hex = buffer => createHash("sha256").update(buffer).digest("hex");

test("a board's index matches its rows, regressions read from it as from the board, and an edited board's index is not used", () => {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "board-index-"));
	try {
		const group = (worldPhase, method, first, position) => ({ worldPhase, ticks: 4, scheduleKey: "k" + worldPhase, result: { alignment: { method, coverage: "full", commonSeconds: 2, lastGridFrame: 120 }, first: { frame: first }, max: { position, rotation: 1 } } });
		const row = (name, first, position, extra = {}) => ({ name, context: "server", tags: [], status: "diverged", first: { frame: first }, max: { position, rotation: 1 }, source: "s-" + name, fixture: "f",
			reference: { sha256: "r-" + name, coverage: "full" }, sides: { server: { birthPhase: { groups: [group(0, "time", first, position), group(1, "steps", first + 5, position)] } } }, ...extra });
		const boards = {};
		for (const [label, rows] of [["base", [row("a/x", 50, 0.1), row("a/y", 40, 1), row("a/z", 30, 2, { remoteBand: { status: "pass" } })]],
			["candidate", [row("a/x", 20, 0.1), row("a/y", 40, 3), row("a/z", 30, 2, { remoteBand: { status: "fail" } })]]]) {
			const store = rowMemory(r => ({ index: indexEntry(r) }));
			const added = rows.map(r => store.add(r));
			const report = { scoreVersion: 4, solver: "legacy", studio: "pin", build: "b", flagFile: null, totals: { diverged: 3 }, rows: added };
			const file = path.join(dir, label, "scoreboard.json");
			const written = store.write(file, report);
			writeIndex(file, report, written, added.map(r => ({ entry: r[rowMeta].index, sha256: r[rowMeta].sha256 })));
			boards[label] = { file, rows };
		}
		const index = readIndex(path.join(dir, "candidate"));
		assert.ok(index);
		assert.equal(index.version, 1);
		const text = fs.readFileSync(boards.candidate.file);
		for (const entry of index.rows) assert.equal(sha256Hex(text.subarray(entry.offset, entry.offset + entry.length)), entry.rowSha256);
		const fromBoards = regressions(boards.candidate.rows, boards.base.rows);
		const fromIndex = regressions(comparableRows(index), comparableRows(readIndex(boards.base.file)));
		assert.deepEqual(fromIndex, fromBoards);
		assert.deepEqual(fromIndex.notComparable, fromBoards.notComparable);
		assert.ok(fromBoards.length >= 2);
		// The command prints the same either way.
		const cli = extra => spawnSync(process.execPath, [path.join(here, "regressions.mjs"), path.join(dir, "base"), path.join(dir, "candidate")], { encoding: "utf8", env: { ...process.env, ...extra } });
		const viaIndex = cli({}), viaBoards = cli({ AV_REGRESSIONS_INDEX: "0" });
		assert.equal(viaIndex.stdout, viaBoards.stdout);
		assert.equal(viaIndex.status, viaBoards.status);
		// An edit to the board (another size or modification time) leaves its index unused.
		fs.appendFileSync(boards.candidate.file, " ");
		assert.equal(readIndex(path.join(dir, "candidate")), null);
		assert.equal(readIndex(path.join(dir, "base"), { AV_REGRESSIONS_INDEX: "0" }), null);
		fs.writeFileSync(indexPath(boards.base.file), "{\"version\":2}");
		assert.equal(readIndex(path.join(dir, "base")), null);
	} finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test("the board store keeps rows byte for byte, drops the least recently used past its cap, and a damaged store is never trusted", () => {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "score-pack-"));
	try {
		const pack = openPack(path.join(dir, "a"), 40_000);
		const store = rowMemory(r => ({ md: r.name }));
		const row = store.add({ name: "x/one", status: "exact", sides: { server: { v: 1.5 } } });
		putRow(pack, "k1", store.stored(row), "status");
		pack.flush();
		const hit = getRow(pack, "k1");
		assert.equal(hit.perfAfter, "status");
		assert.ok(hit.frame.equals(store.stored(row).frame));
		assert.equal(getRow(pack, "missing"), null);
		// Incompressible values past the cap: the oldest go first, the newest stay.
		for (let i = 0; i < 12; i++) { pack.put("t", "big" + i, randomBytes(8000)); pack.flush(); }
		const { bytes } = pack.stats();
		assert.ok(bytes <= 40_000, "store over its cap: " + bytes);
		assert.equal(pack.get("big0"), null);
		assert.ok(pack.get("big11"));
		pack.close();
		// A store in write-ahead-log mode that another board holds open stays in that mode and works (switching it
		// failed with "database is locked" and turned both boards' stores off).
		const other = new DatabaseSync(path.join(dir, "a", "pack.sqlite"));
		other.exec("PRAGMA journal_mode = WAL");
		other.prepare("SELECT COUNT(*) AS n FROM entries").get();
		const second = openPack(path.join(dir, "a"), 40_000);
		assert.ok(second.get("big11"));
		second.put("t", "after", Buffer.from("x"));
		second.flush();
		assert.equal(String(second.get("after")), "x");
		second.close();
		other.close();
		// A file that is not a database turns the store off for the run (run.mjs then scores without it).
		fs.mkdirSync(path.join(dir, "b"));
		fs.writeFileSync(path.join(dir, "b", "pack.sqlite"), Buffer.alloc(4096, 7));
		const href = JSON.stringify(pathToFileURL(path.join(here, "score-pack.mjs")).href);
		const child = spawnSync(process.execPath, ["-e", `import(${href}).then(m => console.log(m.scorePack() === null ? "off" : "on"))`],
			{ encoding: "utf8", env: { ...process.env, AV_SCORE_PACK_DIR: path.join(dir, "b"), AV_BOARD_FAST: "1", AV_SCORE_PACK: "1" } });
		assert.equal(child.stdout.trim(), "off", child.stderr);
		assert.match(child.stderr, /Board store off for this run/);
		// (and the run keeps no rows either: a row of the store's kind and one of a file of its own are not the same shape)
		const run = JSON.stringify(pathToFileURL(path.join(here, "run.mjs")).href);
		const stores = env => JSON.parse(spawnSync(process.execPath, ["-e", `import(${run}).then(m => { const { pack, cacheDir } = m.rowStores(null); console.log(JSON.stringify([Boolean(pack), Boolean(cacheDir)])); })`],
			{ encoding: "utf8", env: { ...process.env, AV_SCORE_PACK_DIR: path.join(dir, "b"), AV_SCORE_CACHE_DIR: path.join(dir, "rows"), AV_BOARD_FAST: "1", AV_SCORE_PACK: "1", ...env } }).stdout);
		assert.deepEqual(stores({}), [false, false]);
		assert.deepEqual(stores({ AV_SCORE_PACK_DIR: path.join(dir, "a") }), [true, true]);
		assert.deepEqual(stores({ AV_SCORE_PACK: "0" }), [false, true]);
		assert.deepEqual(rowStores("--perf"), { pack: null, cacheDir: null });
		// A database damaged past its first page opens, and its first failed lookup turns the store off and says so.
		const torn = openPack(path.join(dir, "c"));
		for (let i = 0; i < 40; i++) torn.put("t", "row" + i, randomBytes(4000));
		torn.flush();
		torn.close();
		const file = path.join(dir, "c", "pack.sqlite"), pages = fs.readFileSync(file);
		pages.fill(7, 4096 * 5);
		fs.writeFileSync(file, pages);
		const damaged = spawnSync(process.execPath, ["-e", `import(${href}).then(m => { const p = m.scorePack(); for (let i = 0; i < 40; i++) if (p.get("row" + i)) process.exit(3); console.log(m.scorePack() === null ? "off" : "on"); })`],
			{ encoding: "utf8", env: { ...process.env, AV_SCORE_PACK_DIR: path.join(dir, "c"), AV_BOARD_FAST: "1", AV_SCORE_PACK: "1" } });
		assert.equal(damaged.stdout.trim(), "off", damaged.stderr);
		assert.equal(damaged.stderr.match(/Board store off for this run/g)?.length, 1, damaged.stderr);
		for (const env of [{ AV_SCORE_PACK: "0" }, { AV_BOARD_FAST: "0" }]) {
			const off = spawnSync(process.execPath, ["-e", `import(${href}).then(m => console.log(m.packOff() ?? "on"))`], { encoding: "utf8", env: { ...process.env, ...env } });
			assert.equal(off.stdout.trim(), Object.entries(env)[0].join("="));
		}
	} finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test("Pass 1 is skipped only for scenes their birth replays score alone, and a row that reaches for it is marked", () => {
	const scene = { name: "x", context: "server" };
	const noted = clocks => ({ ok: true, clocks });
	assert.equal(replaysAlone(scene, noted([{ server: { birth: { ticks: 4 } } }]), null), false, "no observed steps");
	assert.equal(replaysAlone({ ...scene, context: "loopback" }, noted([{ server: { birth: { ticks: 4 }, physicalSteps: {} } }]), null), false);
	assert.equal(replaysAlone(scene, { ok: false }, null), false);
	assert.equal(replaysAlone(scene, noted([{ server: { physicalSteps: {} } }]), null), false, "no birth witness");
	// (a birth witness phaseGroups cannot read keeps the scene's Pass 1: the replay step reports the error)
	assert.equal(replaysAlone(scene, noted([{ server: { birth: { ticks: 4, witness: {} }, physicalSteps: {} } }]), null), false);
	const state = { needed: false };
	const run = standInRun(state);
	assert.deepEqual(run.errors, []);
	assert.deepEqual(run.messages, []);
	assert.equal(state.needed, false);
	assert.throws(() => run.chunks, /needs the scene's Pass 1/);
	assert.equal(state.needed, true);
	const other = { needed: false };
	assert.throws(() => "witnesses" in standInRun(other));
	assert.equal(other.needed, true);
	assert.ok(!Object.hasOwn(skippedRun(), "physicsClock"));
});

test("boards share the worker budget fairly, a board whose process ended leaves the ledger, and the queue runs the longest job first", async t => {
	assert.equal(machineBudget(4000, 32), 2);
	assert.equal(machineBudget(64000, 32), 24);
	assert.equal(machineBudget(64000, 12), 4);
	assert.equal(machineBudget(64000, 8, 32), 8);
	assert.equal(machineBudget(6000, 32), 3);
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "board-pool-"));
	try {
		const env = { ...process.env, AV_BOARD_POOL_DIR: dir };
		fs.writeFileSync(path.join(dir, "slots.json"), JSON.stringify({ boards: { 999999: { started: 0 } } }));
		const me = joinPool({ env, budget: () => 24 });
		assert.equal(me.boards(), 1, "a board whose process ended stays in the ledger");
		assert.ok(me.share() < 24, "a new board starts below its share");
		// Advance only the startup ramp. Keep the ledger, process checks and lock timeouts real.
		const now = Date.now;
		let elapsed = 3000;
		const clock = t.mock.method(Date, "now", () => now() + elapsed);
		assert.equal(me.share(), 24);
		// A second board (another process) is counted while it runs.
		const href = JSON.stringify(pathToFileURL(path.join(here, "board-pool.mjs")).href);
		const other = spawnSync(process.execPath, ["-e", `
			import(${href}).then(m => {
				const p = m.joinPool({ budget: () => 24 });
				const now = Date.now;
				Date.now = () => now() + 3000;
				console.log(p.share(), p.boards());
			});
		`], { encoding: "utf8", env });
		assert.equal(other.status, 0, other.stderr);
		assert.equal(other.stdout.trim(), "12 2");
		elapsed += 3000;
		assert.equal(me.share(), 24);
		assert.deepEqual(Object.keys(JSON.parse(fs.readFileSync(path.join(dir, "slots.json"), "utf8")).boards), [String(process.pid)]);
		const limited = joinPool({ env: { AV_BOARD_POOL_DIR: path.join(dir, "limited") }, budget: () => 24, maxWorkers: 8 });
		elapsed += 3000;
		assert.equal(limited.share(), 8);
		assert.equal(limited.claim(0, 12, 12), 8);
		assert.equal(limited.claim(8, 1), 0);
		limited.leave();
		clock.mock.restore();
		me.leave();
		assert.deepEqual(Object.keys(JSON.parse(fs.readFileSync(path.join(dir, "slots.json"), "utf8")).boards), [], "the child's entry outlived it");
	} finally { fs.rmSync(dir, { recursive: true, force: true }); }
	const order = [], live = { now: 0, peak: 0 };
	const poolOf = n => ({ share: () => n, claim: (running, want) => Math.max(0, Math.min(want, n - running)), release: () => {} });
	const queue = jobQueue(poolOf(3), { maxPerProcess: 4 });
	const job = (name, weight, group, threads = 1) => queue.submit({ name, weight, group, threads, run: async (packet, given) => {
		order.push(packet.map(j => j.name).join("+") + "@" + given);
		live.now += given; live.peak = Math.max(live.peak, live.now);
		await new Promise(resolve => setTimeout(resolve, 5));
		live.now -= given;
		return packet.map(j => j.name.toUpperCase());
	} });
	const results = await Promise.all([job("light1", 1, "a"), job("heavy", 100, "a", 4), job("light2", 1, "a"), job("mid", 10, "b"), job("light3", 1, "b")]);
	assert.deepEqual(results, ["LIGHT1", "HEAVY", "LIGHT2", "MID", "LIGHT3"]);
	assert.equal(order[0], "heavy@3", "the heaviest goes first, on the threads free");
	assert.ok(live.peak <= 3, "over budget: " + live.peak);
	// Short jobs of one group share a process while the queue is long; a job of another group never joins them.
	const packets = [];
	const serial = jobQueue(poolOf(1), { maxPerProcess: 4 });
	await Promise.all([..."abcdef"].map(n => serial.submit({ weight: 1, group: "g", run: async packet => { packets.push(packet.length); return packet.map(() => n); } }))
		.concat(serial.submit({ weight: 1, group: "other", run: async packet => { packets.push("other" + packet.length); return [0]; } })));
	assert.ok(packets.some(n => n > 1), "no shared process: " + packets.join(", "));
	assert.ok(packets.includes("other1"), packets.join(", "));
	// Heavy-output jobs stay below maxPacketBytes rather than packing into one giant response.
	const sized = [];
	const capped = jobQueue(poolOf(1), { maxPerProcess: 8, maxPacketBytes: 100 });
	await Promise.all([1, 2, 3].map(n => capped.submit({ weight: 0.1, bytes: 60, group: "g", run: async packet => { sized.push(packet.length); return packet.map(() => n); } })));
	assert.deepEqual(sized, [1, 1, 1], "heavy-output jobs should not pack past maxPacketBytes: " + sized.join(", "));
});

test("a crashed board's ledger lock is taken over by one board, and a board that was taken over leaves the new lock alone", () => {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "board-lock-"));
	const lock = path.join(dir, "slots.lock"), turn = lock + ".takeover", old = new Date(Date.now() - 60_000);
	try {
		assert.equal(takeOverLock(lock), false, "no lock");
		fs.writeFileSync(lock, "crashed");
		assert.equal(takeOverLock(lock), false, "a young lock is its holder's");
		fs.utimesSync(lock, old, old);
		// (another board is taking the same one over)
		fs.writeFileSync(turn, "");
		assert.equal(takeOverLock(lock), false);
		assert.ok(fs.existsSync(lock));
		// (one that ended in the middle of it does not keep the lock for good)
		fs.utimesSync(turn, old, old);
		assert.equal(takeOverLock(lock), false);
		assert.equal(takeOverLock(lock), true);
		assert.deepEqual(fs.readdirSync(dir), []);
		// A board held up past the lock's age finds another's lock at its end.
		const pool = joinPool({ env: { ...process.env, AV_BOARD_POOL_DIR: dir }, budget: () => { fs.writeFileSync(lock, "next"); return 4; } });
		pool.claim(0, 1);
		assert.equal(fs.readFileSync(lock, "utf8"), "next");
		fs.rmSync(lock);
		pool.leave();
	} finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test("atomic pool leases hold the sum of concurrent boards within the machine budget as boards join and leave", async () => {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "board-pool-cap-"));
	const traceDir = path.join(dir, "trace");
	fs.mkdirSync(traceDir);
	try {
		const { spawn } = await import("node:child_process");
		const href = JSON.stringify(pathToFileURL(path.join(here, "board-pool.mjs")).href);
		const env = { ...process.env, AV_BOARD_POOL_DIR: dir, AV_BOARD_POOL_TRACE: traceDir };
		// Four concurrent processes sharing budget 10, two joining 200 ms late and one leaving early.
		const runChild = (jobs, delayMs) => new Promise((resolve, reject) => {
			const code = `import(${href}).then(async m => {
				if (${delayMs}) await new Promise(r => setTimeout(r, ${delayMs}));
				const p = m.joinPool({ budget: () => 10 });
				const q = m.jobQueue(p, { maxPerProcess: 1 });
				await Promise.all(Array.from({ length: ${jobs} }, (_, i) => q.submit({ weight: 5, group: "g" + i, run: async pk => { await new Promise(r => setTimeout(r, 40)); return pk.map(() => 1); } })));
				p.leave();
			})`;
			const c = spawn(process.execPath, ["-e", code], { env, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
			let err = "";
			c.stderr.on("data", d => { err += d; });
			c.on("close", code => (code === 0 ? resolve() : reject(new Error(err || "exit " + code))));
		});
		await Promise.all([runChild(18, 0), runChild(8, 0), runChild(18, 200), runChild(14, 200)]);
		const events = [];
		for (const f of fs.readdirSync(traceDir).filter(f => f.endsWith(".trace"))) {
			const pid = f.replace(".trace", "");
			for (const line of fs.readFileSync(path.join(traceDir, f), "utf8").split("\n")) {
				const [t, n] = line.split(" ").map(Number);
				if (Number.isFinite(t) && Number.isFinite(n)) events.push({ t, pid, n });
			}
		}
		events.sort((a, b) => a.t - b.t);
		const now = new Map();
		let total = 0, max = 0;
		for (const e of events) { total += e.n - (now.get(e.pid) ?? 0); now.set(e.pid, e.n); if (total > max) max = total; }
		assert.ok(max > 0 && max <= 10, `concurrent pool workers peaked at ${max}, budget was 10`);
		// A board waiting with running === 0 when the budget is full must stay alive (no exit 13) until a slot frees.
		const holder = joinPool({ env, budget: () => 2 });
		assert.equal(holder.claim(0, 2, 2), 2);
		const waiterDone = new Promise((resolve, reject) => {
			const code = `import(${href}).then(async m => {
				const p = m.joinPool({ budget: () => 2 });
				const q = m.jobQueue(p, { maxPerProcess: 1 });
				const out = await q.submit({ weight: 1, group: "w", run: async pk => pk.map(() => "ok") });
				p.leave();
				console.log(out);
			})`;
			const c = spawn(process.execPath, ["-e", code], { env, windowsHide: true, stdio: ["ignore", "pipe", "pipe"] });
			let out = "", err = "";
			c.stdout.on("data", d => { out += d; });
			c.stderr.on("data", d => { err += d; });
			c.on("close", code => (code === 0 ? resolve(out.trim()) : reject(new Error(`exit ${code}: ${err}`))));
		});
		await new Promise(r => setTimeout(r, 350));
		holder.release(0, 0);
		holder.leave();
		assert.equal(await waiterDone, "ok");
	} finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test("a board waits for an exclusive timing session running or next in the queue, and only then", async () => {
	const ticket = (who, exclusive) => ({ who, shared: !exclusive, ...(exclusive ? { exclusive } : {}) });
	const status = (sim = {}, studio = {}) => ({ kinds: { sim: { holder: null, shared: [], queue: [], ...sim }, studio: { holder: null, shared: [], queue: [], ...studio } } });
	assert.equal(exclusiveSession(status()), null);
	assert.equal(exclusiveSession(status({ holder: ticket("lane-a"), queue: [ticket("lane-b"), ticket("lane-c", "timing")] })), null, "an exclusive session behind a shared one is not next");
	assert.equal(exclusiveSession(status({ queue: [{ ...ticket("lane-b"), waiting: "ram" }, ticket("lane-c", "timing")] })).who, "lane-c",
		"an exclusive session goes before a shared one waiting for RAM");
	assert.deepEqual(exclusiveSession(status({ queue: [ticket("playx-1", "PLAY-X timing")] })), { kind: "sim", who: "playx-1", reason: "PLAY-X timing", state: "next in the queue" });
	assert.deepEqual(exclusiveSession(status({}, { holder: ticket("studio-1", "fps") })), { kind: "studio", who: "studio-1", reason: "fps", state: "running" });
	assert.equal(exclusiveSession(status({}, { holder: { who: "r-interface", pid: 1 } })), null, "a Studio holder without a timing reason");
	assert.equal(exclusiveSession(null), null);

	assert.equal(yieldOff({}, {}), null);
	assert.equal(yieldOff({ "ignore-exclusive": true }, {}), "--ignore-exclusive");
	assert.equal(yieldOff({}, { AV_BOARD_YIELD: "0" }), "AV_BOARD_YIELD=0");
	assert.equal(yieldOff({}, { NODE_TEST_CONTEXT: "child-v8" }), "under node --test", "a test's board never waits, even with the train's variables stripped");
	assert.equal(yieldOff({}, { AV_SESSION_LEASE_SIM: "12:lock" }), "inside a session-queue session", "a board inside a session never waits on the queue it holds");
	assert.equal(yieldOff({}, { AV_MERGETRAIN: "1" }), "merge train or gate", "exclusive sessions wait for train work");
	assert.equal(yieldOff({}, { CI: "true" }), "CI");
	assert.equal(yieldOff({ ci: true }, {}), "--ci");
	assert.equal(yieldOff({}, { CARGO_MANIFEST_DIR: "r-engine" }), "started by cargo", "the train's land runs a board from cargo test");
	assert.equal(sessionYield({ "ignore-exclusive": true }, { env: {}, read: () => status() }), null);

	// Held while the session runs; one line when the wait starts and one when it ends; a status it cannot read holds nothing.
	let t = 0, reading = status({ holder: ticket("playx-1", "PLAY-X timing") });
	const lines = [];
	const gate = sessionYield({}, { env: {}, read: () => reading, log: line => lines.push(line), now: () => t, refreshMs: 5 });
	await gate.refresh();
	assert.equal(gate.held(), true);
	assert.equal(lines.length, 1);
	assert.ok(lines[0].startsWith("Board waits: exclusive sim session playx-1 (PLAY-X timing) is running;"), lines[0]);
	const waited = gate.wait();
	await new Promise(r => setTimeout(r, 20));
	assert.equal(lines.length, 1, "one line while it waits");
	t = 180_000;
	reading = status();
	await waited;
	assert.equal(gate.held(), false);
	assert.deepEqual(lines.slice(1), ["Board goes on: the exclusive session ended after 3 min of waiting."]);
	const broken = sessionYield({}, { env: {}, read: () => { throw new Error("no queue"); }, log: () => {}, now: () => 0 });
	await broken.refresh();
	assert.equal(broken.held(), false);

	// The job queue starts nothing while held, and everything once released.
	let held = true;
	const started = [];
	const wants = [];
	const pool = { share: () => 2, claim: (running, want) => Math.max(0, Math.min(want, 2 - running)), release: (running, queued) => wants.push(running + queued) };
	const queue = jobQueue(pool, { held: () => held });
	const done = Promise.all([1, 2, 3].map(n => queue.submit({ weight: 1, group: String(n), run: async packet => { started.push(n); return packet.map(() => n); } })));
	await new Promise(r => setTimeout(r, 50));
	assert.deepEqual(started, [], "a held queue started a job");
	assert.equal(queue.stats().queued, 3);
	assert.deepEqual(wants, [0], "a held board asks the ledger for no workers, once");
	held = false;
	assert.deepEqual(await done, [1, 2, 3]);
});

test("takes a Studio play test recorded make a fixture that names its recording and scores whatever the pin", () => {
	const build = "0.751.630.7511057";
	const steps = (dt, wall = 1 / 60, step = dt) => ({ server: { dt: Array(s.frames).fill(dt), wall: Array(s.frames).fill(wall), step: Array(s.frames).fill(step) } });
	// (the birth witness's free body over the scene's two frames, four 1/240 s steps each, as r-engine's run records it)
	const witness = { version: 2, sampleFormat: 2, signal: "Heartbeat", setupPosts: 0, preGravity: 196.19999694824219, dt: 0.01666666753590107,
		sceneDgt: "0.016666666666666666",
		born: { p: [0, 412.79998779296875, 16384], v: [15, 0, 0], g: 196.19999694824219, distributedGameTime: "0.016666666666666666" },
		ph0: { p: [0, 412.79998779296875, 16384], v: [15, 0, 0], g: 196.19999694824219, distributedGameTime: "0.016666666666666666" },
		ph1: { p: [0.25, 412.76593017578125, 16384], v: [15, -3.2700002193450928, 0], g: 196.19999694824219, distributedGameTime: "0.033333333333333333" },
		samples: "0.25,412.76593017578125,16384,15,-3.2700002193450928,0,196.19999694824219,196.19999694824219,0.01666666753590107,0.033333333333333333,1 " +
			"0.5,412.65692138671875,16384,15,-6.5400004386901855,0,196.19999694824219,196.19999694824219,0.01666666753590107,0.050000000000000003,1" };
	const take = x => ({ studio: build, hash: s.hash, preludeHash, sides: { server: lines([row(0), row(1, x), row(2, x)]) }, cadence: steps(1 / 60),
		mode: "trace", clockId: "clock" + x, nativeSession: "session" + x, birth: { server: witness } });
	const recording = { recording: "physics/test/cube/2026-12-18-101500-a1b2c3", sha256: "ab".repeat(32), studio: build };
	const truth = recordedFixture(s, [take(1), take(2)], recording);
	assert.equal(truth.studio, build);
	assert.equal(truth.recording, recording.recording);
	assert.equal(truth.recordingSha256, recording.sha256);
	assert.deepEqual([truth.takes[0].server.birth.ticks, Boolean(truth.takes[0].server.stepClock)], [4, true]);
	assert.ok(isRecorded(truth));
	// (the stored file keeps both fields and expands to the same truth)
	assert.deepStrictEqual(expandFixture(JSON.parse(serializeFixture(truth))), truth);
	// (a recording's build is no stale truth; a simulator-era fixture on another build, or another scene, is)
	assert.equal(staleTruth(s, truth), null);
	assert.match(staleTruth(s, { ...truth, recording: undefined }), /stale truth \(captured Studio 0\.751/);
	assert.match(staleTruth({ ...s, hash: "other" }, truth), /stale truth/);
	assert.equal(staleTruth(s, fixture(s, [take(1), take(2)].map(raw => ({ ...raw, studio })))), null);
	// (a fixture captured under the frame-clock prelude still scores; a recording must use the current prelude)
	assert.notEqual(preludeHash, frameClockPreludeHash);
	assert.equal(staleTruth(s, { ...fixture(s, [take(1), take(2)].map(raw => ({ ...raw, studio }))), preludeHash: frameClockPreludeHash }), null);
	assert.match(staleTruth(s, { ...truth, preludeHash: frameClockPreludeHash }), /stale truth/);
	// (each part is checked: the build, the folder under physics/<scene>/, the checksum, the takes' build and clock)
	const bad = [
		[{ ...recording, studio: "latest" }, /Studio build/],
		[{ ...recording, recording: "physics/test/other/2026-12-18-101500-a1b2c3" }, /recording must be physics\/test\/cube\//],
		[{ ...recording, recording: "captures/physics/test/cube/2026-12-18-101500-a1b2c3" }, /recording must be/],
		[{ ...recording, sha256: "AB".repeat(32) }, /SHA-256/],
	];
	for (const [given, error] of bad) assert.throws(() => recordedFixture(s, [take(1), take(2)], given), error);
	assert.throws(() => recordedFixture(s, [take(1), { ...take(2), studio }], recording), /keys differ/);
	assert.throws(() => recordedFixture(s, [take(1), { ...take(2), clock: "frame" }], recording), /forced frame clock/);
	assert.throws(() => recordedFixture(s, [take(1)], recording), /at least two takes/);
	// (a PH frame is 1/60 s of simulated time: four 1/240 s steps of a Studio server are one frame, and a 1/30 s catch-up
	// step that ends one frame late and the next early still covers every mark; a step over 1/30 s, frames that fall short
	// of a 1/60 s mark, or no cadence at all is refused)
	assert.ok(isRecorded(recordedFixture(s, [take(1), { ...take(2), cadence: steps(1 / 60, 0.0042, 1 / 240) }], recording)));
	// (the cadence rule takes it; the witness, recorded at 1/60 s, then names the mismatch)
	assert.throws(() => recordedFixture(s, [take(1), { ...take(2), cadence: { server: { dt: [1 / 30, 1 / 240], wall: [0, 0.03], step: [1 / 30, 1 / 240] } } }], recording), /Birth witness differs/);
	assert.ok(isRecorded(recordedFixture(s, [take(1), { ...take(2), cadence: steps(1 / 60, 0.86) }], recording)));
	assert.throws(() => recordedFixture(s, [take(1), { ...take(2), cadence: { server: { dt: [1 / 60, 1 / 15], wall: [0, 0.07], step: [1 / 60, 1 / 15] } } }], recording), /take 2's server PH2 took a 0\.0666\d* s step, over 1\/30 s/);
	assert.throws(() => recordedFixture(s, [take(1), { ...take(2), cadence: steps(1 / 240, 0.0042) }], recording), /PH1 ended at 0\.00416\d* s of simulated time, before 1\/60 s/);
	assert.throws(() => recordedFixture(s, [take(1), { ...take(2), cadence: steps(1 / 60, 1 / 60, 1 / 30) }], recording), /less than its/);
	assert.throws(() => recordedFixture(s, [take(1), { ...take(2), cadence: undefined }], recording), /take 2 has no server cadence \(dt, wall and step\) for its 2 PH frames/);
	// (a recording needs the birth witness on every take)
	for (const missing of [{ birth: undefined }, { mode: undefined }, { clockId: undefined }, { nativeSession: undefined }, { birth: { server: { ...witness, version: 1 } } }])
		assert.throws(() => recordedFixture(s, [take(1), { ...take(2), ...missing }], recording), /take 2 has no birth witness/);
	// (Roblox slows its physics on a busy computer: the frames keep their time and the witness stays behind)
	const slow = { ...witness, samples: witness.samples.split(" ").map((sample, i) => sample.replace(/^[^,]+/, String(i / 16))).join(" ") };
	assert.throws(() => recordedFixture(s, [take(1), { ...take(2), birth: { server: slow } }], recording), /Roblox slowed its physics in take 2 \(server\): 1 of 8 ticks/);
	assert.equal(isRecorded({ ...truth, recordingSha256: undefined }), false);
	// (our own automation tool's takes say so in the fixture: the marker and the automation/ folder go together)
	const tool = { ...recording, recording: "automation/" + recording.recording, recordedWith: "studio-automation" };
	const automated = recordedFixture(s, [take(1), take(2)], tool);
	assert.deepEqual([automated.recordedWith, automated.recording, isRecorded(automated)], ["studio-automation", tool.recording, true]);
	assert.deepStrictEqual(expandFixture(JSON.parse(serializeFixture(automated))), automated);
	assert.equal(isRecorded({ ...automated, recordedWith: undefined }), false);
	assert.equal(isRecorded({ ...truth, recordedWith: "studio-automation" }), false);
	for (const given of [{ ...tool, recordedWith: undefined }, { ...recording, recordedWith: "studio-automation" }, { ...tool, recordedWith: "other" }])
		assert.throws(() => recordedFixture(s, [take(1), take(2)], given), /our own automation tool's and needs/);
	assert.equal(importArgs(["seed/ball-drop", "--recording", tool.recording, "--recorded-with", "studio-automation", "--sha256", tool.sha256, "--studio", build, "a.json", "b.json"]).recordedWith, "studio-automation");
	assert.deepEqual(importArgs(["seed/ball-drop", "--recording", recording.recording, "--sha256", recording.sha256, "--studio", build, "a.json", "b.json"]),
		{ scene: "seed/ball-drop", recording: recording.recording, sha256: recording.sha256, studio: build, takes: ["a.json", "b.json"] });
	assert.throws(() => importArgs(["seed/ball-drop", "--recording", recording.recording, "--sha256", recording.sha256, "--studio", build, "a.json"]), /usage/);
});

test("a recording's unknown frame takes its witness's gravity impulse before its reported steps", async () => {
	const { recordedClock } = await import("./body-history.mjs");
	const g = 196.2, row = (x, vy) => [x, 100, 0, 15, vy, 0, g, g, 1/60, 0, 1].join(",");
	// frame 2: 4 ticks of gravity, 2 of travel, in a callback that reported 5/240 s; frame 3: no usable reading
	const witness = { ph0:{p:[0,100,0], v:[15,0,0]}, samples:[row(4/16, -4*g/240), row(6/16, -8*g/240), row(10/16, -8*g/240 - 0.3)].join(" ") };
	const clock = { ticks:[4, null, null], dt:[4/240, 5/240, 3/240], frameReasons:[null, "gravity and translation clocks disagree", "gravity and translation clocks disagree"] };
	const result = recordedClock(witness, 3, clock);
	assert.deepEqual(result.ticks, [4, 4, 3]);
	assert.deepEqual(result.unknown, []);
	assert.equal(recordedClock(witness, 3, { ...clock, dt:[4/240, 5/240, 0.0123] }).unknown.length, 1);
});
