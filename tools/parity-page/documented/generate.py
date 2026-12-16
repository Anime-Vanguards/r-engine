# The documented surface of r-engine's Networking and Physics page rows (tools/parity-page/collect.mjs, documentedGaps),
# listed from a checkout of Roblox's public creator-docs (github.com/Roblox/creator-docs):
#   python -I tools/parity-page/documented/generate.py <creator-docs checkout> tools/parity-page/documented
# Each entry is one documented member, enum item, datatype member or library function a game script can use
# (security None, not deprecated, not hidden or unscriptable), with its reference page. Needs PyYAML.
import json, os, subprocess, sys, yaml

DOCS, OUT = sys.argv[1], sys.argv[2]
REF = os.path.join(DOCS, 'content', 'en-us', 'reference', 'engine')
BASE = 'https://create.roblox.com/docs/reference/engine'

NETWORKING = {
	'classes': {
		'RemoteEvent': '*', 'UnreliableRemoteEvent': '*', 'RemoteFunction': '*', 'BaseRemoteEvent': '*',
		'Players': '*',
		'Player': ['Kick', 'UserId', 'GetNetworkPing', 'RequestStreamAroundAsync', 'ReplicationFocus', 'LoadCharacter', 'LoadCharacterAsync',
			'Character', 'CharacterAdded', 'CharacterRemoving', 'CharacterAppearanceLoaded', 'HasAppearanceLoaded', 'GetJoinData', 'FollowUserId',
			'AccountAge', 'MembershipType', 'DisplayName', 'Team', 'Neutral', 'TeamColor', 'RespawnLocation', 'AutoJumpEnabled', 'GameplayPaused',
			'PartyId', 'LocaleId', 'Idled', 'OnTeleport', 'GetFriendsOnline', 'IsFriendsWith', 'IsInGroup', 'GetRankInGroup', 'GetRoleInGroup'],
		'NetworkClient': '*', 'NetworkServer': '*', 'NetworkPeer': '*', 'NetworkReplicator': '*', 'ClientReplicator': '*', 'ServerReplicator': '*',
		'ReplicatedFirst': '*', 'ReplicatedStorage': '*', 'RemoteDebuggerServer': [],
		'Workspace': ['StreamingEnabled', 'StreamingMinRadius', 'StreamingTargetRadius', 'StreamingIntegrityMode', 'StreamOutBehavior',
			'PersistentLoaded', 'ModelStreamingBehavior', 'SignalBehavior', 'DistributedGameTime'],
		'Model': ['ModelStreamingMode', 'AddPersistentPlayer', 'RemovePersistentPlayer', 'GetPersistentPlayers'],
		'BasePart': ['SetNetworkOwner', 'GetNetworkOwner', 'SetNetworkOwnershipAuto', 'GetNetworkOwnershipAuto', 'CanSetNetworkOwnership', 'ReceiveAge'],
		'DataStoreService': '*', 'GlobalDataStore': '*', 'DataStore': '*', 'OrderedDataStore': '*', 'DataStorePages': '*',
		'DataStoreKeyPages': '*', 'DataStoreKey': '*', 'DataStoreKeyInfo': '*', 'DataStoreInfo': '*', 'DataStoreListingPages': '*',
		'DataStoreObjectVersionInfo': '*', 'DataStoreVersionPages': '*', 'DataStoreIncrementOptions': '*', 'DataStoreSetOptions': '*',
		'DataStoreGetOptions': '*', 'DataStoreOptions': '*',
		'MemoryStoreService': '*', 'MemoryStoreQueue': '*', 'MemoryStoreSortedMap': '*', 'MemoryStoreHashMap': '*', 'MemoryStoreHashMapPages': '*',
		'MessagingService': '*',
		'HttpService': ['JSONEncode', 'JSONDecode', 'GenerateGUID', 'UrlEncode'],
		'EncodingService': '*',
	},
	'enums': ['StreamingIntegrityMode', 'StreamOutBehavior', 'ModelStreamingMode', 'ModelStreamingBehavior', 'DataStoreRequestType',
		'SortDirection', 'ReplicateInstanceDestroySetting', 'SignalBehavior', 'MembershipType'],
	'datatypes': [],
	'libraries': ['buffer'],
}

PHYSICS = {
	'classes': {
		'Constraint': '*', 'AlignOrientation': '*', 'AlignPosition': '*', 'AngularVelocity': '*', 'AnimationConstraint': '*',
		'BallSocketConstraint': '*', 'CylindricalConstraint': '*', 'HingeConstraint': '*', 'LinearVelocity': '*', 'LineForce': '*',
		'NoCollisionConstraint': '*', 'Plane': '*', 'PlaneConstraint': '*', 'PrismaticConstraint': '*', 'RigidConstraint': '*', 'RodConstraint': '*',
		'RopeConstraint': '*', 'SlidingBallConstraint': '*', 'SpringConstraint': '*', 'Torque': '*', 'TorsionSpringConstraint': '*',
		'UniversalConstraint': '*', 'VectorForce': '*', 'WeldConstraint': '*',
		'JointInstance': '*', 'Weld': '*', 'Motor6D': '*', 'Motor': '*', 'Snap': '*', 'Glue': '*', 'ManualWeld': '*', 'ManualGlue': '*',
		'Rotate': '*', 'RotateP': '*', 'RotateV': '*', 'VelocityMotor': '*',
		'BodyMover': '*', 'BodyForce': '*', 'BodyGyro': '*', 'BodyPosition': '*', 'BodyVelocity': '*', 'BodyAngularVelocity': '*',
		'BodyThrust': '*', 'RocketPropulsion': '*',
		'Attachment': '*', 'PhysicsService': '*', 'WorldRoot': '*',
		'Workspace': ['Gravity', 'AirDensity', 'GlobalWind', 'FallenPartsDestroyHeight', 'PhysicsSteppingMethod', 'TouchesUseCollisionGroups',
			'FluidForces', 'AirTurbulenceIntensity', 'MeshPartHeadsAndAccessories', 'GetPhysicsThrottling',
			'GetRealPhysicsFPS', 'GetNumAwakeParts', 'JoinToOutsiders', 'UnjoinFromOutsiders'],
		'BasePart': ['Anchored', 'AssemblyAngularVelocity', 'AssemblyCenterOfMass', 'AssemblyLinearVelocity', 'AssemblyMass', 'AssemblyRootPart',
			'CanCollide', 'CanTouch', 'CanQuery', 'CollisionGroup', 'CenterOfMass', 'CustomPhysicalProperties', 'CurrentPhysicalProperties',
			'Mass', 'Massless', 'RootPriority', 'EnableFluidForces', 'Material', 'ApplyAngularImpulse', 'ApplyImpulse', 'ApplyImpulseAtPosition',
			'CanCollideWith', 'GetConnectedParts', 'GetJoints', 'GetMass', 'GetNoCollisionConstraints', 'GetRootPart', 'GetTouchingParts',
			'GetVelocityAtPosition', 'IsGrounded', 'Touched', 'TouchEnded', 'BreakJoints', 'MakeJoints', 'ExtentsCFrame', 'ExtentsSize'],
		'Humanoid': '*',
		'ControllerManager': '*', 'ControllerBase': '*', 'ControllerSensor': '*', 'ControllerPartSensor': '*', 'GroundController': '*',
		'AirController': '*', 'ClimbController': '*', 'SwimController': '*',
		'Seat': '*', 'VehicleSeat': '*', 'SkateboardPlatform': [],
		'Terrain': ['WaterWaveSize', 'WaterWaveSpeed', 'FillBlock', 'FillBall'],
	},
	'enums': ['HumanoidStateType', 'ActuatorType', 'ActuatorRelativeTo', 'AlignType', 'OrientationAlignmentMode', 'PositionAlignmentMode',
		'VelocityConstraintMode', 'ForceLimitMode', 'PhysicsSteppingMethod', 'RaycastFilterType',
		'HumanoidRigType', 'HumanoidDisplayDistanceType', 'HumanoidHealthDisplayType', 'HumanoidCollisionType',
		'SensorMode', 'SensorUpdateType', 'Material', 'FluidForces', 'NormalId', 'PartType', 'CollisionFidelity', 'RenderFidelity'],
	'datatypes': ['RaycastParams', 'RaycastResult', 'OverlapParams', 'PhysicalProperties'],
	'libraries': [],
}

def load(kind, name):
	path = os.path.join(REF, kind, f'{name}.yaml')
	if not os.path.exists(path):
		return None
	return yaml.safe_load(open(path, encoding='utf8'))

def usable(item):
	tags = item.get('tags') or []
	if item.get('deprecation_message') or 'Deprecated' in tags or 'Hidden' in tags or 'NotScriptable' in tags or 'NotBrowsable' in tags:
		return False
	security = item.get('security')
	if isinstance(security, dict):
		return security.get('read') == 'None'
	return security in (None, 'None')

def surface(spec):
	entries, missing = [], []
	for cls, members in spec['classes'].items():
		doc = load('classes', cls)
		if doc is None:
			missing.append(f'class {cls}')
			continue
		if doc.get('deprecation_message'):
			continue
		pool = {}
		for kind in ('properties', 'methods', 'events', 'callbacks'):
			for item in doc.get(kind) or []:
				short = item['name'].split('.', 1)[-1].split(':', 1)[-1]
				pool[short] = (kind, item)
		names = [n for n in pool if usable(pool[n][1])] if members == '*' else members
		for short in names:
			if short not in pool:
				missing.append(f'{cls}.{short}')
				continue
			kind, item = pool[short]
			if not usable(item):
				continue
			sep = ':' if kind == 'methods' else '.'
			entries.append({'name': f'{cls}{sep}{short}', 'kind': kind[:-1] if kind != 'properties' else 'property', 'url': f'{BASE}/classes/{cls}#{short}'})
	for enum in dict.fromkeys(spec['enums']):
		doc = load('enums', enum)
		if doc is None:
			missing.append(f'enum {enum}')
			continue
		if doc.get('deprecation_message'):
			continue
		for item in doc.get('items') or []:
			if item.get('deprecation_message') or 'Deprecated' in (item.get('tags') or []):
				continue
			entries.append({'name': f'Enum.{enum}.{item["name"]}', 'kind': 'enum item', 'url': f'{BASE}/enums/{enum}'})
	for dt in spec['datatypes']:
		doc = load('datatypes', dt)
		if doc is None:
			missing.append(f'datatype {dt}')
			continue
		for kind in ('constructors', 'properties', 'methods', 'functions', 'constants'):
			for item in doc.get(kind) or []:
				if item.get('deprecation_message') or 'Deprecated' in (item.get('tags') or []):
					continue
				short = item['name'].split('.', 1)[-1].split(':', 1)[-1]
				entries.append({'name': item['name'], 'kind': {'constructors': 'constructor', 'properties': 'property', 'methods': 'method', 'functions': 'function', 'constants': 'constant'}[kind], 'url': f'{BASE}/datatypes/{dt}#{short}'})
	for lib in spec['libraries']:
		doc = load('libraries', lib)
		if doc is None:
			missing.append(f'library {lib}')
			continue
		for item in doc.get('functions') or []:
			short = item['name'].split('.', 1)[-1]
			entries.append({'name': item['name'], 'kind': 'function', 'url': f'{BASE}/libraries/{lib}#{short}'})
	seen, unique = set(), []
	for e in entries:
		if e['name'] in seen:
			continue
		seen.add(e['name'])
		unique.append(e)
	return unique, missing

rev = subprocess.run(['git', '-C', DOCS, 'rev-parse', 'HEAD'], capture_output=True, text=True).stdout.strip()
for name, spec in (('networking', NETWORKING), ('physics', PHYSICS)):
	entries, missing = surface(spec)
	out = {'source': f'docs https://github.com/Roblox/creator-docs/tree/{rev}/content/en-us/reference/engine', 'entries': entries}
	with open(os.path.join(OUT, f'{name}.json'), 'w', encoding='utf8', newline='\n') as f:
		f.write(json.dumps(out, indent='\t', ensure_ascii=False) + '\n')
	print(name, len(entries), 'missing:', missing)
