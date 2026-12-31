#!/usr/bin/env node
// The documented members Script API's coverage groups count (collect.mjs coverageGroups), written to members.json from
// a checkout of Roblox's public creator docs (github.com/Roblox/creator-docs, content/en-us/reference/engine):
//
//   node tools/parity-page/members.mjs --docs <creator-docs checkout> [--check]
//
// In scope: every datatype, library and global the reference documents, the classes in CLASSES (the instance tree,
// services and script objects) and WORLD_CLASSES (scene, content, avatar, sound, lighting, animation and player
// classes); GUI, text and input classes are r-interface's page's. A member counts when a game script can use it: not deprecated, not Hidden or
// NotScriptable, and readable (a property) or callable (a method, event or callback) at no security above None.
// --check fails when members.json differs from what the checkout gives.
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { isMain } from '../release/script.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
export const MEMBERS = join(HERE, 'members.json');

export const CLASSES = [
	'Object', 'Instance', 'DataModel', 'ServiceProvider', 'RunService', 'TweenService', 'TweenBase', 'Tween', 'HttpService',
	'CollectionService', 'Debris', 'BindableEvent', 'BindableFunction', 'ValueBase', 'BoolValue', 'BrickColorValue',
	'CFrameValue', 'Color3Value', 'IntValue', 'NumberValue', 'ObjectValue', 'RayValue', 'StringValue', 'Vector3Value',
	'Folder', 'Configuration', 'LuaSourceContainer', 'BaseScript', 'Script', 'LocalScript', 'ModuleScript', 'LogService',
	'ScriptContext', 'Actor', 'SharedTableRegistry', 'ReplicatedFirst', 'ReplicatedStorage', 'ServerStorage',
	'ServerScriptService',
];

// The scene, content, avatar, sound, lighting, animation and player classes r-engine also emulates (its reflection data
// lists every class; these are the ones no other row counts): a group of their own, "world classes". Members the
// Networking or Physics row lists are left to that row (collect.mjs scriptMembers).
export const WORLD_CLASSES = [
	'PVInstance', 'Model', 'WorldModel', 'BasePart', 'Part', 'FormFactorPart', 'MeshPart', 'PartOperation',
	'UnionOperation', 'IntersectOperation', 'NegateOperation', 'WedgePart', 'CornerWedgePart', 'TrussPart',
	'SpawnLocation', 'Seat', 'VehicleSeat', 'SpecialMesh', 'DataModelMesh', 'FileMesh', 'BlockMesh', 'CylinderMesh',
	'Decal', 'Texture', 'FaceInstance', 'SurfaceAppearance', 'Bone', 'Animator', 'Animation', 'AnimationTrack',
	'AnimationController', 'AnimationClip', 'AnimationClipProvider', 'KeyframeSequence', 'Keyframe', 'KeyframeMarker',
	'Pose', 'PoseBase', 'NumberPose', 'CurveAnimation', 'FloatCurve', 'RotationCurve', 'Vector3Curve', 'MarkerCurve',
	'KeyframeSequenceProvider', 'Sound', 'SoundGroup', 'SoundService', 'SoundEffect', 'ChorusSoundEffect',
	'CompressorSoundEffect', 'DistortionSoundEffect', 'EchoSoundEffect', 'EqualizerSoundEffect', 'FlangeSoundEffect',
	'PitchShiftSoundEffect', 'ReverbSoundEffect', 'TremoloSoundEffect', 'AudioPlayer', 'AudioEmitter', 'AudioListener',
	'AudioDeviceOutput', 'AudioFader', 'AudioEqualizer', 'AudioReverb', 'AudioAnalyzer', 'Wire', 'Lighting', 'Atmosphere',
	'Sky', 'Clouds', 'PostEffect', 'BloomEffect', 'BlurEffect', 'ColorCorrectionEffect', 'ColorGradingEffect',
	'SunRaysEffect', 'DepthOfFieldEffect', 'Light', 'PointLight', 'SpotLight', 'SurfaceLight', 'ParticleEmitter', 'Beam',
	'Trail', 'Fire', 'Smoke', 'Sparkles', 'Explosion', 'Highlight', 'Players', 'Player', 'Teams', 'Team', 'Tool',
	'BackpackItem', 'Backpack', 'Accessory', 'Accoutrement', 'Clothing', 'Shirt', 'Pants', 'ShirtGraphic', 'BodyColors',
	'CharacterMesh', 'HumanoidDescription', 'MarketplaceService', 'BadgeService', 'GroupService', 'PolicyService',
	'LocalizationService', 'LocalizationTable', 'Translator', 'PathfindingService', 'Path', 'PathfindingModifier',
	'PathfindingLink', 'ProximityPrompt', 'ProximityPromptService', 'ClickDetector', 'StarterPlayer',
	'StarterPlayerScripts', 'StarterCharacterScripts', 'StarterPack', 'StarterGear', 'PlayerScripts', 'EditableImage',
	'EditableMesh', 'AssetService', 'ContentProvider', 'InsertService', 'MaterialService', 'MaterialVariant', 'Workspace',
	'WorldRoot', 'Terrain', 'Camera', 'Chat', 'TextChatService', 'TextChannel', 'TextChatMessage', 'Dialog',
	'DialogChoice', 'Selection', 'ChangeHistoryService', 'TeleportService', 'SocialService', 'AvatarEditorService',
	'UserService', 'AnalyticsService', 'ExperienceNotificationService', 'GamePassService',
];

const SECTIONS = ['constructors', 'constants', 'properties', 'methods', 'functions', 'events', 'callbacks', 'math_operations'];
const PAGE = { class: 'classes', datatype: 'datatypes', library: 'libraries', global: 'globals' };

// The members of one reference file, by a reader of the generated files' fixed layout (top-level keys at column 0, list
// items at two spaces, their fields at four): no YAML library, and anything outside that layout fails rather than guess
export function readReference(text, file) {
	const lines = text.replace(/\r\n/g, '\n').split('\n');
	const name = /^name: (.+)$/m.exec(text)?.[1]?.trim();
	const type = /^type: (\w+)$/m.exec(text)?.[1];
	if (!name || !type) throw new Error(`members: ${file} has no name or type`);
	const items = [];
	let section = null, item = null, field = null;
	const unquote = (value) => value.trim().replace(/^'(.*)'$/, '$1').replace(/''/g, "'").replace(/^"(.*)"$/, '$1');
	for (const line of lines) {
		const top = /^([a-z_]+):(.*)$/.exec(line);
		if (top) {
			section = SECTIONS.includes(top[1]) ? top[1] : null;
			item = null;
			continue;
		}
		if (!section) continue;
		const start = /^ {2}- name: (.*)$/.exec(line);
		if (start) {
			item = { section, name: unquote(start[1]), tags: [], deprecated: false, read: 'None', call: 'None' };
			items.push(item);
			field = null;
			continue;
		}
		if (!item) continue;
		const own = /^ {4}([a-zA-Z_]+):(.*)$/.exec(line);
		if (own) {
			field = own[1];
			const value = own[2].trim();
			if (field === 'deprecation_message') item.deprecated = value !== "''" && value !== '';
			else if (field === 'security' && value) item.call = value;
			else if (field === 'operation') item.operation = unquote(value);
			else if (field === 'type_a') item.a = unquote(value);
			else if (field === 'type_b') item.b = unquote(value);
			else if (field === 'thread_safety') item.threadSafety = value;
			else if (field === 'simulationAccess') item.simulationAccess = value === 'true';
			continue;
		}
		const sub = /^ {6}(?:- (.+)|([a-z]+): (.+))$/.exec(line);
		if (sub && field === 'tags' && sub[1]) item.tags.push(sub[1].trim());
		else if (sub && field === 'security' && sub[2] === 'read') item.read = sub[3].trim();
	}
	return { name, type, items };
}

// Members r-engine's sources rules keep out of every case: the physics solver's rollout switch
const OFF_LIMITS = new Set(['Workspace.NextGenerationPhysicsSolver']);

// Whether a game script can use a member (the module's opening comment)
export function scriptable(item) {
	if (OFF_LIMITS.has(item.name)) return false;
	if (item.deprecated || item.tags.some((tag) => ['Deprecated', 'Hidden', 'NotScriptable'].includes(tag))) return false;
	return item.read === 'None' && item.call === 'None';
}

// A member's name on the page: the reference's own ("Vector3.new", "Instance:Clone"), a math operation as its types and
// operator ("Vector3 + Vector3"), a global as itself
function memberName(owner, item) {
	if (item.section === 'math_operations') return `${item.a} ${item.operation} ${item.b}`;
	return item.name;
}

// The member's own part of its name, for the docs page's anchor ("Instance:Clone" -> "Clone")
function anchor(item) {
	if (item.section === 'math_operations') return 'math-operations';
	return item.name.split(/[.:]/).pop();
}

export function members(docs) {
	const root = join(docs, 'content', 'en-us', 'reference', 'engine');
	if (!existsSync(root)) throw new Error(`members: ${root} not found: --docs takes a creator-docs checkout`);
	const files = [
		...CLASSES.map((name) => join('classes', `${name}.yaml`)),
		...WORLD_CLASSES.map((name) => join('classes', `${name}.yaml`)),
		...['datatypes', 'libraries', 'globals'].flatMap((dir) => readdirSync(join(root, dir)).filter((f) => f.endsWith('.yaml')).sort().map((f) => join(dir, f))),
	];
	const out = [];
	for (const rel of files) {
		const file = join(root, rel);
		if (!existsSync(file)) throw new Error(`members: the reference has no ${rel}`);
		const ref = readReference(readFileSync(file, 'utf8'), rel);
		if (!PAGE[ref.type]) throw new Error(`members: ${rel} is of the unknown type ${ref.type}`);
		const page = rel.split(/[\\/]/).pop().replace(/\.yaml$/, '');
		for (const item of ref.items.filter(scriptable)) {
			const entry = { kind: ref.type, owner: ref.type === 'global' ? page : ref.name, section: item.section, name: memberName(ref.name, item), url: `https://create.roblox.com/docs/reference/engine/${PAGE[ref.type]}/${page}#${anchor(item)}` };
			if (item.section === 'math_operations') Object.assign(entry, { a: item.a, b: item.b, operation: item.operation });
			if (WORLD_CLASSES.includes(ref.name)) entry.area = 'world';
			out.push(entry);
		}
	}
	const seen = new Set();
	return out.filter((m) => {
		const key = `${m.kind} ${m.owner} ${m.section} ${m.name}`;
		if (seen.has(key)) return false;
		seen.add(key);
		return true;
	});
}

function main(argv) {
	const docs = argv[argv.indexOf('--docs') + 1];
	if (!argv.includes('--docs') || !docs) throw new Error('usage: members.mjs --docs <creator-docs checkout> [--check]');
	const sha = spawnSync('git', ['-C', docs, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).stdout.trim() || 'unknown';
	const data = { source: `https://github.com/Roblox/creator-docs/tree/${sha}/content/en-us/reference/engine`, classes: CLASSES, worldClasses: WORLD_CLASSES, members: members(docs) };
	const textOut = `${JSON.stringify(data, null, '\t')}\n`;
	if (argv.includes('--check')) {
		if (!existsSync(MEMBERS) || readFileSync(MEMBERS, 'utf8') !== textOut) throw new Error('members: members.json is not what this checkout gives: run members.mjs --docs <checkout> without --check');
		console.log(`members: members.json matches (${data.members.length} members)`);
		return;
	}
	writeFileSync(MEMBERS, textOut);
	console.log(`members: wrote ${data.members.length} members from ${sha}`);
}

if (isMain(import.meta.url)) {
	try { main(process.argv.slice(2)); } catch (error) { console.error(error.message); process.exit(1); }
}
