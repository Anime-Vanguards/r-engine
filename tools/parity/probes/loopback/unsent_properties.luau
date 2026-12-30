-- parity: loopback physics=on
-- parity-page: networking group="Replication"
-- Properties a client never gets, and properties it gets with the whole instance alone: every property of these classes that a
-- script can write and that does not arrive each way, with an ordinary one of each class beside them. The server writes each on
-- an instance that is there before the player joins, on one it makes later, on one the client has already, and on one that is out in
-- ServerStorage at the time and comes back; it reads each back, and says how many hold what it wrote. "Changed" is there where the
-- client heard it, whether or not the value arrived. Then a Humanoid's CameraOffset in the Workspace, a part's velocities in the
-- Workspace and in WorldModels, a property that names a part the client gets later, and what a copy reads as it comes back that the
-- client itself had put into the Workspace meanwhile.
local Storage = game:GetService("ReplicatedStorage")
local Vector, Turn = Vector3.new(1, 2, 3), CFrame.new(1, 2, 3)
local FACE = "ChinRaiser ChinRaiserUpperLip Corrugator EyesLookDown EyesLookLeft EyesLookRight EyesLookUp FlatPucker Funneler JawDrop JawLeft JawRight LeftBrowLowerer LeftCheekPuff LeftCheekRaiser LeftDimpler LeftEyeClosed LeftEyeUpperLidRaiser LeftInnerBrowRaiser LeftLipCornerDown LeftLipCornerPuller LeftLipStretcher LeftLowerLipDepressor LeftNoseWrinkler LeftOuterBrowRaiser LeftUpperLipRaiser LipPresser LipsTogether LowerLipSuck MouthLeft MouthRight Pucker RightBrowLowerer RightCheekPuff RightCheekRaiser RightDimpler RightEyeClosed RightEyeUpperLidRaiser RightInnerBrowRaiser RightLipCornerDown RightLipCornerPuller RightLipStretcher RightLowerLipDepressor RightNoseWrinkler RightOuterBrowRaiser RightUpperLipRaiser TongueDown TongueOut TongueUp UpperLipSuck"
local Face = {}
for _, Name in string.split(FACE, " ") do
	Face[Name] = 0.5
end
local ROWS = {
	{ "Part", { Transparency = 0.5, Elasticity = 0.9, Friction = 0.9, LocalTransparencyModifier = 0.5, AssemblyLinearVelocity = Vector, AssemblyAngularVelocity = Vector } },
	{ "Humanoid", { WalkSpeed = 20, CameraOffset = Vector, TargetPoint = Vector } },
	{ "Motor6D", { C0 = Turn, Transform = Turn, CurrentAngle = 0.5 } },
	{ "Motor", { C0 = Turn, CurrentAngle = 0.5 } },
	{ "Bone", { CFrame = Turn, Transform = Turn } },
	{ "AnimationConstraint", { MaxForce = 5, Transform = Turn } },
	{ "FaceControls", Face },
	{ "AnimationPlayer", { Speed = 2, TimePosition = 1 } },
	{ "Decal", { Transparency = 0.5, Shiny = 5, Specular = 0.5, LocalTransparencyModifier = 0.5 } },
	{ "Beam", { Width0 = 3, LocalTransparencyModifier = 0.5 } },
	{ "ParticleEmitter", { Rate = 3, LocalTransparencyModifier = 0.5 } },
	{ "BillboardGui", { MaxDistance = 50, DistanceStep = 5 } },
	{ "Team", { AutoAssignable = false, AutoColorCharacters = false, Score = 5 } },
	{ "LocalizationTable", { SourceLocaleId = "fr-fr", Root = "Named" } },
	{ "AirController", { MoveMaxForce = 5, LinearImpulse = Vector } },
	{ "BuoyancySensor", { UpdateType = Enum.SensorUpdateType.Manual, FullySubmerged = true, TouchingSurface = true } },
	{ "ControllerPartSensor", { SearchDistance = 5, HitFrame = Turn, HitNormal = Vector3.xAxis, SensedMaterial = Enum.Material.Wood, SensedPart = "Named" } },
	{ "PhysicsActivitySensor", { Position = Vector, Size = Vector } },
	{ "RotateP", { C0 = Turn, BaseAngle = 0.5 } },
	{ "EulerRotationCurve", { RotationOrder = Enum.RotationOrder.ZYX } },
	{ "FloorWire", { Color3 = Color3.new(1, 0, 0), CycleOffset = 0.5, Texture = "rbxassetid://1", TextureSize = Vector2.new(2, 3), Velocity = 5, WireRadius = 0.5 } },
	{ "WireframeHandleAdornment", { Thickness = 3, Scale = Vector } },
	{ "TeleportOptions", { ServerInstanceId = "Here", ReservedServerAccessCode = "There", ShouldReserveServer = true } },
	{ "ReflectionMetadataClass", { Insertable = false, ExplorerOrder = 5 } },
	{ "RenderingTest", { CFrame = Turn, ComparisonDiffThreshold = 5, ComparisonMethod = Enum.RenderingTestComparisonMethod.diff, ComparisonPsnrThreshold = 5, Description = "Text", FieldOfView = 50, PerfTest = true, QualityAuto = true, QualityLevel = 5, RenderingTestFrameCount = 5, ShouldSkip = true, Ticket = "Text", Timeout = 5 } },
	{ "RenderingTest", { Orientation = Vector, Position = Vector }, "RenderingTest placed" },
}
for _, Row in ROWS do
	Row[3] = Row[3] or Row[1]
end
-- Parts in a world: the name of its WorldModel (none: the Workspace itself) and where that is, and whether the part is anchored
local BELTS = {
	{ "an anchored part in the Workspace", nil, nil, true },
	{ "one in a WorldModel in the Workspace", "Within", "Workspace", true },
	{ "a loose one there", "WithinLoose", "Workspace", false },
	{ "one in a WorldModel in ReplicatedStorage", "Outside", "ReplicatedStorage", true },
	{ "a loose one there", "OutsideLoose", "ReplicatedStorage", false },
}
local SPEEDS = { AssemblyLinearVelocity = Vector, AssemblyAngularVelocity = Vector }
local AWAITED = {}
for _, Case in { "left", "cleared", "renamed", "made later", "away and back" } do
	table.insert(AWAITED, { "ControllerPartSensor", "SensedPart", Case })
	table.insert(AWAITED, { "ObjectValue", "Value", Case })
end
local STRAYS = { FloorWire = { Velocity = 5, Color3 = Color3.new(1, 0, 0) }, Part = { AssemblyLinearVelocity = Vector, Transparency = 0.5, CFrame = Turn } }
local function Same(A, B)
	if typeof(A) == "number" and typeof(B) == "number" then
		return math.abs(A - B) < 1e-4
	elseif typeof(A) == "Vector3" then
		return (A - B).Magnitude < 0.01 -- (an Orientation arrives rounded)
	elseif typeof(A) == "Instance" then
		return A.Name == B
	end
	return A == B
end
local function Named(Properties)
	local Names = {}
	for Name in Properties do
		table.insert(Names, Name)
	end
	table.sort(Names)
	return Names
end
-- Writes and reads each back: counts them, and names the ones that don't read as written
local Written, Kept, Lost = 0, 0, {}
local function Write(Item, Properties)
	for _, Name in Named(Properties) do
		local Value = Properties[Name]
		local Was = Item[Name]
		pcall(function() Item[Name] = if Value == "Named" then Storage.Named else Value end)
		Written += 1
		if Same(Item[Name], Value) and not Same(Was, Value) then
			Kept += 1
		else
			table.insert(Lost, `{Item.Name}.{Name} from {Was} to {Item[Name]}`)
		end
	end
end
local function Check(When)
	print(`{When}: {Kept} of {Written} writes read back as written{if #Lost == 0 then "" else ", not " .. table.concat(Lost, ", ")}`)
	Written, Kept, Lost = 0, 0, {}
end
local function Bare()
	local Model = Instance.new("Model")
	for _, Name in { "HumanoidRootPart", "Head" } do
		local Part = Instance.new("Part")
		Part.Name = Name
		Part.Anchored = true
		Part.Position = Vector3.new(0, 50, 0)
		Part.Parent = Model
	end
	Instance.new("Humanoid").Parent = Model
	return Model
end
--- server
local Named = Instance.new("Part")
Named.Name = "Named"
Named.Parent = Storage
local function Set(Tag, Written)
	local Folder = Instance.new("Folder")
	Folder.Name = Tag
	for _, Row in ROWS do
		local Item = Instance.new(Row[1])
		Item.Name = Row[3]
		-- (a Bone goes into a part alone)
		if not pcall(function() Item.Parent = Folder end) then
			local Holder = Instance.new("Part")
			Holder.Name = "Holder"
			Holder.Parent = Folder
			Item.Parent = Holder
		end
		if Written then
			Write(Item, Row[2])
		end
	end
	Folder.Parent = Storage
	return Folder
end
local function WriteAll(Folder)
	for _, Row in ROWS do
		Write(Folder:FindFirstChild(Row[3], true), Row[2])
	end
end
local Later, Away = Set("Later"), Set("Away")
Set("Join", true)
Check("before the join")
local Walker, Own = Bare(), Bare()
Walker.Name, Own.Name = "Walker", "Own"
Walker.Parent, Own.Parent = workspace, workspace
local Belts = {}
for Index, Case in BELTS do
	local Holder = workspace
	if Case[2] then
		Holder = Instance.new("WorldModel")
		Holder.Name = Case[2]
		Holder.Parent = game:GetService(Case[3])
	end
	local Belt = Instance.new("Part")
	Belt.Name = "Belt"
	Belt.Anchored = Case[4]
	Belt.Position = Vector3.new(0, 80, 0)
	Belt.Parent = Holder
	Belts[Index] = Belt
end
-- What a property names is still in ServerStorage at the join
local ServerStorage = game:GetService("ServerStorage")
local Awaited = {}
for _, Case in AWAITED do
	local Item, Part = Instance.new(Case[1]), Instance.new("Part")
	Item.Name, Part.Name = `{Case[1]} {Case[3]}`, "the part"
	Part.Parent = ServerStorage
	if Case[3] ~= "away and back" then
		Item[Case[2]] = Part
	end
	if Case[3] ~= "made later" then
		Item.Parent = Storage
	end
	Awaited[Case] = { Item, Part }
end
-- Whose copy the client puts into the Workspace while they are out
local Strays = {}
for Class in STRAYS do
	local Stray = Instance.new(Class)
	Stray.Name = "Stray" .. Class
	if Class == "Part" then
		Stray.Anchored = true
	end
	Stray.Parent = Storage
	Strays[Class] = Stray
end
Set("Ready")
local Player = P.player()
Player.Character = Own
P.meet("made")
P.meet("read")
Set("Made", true)
Check("made later")
WriteAll(Later)
Check("written later")
Away.Parent = game:GetService("ServerStorage")
Walker.Humanoid.CameraOffset = Vector
Own.Humanoid.CameraOffset = Vector
for _, Belt in Belts do
	Write(Belt, SPEEDS)
end
Check("written later, the velocities")
for Case, Both in Awaited do
	if Case[3] == "cleared" then
		Both[1][Case[2]] = nil
	elseif Case[3] == "renamed" then
		Both[1][Case[2]] = Storage.Named
	elseif Case[3] == "made later" then
		Both[1].Parent = Storage
	elseif Case[3] == "away and back" then
		Both[1].Parent = ServerStorage
	end
end
for _, Stray in Strays do
	Stray.Parent = ServerStorage
end
P.meet("written")
P.meet("written seen")
WriteAll(Away)
Check("written while out")
Away.Parent = Storage
for Class, Stray in Strays do
	Write(Stray, STRAYS[Class])
	Stray.Parent = Storage
end
Check("written while the client had them")
for Case, Both in Awaited do
	if Case[3] == "away and back" then
		Both[1][Case[2]] = Both[2]
		Both[1].Parent = Storage
	end
end
P.meet("named")
P.meet("named seen")
for _, Both in Awaited do
	Both[2].Parent = Storage
end
local Belt = Belts[1]
Walker.Parent, Belt.Parent = nil, nil
task.wait(0.5)
Walker.Parent, Belt.Parent = workspace, workspace
P.meet("back")
P.meet("back seen")
Player.Character = nil
--- client
for _, Tag in { "Later", "Away", "Join", "Ready" } do
	Storage:WaitForChild(Tag, 20)
end
for _, Name in { "Walker", "Own", "Belt", "Within", "WithinLoose" } do
	workspace:WaitForChild(Name, 20)
end
task.wait(1)
local function Item(Tag, Name)
	return Storage[Tag]:FindFirstChild(Name, true)
end
-- (held here: a client lets go of a copy that is out of the game and that no script holds, and makes a new one as it comes back)
local Held, Heard = {}, {}
for _, Tag in { "Later", "Away" } do
	for _, Row in ROWS do
		local Copy = Item(Tag, Row[3])
		table.insert(Held, Copy)
		Copy.Changed:Connect(function(Property)
			Heard[`{Tag} {Row[3]} {Property}`] = true
		end)
	end
end
local Walker, Own = workspace.Walker, workspace.Own
local Belts = {}
for Index, Case in BELTS do
	local Holder = if Case[2] then game:GetService(Case[3]):WaitForChild(Case[2]) else workspace
	Belts[Index] = Holder:WaitForChild("Belt")
end
local function World(When)
	print(`{When}: CameraOffset {Walker.Humanoid.CameraOffset} and the player's own {Own.Humanoid.CameraOffset}`)
	for Index, Case in BELTS do
		print(`{When}: the velocities of {Case[1]}: {Belts[Index].AssemblyLinearVelocity} and {Belts[Index].AssemblyAngularVelocity}`)
	end
end
local Awaited = {}
local function Await(Case)
	local Item = Storage:WaitForChild(`{Case[1]} {Case[3]}`)
	Awaited[Case] = { Item }
	Item:GetPropertyChangedSignal(Case[2]):Connect(function()
		table.insert(Awaited[Case], `Changed to {Item[Case[2]]}`)
	end)
end
for _, Case in AWAITED do
	if Case[3] ~= "made later" then
		Await(Case)
	end
end
local Strays, Entered = {}, {}
for Class, Properties in STRAYS do
	Strays[Class], Entered[Class] = Storage:WaitForChild("Stray" .. Class), {}
end
P.meet("made")
P.meet("read")
P.meet("written")
task.wait(1)
World("written later")
for _, Case in AWAITED do
	if Case[3] == "made later" then
		Await(Case)
	end
end
for Class, Stray in Strays do
	Stray.Parent = workspace
end
Storage.ChildAdded:Connect(function(Child)
	for Class, Stray in Strays do
		if Child == Stray then
			for _, Name in Named(STRAYS[Class]) do
				table.insert(Entered[Class], `{Name} {Stray[Name]}`)
			end
		end
	end
end)
P.meet("written seen")
P.meet("named")
task.wait(0.5)
for _, Case in AWAITED do
	table.insert(Awaited[Case], tostring(Awaited[Case][1][Case[2]]))
end
P.meet("named seen")
P.meet("back")
task.wait(1)
World("back")
for _, Case in AWAITED do
	local Said = Awaited[Case]
	print(`{Case[1]}.{Case[2]} of a part the client lacks, {Case[3]}: {table.concat(Said, ", ", 2)}; with the part there: {Said[1][Case[2]]}`)
end
for _, Class in Named(STRAYS) do
	local Now = {}
	for _, Name in Named(STRAYS[Class]) do
		table.insert(Now, `{Name} {Strays[Class][Name]}`)
	end
	print(`a {Class} that the client had put into the Workspace, as it comes back: {table.concat(Entered[Class], ", ")}; then {table.concat(Now, ", ")}`)
end
for _, Row in ROWS do
	local Ways = {}
	for _, Name in Named(Row[2]) do
		local Way = ""
		for _, Tag in { "Join", "Made", "Later", "Away" } do
			Way ..= if Same(Item(Tag, Row[3])[Name], Row[2][Name]) then ` {string.lower(Tag)}` else " -"
			if Heard[`{Tag} {Row[3]} {Name}`] then
				Way ..= ", Changed"
			end
		end
		Ways[Way] = Ways[Way] or {}
		table.insert(Ways[Way], Name)
	end
	local Keys = {}
	for Way in Ways do
		table.insert(Keys, Way)
	end
	table.sort(Keys)
	for _, Way in Keys do
		print(`{Row[3]}:{Way}: {table.concat(Ways[Way], " ")}`)
	end
end
local Other = 0
for _, Row in ROWS do
	if not table.find(Held, Item("Away", Row[3])) then
		Other += 1
	end
end
print(`of the copies that came back, others than the ones that left: {Other}`)
P.meet("back seen")
