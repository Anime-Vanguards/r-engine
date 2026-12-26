-- After weld_places_settled.luau: which writes make a joint that has held its parts for some frames count as new again, what order they
-- come in, and at which points of a frame a new one has been taken up. A holds B 3 studs off; A is moved and the joint switched off with
-- nothing reading B: B went along ("A 100 B 103") or stands where it was ("B 3"; "B 13" where the joint had not placed it at all).
P.sync()
workspace.Gravity = 0
local RunService = game:GetService("RunService")
if RunService:IsClient() then
	-- (Roblox's camera script reads every part at its binding, by its queries: weld_places_bindings.luau)
	workspace.CurrentCamera.CameraType = Enum.CameraType.Scriptable
end
local At = 0
local Far = Vector3.new(0, 0, 100)
local function Part(Set, Name, Size, Z)
	local Made = Instance.new("Part")
	Made.Name, Made.Size, Made.CanCollide, Made.Position, Made.Parent = Name, Vector3.one * Size, false, Vector3.new(Set.X, 50, Z), Set.M
	Set[Name] = Made
	return Made
end
local function Join(X, Y, Offset, Kind)
	local Joint = Instance.new(Kind or "Weld")
	Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = X, Y, Offset, X
	return Joint
end
local function Loose()
	At += 40
	local Set = { X = At, M = Instance.new("Model") }
	Part(Set, "A", 4, 0)
	Part(Set, "B", 2, 13)
	Set.M.Parent = workspace
	return Set
end
local function Hold(Set)
	Set.J = Join(Set.A, Set.B, CFrame.new(0, 0, 3))
	return Set
end
local function Settle()
	for _ = 1, 4 do
		task.wait()
	end
end
local function Move(Set)
	Set.A.CFrame += Far
end
local function Off(Set)
	Set.J.Enabled = false
end
local function Show(Label, Set)
	print(`{Label}: A {string.format("%.0f", Set.A.Position.Z)} B {string.format("%.0f", Set.B.Position.Z)}`)
end
local function Another(Set)
	Join(Set.A, Part(Set, "D", 1, 60), CFrame.new(0, 5, 0))
end
local function Ray()
	return workspace:Raycast(Vector3.yAxis * 900, Vector3.yAxis)
end
local function Between(Class, X, Y)
	local Made = Instance.new(Class)
	local From, To = Instance.new("Attachment"), Instance.new("Attachment")
	From.Parent, To.Parent = X, Y
	Made.Attachment0, Made.Attachment1, Made.Parent = From, To, X
end
-- 1: a write, then A moved, then off
local Writes = {
	{ "B.Material", function(Set) Set.B.Material = Enum.Material.Ice end },
	{ "A.Material", function(Set) Set.A.Material = Enum.Material.Ice end },
	{ "B.CustomPhysicalProperties", function(Set) Set.B.CustomPhysicalProperties = PhysicalProperties.new(2, 0.3, 0.5) end },
	{ "B.CustomPhysicalProperties, the same density", function(Set) Set.B.CustomPhysicalProperties = PhysicalProperties.new(0.7, 0.9, 0.9) end },
	{ "B.Shape", function(Set) Set.B.Shape = Enum.PartType.Ball end },
	{ "B.Color", function(Set) Set.B.Color = Color3.new(1, 0, 0) end },
	{ "B.CanCollide", function(Set) Set.B.CanCollide = true end },
	{ "B.CanQuery", function(Set) Set.B.CanQuery = false end },
	{ "B.Name", function(Set) Set.B.Name = "Torso" end },
	{ "A.Name", function(Set) Set.A.Name = "Torso" end },
	{ "B.Size as it is", function(Set) Set.B.Size = Set.B.Size end },
	{ "B.Massless as it is", function(Set) Set.B.Massless = false end },
	{ "B.RootPriority as it is", function(Set) Set.B.RootPriority = 0 end },
	{ "A.Massless", function(Set) Set.A.Massless = true end },
	{ "B.CollisionGroup", function(Set) Set.B.CollisionGroup = "Default" end },
	{ "B put in a Folder", function(Set)
		local Folder = Instance.new("Folder")
		Folder.Parent = Set.M
		Set.B.Parent = Folder
	end },
	{ "the joint put under B", function(Set) Set.J.Parent = Set.B end },
	{ "the joint out and in", function(Set) Set.J.Parent = nil Set.J.Parent = Set.A end },
	{ "Part1 cleared and set", function(Set) Set.J.Part1 = nil Set.J.Part1 = Set.B end },
	{ "Part1 as it is", function(Set) Set.J.Part1 = Set.B end },
	{ "C1 written", function(Set) Set.J.C1 = CFrame.new(0, 0, 1) end },
	{ "a WeldConstraint between other parts", function(Set)
		local X, Y = Part(Set, "X", 1, 80), Part(Set, "Y", 1, 90)
		local Weld = Instance.new("WeldConstraint")
		Weld.Part0, Weld.Part1, Weld.Parent = X, Y, X
	end },
	{ "a RopeConstraint to another part", function(Set) Between("RopeConstraint", Set.A, Part(Set, "D", 1, 5)) end },
	{ "a HingeConstraint to another part", function(Set) Between("HingeConstraint", Set.B, Part(Set, "D", 1, 5)) end },
	{ "a NoCollisionConstraint to another part", function(Set)
		local No = Instance.new("NoCollisionConstraint")
		No.Part0, No.Part1, No.Parent = Set.A, Part(Set, "D", 1, 60), Set.A
	end },
	{ "an Attachment in B", function(Set) Instance.new("Attachment").Parent = Set.B end },
	{ "a SpecialMesh in B", function(Set) Instance.new("SpecialMesh").Parent = Set.B end },
	{ "B's children cleared", function(Set) Set.B:ClearAllChildren() end },
	{ "A.CFrame as it is", function(Set) Set.A.CFrame = Set.A.CFrame end },
	{ "B's AssemblyAngularVelocity", function(Set) Set.B.AssemblyAngularVelocity = Vector3.yAxis end },
	{ "an impulse", function(Set) Set.B:ApplyImpulse(Vector3.yAxis) end },
}
local Sets = {}
for Index, Write in Writes do
	Sets[Index] = Hold(Loose())
end
Settle()
for Index, Write in Writes do
	local Set = Sets[Index]
	Write[2](Set)
	Move(Set)
	Off(Set)
	Show(`held, {Write[1]}, A moved, off`, Set)
end
-- 2: in which order
local Orders = {
	{ "moved, another joined, off", { Move, Another, Off } },
	{ "another joined, moved, moved, off", { Another, Move, Move, Off } },
	{ "another joined, a ray, moved, off", { Another, Ray, Move, Off } },
	{ "another joined, moved, a ray, moved, off", { Another, Move, Ray, Move, Off } },
	{ "another joined, moved, a ray, off", { Another, Move, Ray, Off } },
	{ "another joined, a ray, another joined, moved, off", { Another, Ray, Another, Move, Off } },
	{ "another joined, moved, B read, moved, off", { Another, Move, function(Set) return Set.B.CFrame end, Move, Off } },
	{ "another joined, C0 written, off", { Another, function(Set) Set.J.C0 = CFrame.new(0, 0, 5) end, Off } },
	{ "another joined, C0 written, moved, off", { Another, function(Set) Set.J.C0 = CFrame.new(0, 0, 5) end, Move, Off } },
	{ "C0 written, a ray, off", { function(Set) Set.J.C0 = CFrame.new(0, 0, 5) end, Ray, Off } },
	{ "C0 written, moved, C0 written, off", { function(Set) Set.J.C0 = CFrame.new(0, 0, 5) end, Move, function(Set) Set.J.C0 = CFrame.new(0, 0, 7) end, Off } },
	{ "moved, B anchored, B freed, moved, off", { Move, function(Set) Set.B.Anchored = true Set.B.Anchored = false end, Move, Off } },
}
Sets = {}
for Index in Orders do
	Sets[Index] = Hold(Loose())
end
Settle()
for Index, Order in Orders do
	for _, Do in Order[2] do
		Do(Sets[Index])
	end
	Show(`held, {Order[1]}`, Sets[Index])
end
-- 3: parts that have been there for some frames, joined now
local Lates = {
	{ "off", { Off } },
	{ "moved, off", { Move, Off } },
	{ "C0 written, off", { function(Set) Set.J.C0 = CFrame.new(0, 0, 5) end, Off } },
	{ "C0 written, moved, off", { function(Set) Set.J.C0 = CFrame.new(0, 0, 5) end, Move, Off } },
	{ "a ray, moved, off", { Ray, Move, Off } },
}
Sets = {}
for Index in Lates do
	Sets[Index] = Loose()
end
Settle()
for Index, Late in Lates do
	local Set = Hold(Sets[Index])
	for _, Do in Late[2] do
		Do(Set)
	end
	Show(`parts of some frames ago joined, {Late[1]}`, Set)
end
-- 4: made and joined at one point of a frame, moved and let go at another
local Points = { "PreAnimation", "PreSimulation", "Stepped", "PostSimulation", "Heartbeat", "a wait" }
if RunService:IsClient() then
	table.insert(Points, 1, "PreRender")
end
local function On(Point, Do)
	if Point == "a wait" then
		task.delay(0, Do)
	else
		RunService[Point]:Once(Do)
	end
end
for _, First in Points do
	for _, Last in Points do
		local Done
		On(First, function()
			local Set = Hold(Loose())
			On(Last, function()
				Move(Set)
				Off(Set)
				Done = Set
			end)
		end)
		while not Done do
			task.wait()
		end
		Show(`joined at {First}, moved and off at the next {Last}`, Done)
	end
end
