-- parity: loopback physics=on project=stepping-fixed
-- parity-page: physics group="Humanoids"
-- Characters welded to each other, each with a Humanoid of its own: how fast they go when one walks, all do, or each its own way.
-- All of them steer the velocity of the assembly's root part (the later made one's HumanoidRootPart, of two alike), in each tick one
-- after the other, in the order GetConnectedParts(true) lists their root parts from the assembly's root (studio_humanoid_turns.luau).
-- Each counts what those before it gave as it does a BodyForce, with no more than its feet can hold.
-- So a pair that doesn't turn keeps any speed at which the two hold each other: from rest, and from a walk before the weld. Each turns
-- it as it would alone, and brakes its spin so: two under a torque spin half as fast as one with their inertia would. First two of the
-- server's, R6, 5 studs apart (A stands at z 0, B at 5, C at 10, D at 15), then R15, other masses, speeds and roots, forces on them,
-- then three and four, in a row or round the root. Last the player's own character and a rig, made before it or after it, on the
-- client. (All with Fixed stepping: Adaptive isn't measured.)
-- members: BasePart.AssemblyRootPart, BasePart.RootPriority
local RunService = game:GetService("RunService")
local Heartbeat = RunService.Heartbeat
local Players = game:GetService("Players")
local V = Vector3.new
local WALKS = { x = V(1, 0, 0), z = V(0, 0, 1), w = V(-1, 0, 0), o = Vector3.zero }
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
-- (Places: 2 where nothing turns, 1 where the last of a turn may still be there)
local function Speed(Part, Places)
	local Velocity = Part.AssemblyRootPart.AssemblyLinearVelocity
	local function One(Value)
		return (string.format(`%.{Places}f`, Value):gsub("^%-(0%.0+)$", "%1"))
	end
	return `{One(Velocity.X)} {One(Velocity.Z)}`
end
local function Weld(Part0, Part1)
	local Joint = Instance.new("WeldConstraint")
	Joint.Part0, Joint.Part1, Joint.Parent = Part0, Part1, Part0
end
--- server
Players.CharacterAutoLoads = false
local Player = P.player()
local Floor = Instance.new("Part")
Floor.Name, Floor.Anchored, Floor.Size, Floor.Position, Floor.Parent = "Floor", true, V(2000, 1, 2000), V(0, -0.5, 0), workspace
local Spawn = Instance.new("SpawnLocation")
Spawn.Anchored, Spawn.CanCollide, Spawn.CanQuery, Spawn.Size, Spawn.Position, Spawn.Parent = true, false, false, V(4, 1, 4), V(0, -0.5, 0), workspace
local Masters = {}
for _, Type in { "R6", "R15" } do
	Masters[Type] = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType[Type])
	local Animate = Masters[Type]:FindFirstChild("Animate")
	if Animate then
		Animate:Destroy()
	end
end
local function Make(Type, Name, Position, Turns)
	local Model = Masters[Type]:Clone()
	Model.Name = Name
	Model:PivotTo(CFrame.new(Position))
	Model.Humanoid.AutoRotate = Turns
	Model.Parent = workspace
	Model.HumanoidRootPart:SetNetworkOwner(nil)
	return Model
end
local function Heavy(Model)
	for _, Part in Model:GetDescendants() do
		if Part:IsA("BasePart") then
			Part.CustomPhysicalProperties = PhysicalProperties.new(2.8, 0.3, 0.5)
		end
	end
end
local function Force(Root)
	local Body = Instance.new("BodyForce")
	Body.Force, Body.Parent = V(4000, 0, 0), Root
end
local function Mover(Class, Root)
	local At, Body = Instance.new("Attachment"), Instance.new(Class)
	At.Parent = Root
	Body.Attachment0, Body.RelativeTo, Body.Parent = At, Enum.ActuatorRelativeTo.World, Root
	return Body
end
local function Vector(Root)
	local Body = Mover("VectorForce", Root)
	Body.ApplyAtCenterOfMass, Body.Force = true, V(4000, 0, 0)
end
local function Turn(Root)
	Mover("Torque", Root).Torque = V(0, 40000, 0)
end
-- Order they are made in, their walks (A's, B's, C's), whether they turn; Before: they walk before the weld
local CASES = {}
for _, Turns in { false, true } do
	for _, Order in { "AB", "BA" } do
		for _, Walks in { "xo", "ox", "xx", "xz", "xw" } do
			-- (turning, the two walks at right angles end at one or another of the speeds that balance)
			if not (Turns and Walks == "xz") then
				table.insert(CASES, { Order, Walks, Turns })
			end
		end
	end
end
for _, Case in {
	{ "AB", "xo", false, Before = true },
	{ "AB", "ox", false, Before = true },
	{ "BA", "xo", false, Before = true },
	{ "AB", "xo", false, Type = "R15" },
	{ "AB", "ox", false, Type = "R15", Before = true },
	{ "AB", "xw", false, Type = "R15", What = "B 4 times as heavy", Do = function(_, B) Heavy(B) end },
	{ "AB", "xo", false, Before = true, What = "WalkSpeed 8", Do = function(A, B) A.Humanoid.WalkSpeed, B.Humanoid.WalkSpeed = 8, 8 end },
	{ "AB", "xo", false, What = "WalkSpeed 32", Do = function(A) A.Humanoid.WalkSpeed = 32 end },
	{ "AB", "xo", false, What = "A's root part the root", Do = function(A) A.HumanoidRootPart.RootPriority = 5 end },
	{ "AB", "ox", false, What = "A's root part the root", Do = function(A) A.HumanoidRootPart.RootPriority = 5 end },
	{ "AB", "ox", false, What = "A in PlatformStand", Do = function(A) A.Humanoid.PlatformStand = true end },
	{ "AB", "oo", false },
	{ "AB", "oo", false, What = "a BodyForce of 4000", Then = Force },
	{ "AB", "xo", false, What = "a BodyForce of 4000", Then = Force },
	{ "AB", "ox", false, What = "a BodyForce of 4000", Then = Force },
	{ "AB", "xo", false, What = "a VectorForce of 4000", Then = Vector },
	{ "AB", "oo", false, What = "a Torque of 40000", Then = Turn, Spins = true },
	{ "ABC", "ooo", false, What = "a Torque of 40000", Then = Turn, Spins = true },
	{ "ABC", "xoo", false },
	{ "ABC", "oxo", false },
	{ "ABC", "xzo", false },
	{ "ABC", "oxx", false },
	{ "ABC", "xxo", false },
	{ "BCA", "oox", false },
	{ "BCA", "oxz", false },
	{ "ABCD", "xooo", false },
	-- (two or three that hang from the root alike)
	{ "ACB", "xoo", false, Welds = "AB BC" },
	{ "ACB", "xoo", false, Welds = "BC AB" },
	{ "ACB", "xoz", false, Welds = "AB BC" },
	{ "ACDB", "xooo", false, Welds = "AB CB DB" },
	{ "ACDB", "ooxo", false, Welds = "AB CB DB" },
	{ "ACDB", "ooox", false, Welds = "DB CB AB" },
	-- (one of the two has a third behind it)
	{ "ABCD", "ooxo", false, Welds = "DA DB BC" },
	{ "ABCD", "xooo", false, Welds = "DA DB BC" },
	{ "ABCD", "oxoo", false, Welds = "DA DB BC" },
	{ "ABCD", "ooxo", false, Welds = "DB DA BC" },
	{ "ABCD", "xooo", false, Welds = "DB DA BC" },
	{ "ABCD", "ooxo", false, Welds = "DB BC DA" },
} do
	table.insert(CASES, Case)
end
P.meet("ready")
local Runs = {}
for Index, Case in CASES do
	local Models = {}
	for Name in Case[1]:gmatch(".") do
		Models[Name] = Make(Case.Type or "R6", Name, V((Index - 1) % 8 * 90 - 600, 3.1, (Index - 1) // 8 * 60 - 400 + (Name:byte() - 65) * 5), Case[3])
	end
	if Case.Do then
		Case.Do(Models.A, Models.B)
	end
	Runs[Index] = Models
	if Index % 8 == 0 then
		Heartbeat:Wait()
	end
end
local function Walk(Index)
	for Name, Model in Runs[Index] do
		local At = Name:byte() - 64
		Model.Humanoid:Move(WALKS[CASES[Index][2]:sub(At, At)])
	end
end
Hold(1)
for Index, Case in CASES do
	if Case.Before then
		Walk(Index)
	end
end
Hold(0.5)
for Index, Case in CASES do
	local Models = Runs[Index]
	for One, Other in (Case.Welds or ({ [2] = "AB", [3] = "AB BC", [4] = "AB BC CD" })[#Case[1]]):gmatch("(%a)(%a)") do
		Weld(Models[One].HumanoidRootPart, Models[Other].HumanoidRootPart)
	end
	if not Case.Before then
		Walk(Index)
	end
	if Case.Then then
		Case.Then(Models.A.HumanoidRootPart)
	end
end
Hold(1.5)
for Index, Case in CASES do
	local Models = Runs[Index]
	local Root = Models.A.HumanoidRootPart.AssemblyRootPart
	print(`{Case.Type or "R6"} {Case[1]}, walk {Case[2]}{if Case.Before then " before the weld too" else ""}{if Case[3] then ", turning" else ""}{if Case.What then `, {Case.What}` else ""}{if Case.Welds then `, welds {Case.Welds}` else ""}: {if Case.Spins then string.format("spins at %.2f", Root.AssemblyAngularVelocity.Y) else Speed(Root, if Case[3] then 1 else 2)}, root {Root.Parent.Name}`)
end
for _, Models in Runs do
	for _, Model in Models do
		Model:Destroy()
	end
end
-- The player's own character and a rig
for _, First in { true, false } do
	local Rig = First and Make("R15", "Rig", V(0, 3.2, 5), false)
	P.meet(`rig {First}`)
	Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
	local Character = Player.Character
	Hold(0.5)
	Rig = Rig or Make("R15", "Rig", V(0, 3.2, 5), false)
	Hold(0.5)
	P.meet(`made {First}`)
	P.meet(`walks {First}`)
	local Root = Character.HumanoidRootPart
	Rig:PivotTo(Root.CFrame + V(0, 0, 5))
	Weld(Root, Rig.HumanoidRootPart)
	Root:SetNetworkOwner(Player)
	P.meet(`welded {First}`)
	P.meet(`read {First}`)
	Rig:Destroy()
	Character:Destroy()
end
P.meet("over")
--- client
local Player = P.player()
P.meet("ready")
for _, First in { true, false } do
	P.meet(`rig {First}`)
	P.meet(`made {First}`)
	local Character = Player.Character
	local Humanoid = Character:WaitForChild("Humanoid")
	local Root = Character:WaitForChild("HumanoidRootPart")
	Humanoid.AutoRotate = false
	-- (after the player's control scripts, which call Move with nothing each frame)
	RunService:BindToRenderStep("Walk", Enum.RenderPriority.Character.Value + 1, function()
		Humanoid:Move(WALKS.x)
	end)
	Hold(0.5)
	P.meet(`walks {First}`)
	P.meet(`welded {First}`)
	Hold(1)
	-- (before the weld the player walks; the server's weld and its rig's place reach the client in steps, so the slower one ends anywhere from 0 to 4.81)
	print(`the player's {Humanoid.RigType.Name}, a rig {if First then "before" else "after"} it, the player walks: {if First then `from 0 to 4.82 {Root.AssemblyLinearVelocity.X > -0.01 and Root.AssemblyLinearVelocity.X < 4.82}` else Speed(Root, 2)}, root {if Root.AssemblyRootPart == Root then "the player's" else Root.AssemblyRootPart.Parent.Name}, state {Humanoid:GetState().Name}`)
	RunService:UnbindFromRenderStep("Walk")
	P.meet(`read {First}`)
end
P.meet("over")
