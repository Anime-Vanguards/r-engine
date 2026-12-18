-- An AnimationConstraint's Part0, Part1, C0, C1 and Active from its attachments (through a Bone), and GetJoints' order as
-- a part leaves and comes back with a Rope, Hinge, Weld, Rotate and ball socket on it (measure-constraints/attachment-reads) (no expected file: Studio records it). The calls are the scene's own, under a small PH
-- shim: PH.at runs a step after that many PreSimulation frames, PH.note and PH.watch print, PH.trace keeps nothing.
-- not counted (no entry in the documented lists): AnimationConstraint.Part0, AnimationConstraint.Part1, AnimationConstraint.C0, AnimationConstraint.C1
-- members: BasePart:GetJoints
-- parity: physics=on
local PH = {}
local __Frames = 12
local __Workspace, __Gravity = {}, workspace.Gravity
for _, Child in workspace:GetChildren() do __Workspace[Child] = true end
do
	local RunService = game:GetService("RunService")
	local Steps, Connections, Frame = {}, {}, 0
	function PH.at(At, Step)
		Steps[At] = Steps[At] or {}
		table.insert(Steps[At], Step)
	end
	function PH.note(Label, Value) print(Label .. " " .. tostring(Value)) end
	function PH.part(Props, Parent)
		local Made = Instance.new(Props.ClassName or "Part")
		for Key, Value in Props do
			if Key ~= "ClassName" and Key ~= "Parent" then Made[Key] = Value end
		end
		Made.Parent = Parent or Props.Parent or workspace
		return Made
	end
	function PH.trace(Item) return Item end
	function PH.traceModel(Item) return Item end
	function PH.traceHumanoid(Item) return Item end
	function PH.frame() return Frame end
	PH.rng = Random.new(1)
	function PH.watch(Signal, Label, Format)
		local Connection = Signal:Connect(function(...)
			local Ok, Value = pcall(Format or function(...) return table.concat(table.pack(...), " ") end, ...)
			print("event f" .. Frame .. " " .. Label .. " " .. (if Ok then tostring(Value) else "error"))
		end)
		table.insert(Connections, Connection)
		return Connection
	end
	-- A frame is 1/60 s of simulated time, as tools/physics/prelude.luau counts it: a server that steps at 240 Hz fires
	-- PreSimulation four times a frame. A frame's steps run before the first physics step that starts in it.
	function PH.run(Frames)
		Frames = Frames or __Frames
		for _, Step in Steps[0] or {} do Step() end
		local Time = 0
		while Frame < Frames do
			local Dt = RunService.PreSimulation:Wait()
			local Now = math.floor(Time * 60 + 0.125) + 1
			while Frame < Now and Frame < Frames do
				Frame += 1
				for _, Step in Steps[Frame] or {} do Step() end
			end
			Time += Dt
		end
		for _, Connection in Connections do Connection:Disconnect() end
	end
end
-- the scene, as tools/physics/scenarios/measure-constraints/attachment-reads.luau has it
-- Read both animation attachment frames before stepping and as their parts re-enter the world.
local group = Instance.new("Folder", workspace)
local function part(name, x)
    return PH.part({ Name = name, Anchored = true, Position = Vector3.new(x, 100, 0), CanCollide = false }, group)
end
local function attachment(parent, x)
    local a = Instance.new("Attachment")
    a.Position, a.Parent = Vector3.xAxis * x, parent
    return a
end
local a, b = part("A", 0), part("B", 8)
local u, v = attachment(a, 2), attachment(b, -1)
local drive = Instance.new("AnimationConstraint")
drive.Attachment0, drive.Attachment1, drive.Parent = u, v, group
local function names(parts)
    local list = {}
    for _, item in parts do table.insert(list, item.Name) end
    return table.concat(list, ",")
end
local function read(label)
    PH.note(label, string.format("%s %s %.6g %.6g %s", tostring(drive.Part0), tostring(drive.Part1), drive.C0.X, drive.C1.X, tostring(drive.Active)))
end
read("created")
PH.at(2, function()
    u.Position = Vector3.xAxis * 3
    read("edited")
end)
PH.at(3, function()
    drive.Enabled = false
    read("disabled")
end)
PH.at(4, function()
    drive.Attachment1 = nil
    read("one-end")
end)
PH.at(5, function()
    local bone = Instance.new("Bone", b)
    bone.Position = Vector3.xAxis * 4
    v.Parent = bone
    drive.Attachment1 = v
    read("nested")
end)
local rope, hinge = Instance.new("RopeConstraint"), Instance.new("HingeConstraint")
rope.Name, rope.Attachment0, rope.Attachment1, rope.Parent = "Rope", u, attachment(b, 0), group
hinge.Name, hinge.Attachment0, hinge.Attachment1, hinge.Parent = "Hinge", u, attachment(b, 0), a
local weld, rotation = Instance.new("Weld"), Instance.new("Rotate")
weld.Name, weld.Part0, weld.Part1, weld.Parent = "Weld", a, b, group
rotation.Name, rotation.Part0, rotation.Part1, rotation.Parent = "Rotate", a, b, a
local nested = Instance.new("BallSocketConstraint")
nested.Name, nested.Attachment0, nested.Attachment1, nested.Parent = "Nested", u, v, group
PH.at(6, function()
    PH.note("initial-list", names(a:GetJoints()))
    a.Parent = nil
    a.Parent = group
    PH.note("part-returns", names(a:GetJoints()))
end)
PH.at(7, function()
    rotation.Parent = group
    a.Parent = nil
    a.Parent = group
    PH.note("external-rotate", names(a:GetJoints()))
end)
PH.at(8, function()
    local torsion = Instance.new("TorsionSpringConstraint")
    torsion.LimitEnabled = true
    PH.note("legacy-write", tostring(torsion.LimitsEnabled))
    torsion.LimitsEnabled = false
    PH.note("modern-write", tostring(torsion.LimitEnabled))
    torsion:Destroy()
end)
PH.trace(a, "reference")
PH.run(12)
group:Destroy()

-- (leave the session as the probe found it)
workspace.Gravity = __Gravity
for _, Child in workspace:GetChildren() do
	if not __Workspace[Child] and not Child:IsA("Terrain") and not Child:IsA("Camera") then Child:Destroy() end
end
