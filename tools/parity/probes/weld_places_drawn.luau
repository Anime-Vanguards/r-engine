-- When a joint moves its parts (src/world/joints/unread.rs), after weld_places_late.luau, weld_places_late_after.luau and
-- weld_places_late_moves.luau: parts that were in the Workspace when the last frame was drawn, beside ones made since. A is joined to B,
-- 10 studs from where the joint puts it, and B anchored: "A 0 B 3" where the joint had placed B by then, "A 10 B 13" where it hadn't.
-- Then which writes to a new B place it. No line of it counts frames.
P.sync()
workspace.Gravity = 0
local RunService = game:GetService("RunService")
local At = 0
local function Part(Name, Z, Setup)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = Vector3.one * (if Name == "A" then 4 else 2)
	Made.Position = Vector3.new(At, 50, Z)
	if Setup then
		Setup(Made)
	end
	Made.Parent = workspace
	return Made
end
local function Weld(A, B, Kind)
	local Joint = Instance.new(Kind or "Weld")
	Joint.Part0, Joint.Part1 = A, B
	Joint.C0 = CFrame.new(0, 0, 3)
	Joint.Parent = A
	return Joint
end
local function Show(Label, A, B)
	print(Label .. ":", "A", A.Position.Z, "B", B.Position.Z)
	A:Destroy()
	B:Destroy()
end
local function Wait()
	task.wait()
	task.wait()
	task.wait()
end
local function Old(Kind, Setup)
	At += 20
	local A, B = Part("A", 0, Setup), Part("B", 13, Setup)
	Wait()
	return A, B
end
-- who is old
At += 20
local A, B = Part("A", 0), Part("B", 13)
Weld(A, B)
B.Anchored = true
Show("both new", A, B)
A, B = Old()
Weld(A, B)
B.Anchored = true
Show("both old", A, B)
At += 20
A = Part("A", 0)
Wait()
B = Part("B", 13)
Weld(A, B)
B.Anchored = true
Show("A old, B new", A, B)
At += 20
B = Part("B", 13)
Wait()
A = Part("A", 0)
Weld(A, B)
B.Anchored = true
Show("A new, B old", A, B)
-- what else takes the joint away
A, B = Old()
Weld(A, B).Enabled = false
Show("both old, switched off", A, B)
A, B = Old()
Weld(A, B):Destroy()
Show("both old, joint destroyed", A, B)
A, B = Old()
Weld(A, B)
B.RootPriority = 5
Show("both old, B first by RootPriority", A, B)
for _, Kind in { "Motor6D", "Snap" } do
	A, B = Old()
	Weld(A, B, Kind)
	B.Anchored = true
	Show("both old, " .. Kind, A, B)
end
-- parts nobody sees
A, B = Old(nil, function(Made)
	Made.Transparency = 1
end)
Weld(A, B)
B.Anchored = true
Show("both old, transparent", A, B)
A, B = Old(nil, function(Made)
	Made.Position += Vector3.xAxis * 20000
end)
Weld(A, B)
B.Anchored = true
Show("both old, 20000 studs away", A, B)
-- made long ago, in the Workspace since now; taken out and put back
At += 20
A, B = Part("A", 0), Part("B", 13)
A.Parent, B.Parent = nil, nil
Wait()
A.Parent, B.Parent = workspace, workspace
Weld(A, B)
B.Anchored = true
Show("made before, parented now", A, B)
A, B = Old()
A.Parent, B.Parent = nil, nil
A.Parent, B.Parent = workspace, workspace
Weld(A, B)
B.Anchored = true
Show("both old, taken out and put back", A, B)
A, B = Old()
local Folder = Instance.new("Folder")
Folder.Parent = workspace
A.Parent, B.Parent = Folder, Folder
Weld(A, B)
B.Anchored = true
Show("both old, moved to a folder", A, B)
Folder:Destroy()
-- from which point of a frame on: made by this thread, joined and anchored in one connection of the point's next event
for _, Name in { "Heartbeat", "PreRender", "PreAnimation", "PreSimulation", "PostSimulation" } do
	if Name ~= "PreRender" or RunService:IsClient() then
		At += 20
		A, B = Part("A", 0), Part("B", 13)
		local Joined = false
		RunService[Name]:Once(function()
			Weld(A, B)
			B.Anchored = true
			Joined = true
		end)
		while not Joined do
			task.wait()
		end
		Show("made in a thread, joined at the next " .. Name, A, B)
	end
end
At += 20
A, B = nil, nil
RunService.PostSimulation:Once(function()
	A, B = Part("A", 0), Part("B", 13)
end)
while not A do
	task.wait()
end
Weld(A, B)
B.Anchored = true
Show("made in PostSimulation, joined by a thread after it", A, B)
-- what a write to a new B does, between the joint and B's Anchored
for _, Write in {
	{ "nothing", function() end },
	{ "Material", function(Made) Made.Material = Enum.Material.Ice end },
	{ "Material as it was", function(Made) Made.Material = Made.Material end },
	{ "MaterialVariant", function(Made) Made.MaterialVariant = "Nothing" end },
	{ "Color", function(Made) Made.Color = Color3.new(1, 0, 0) end },
	{ "BrickColor", function(Made) Made.BrickColor = BrickColor.new("Lime green") end },
	{ "Transparency", function(Made) Made.Transparency = 0.5 end },
	{ "Reflectance", function(Made) Made.Reflectance = 0.5 end },
	{ "CastShadow", function(Made) Made.CastShadow = false end },
	{ "TopSurface", function(Made) Made.TopSurface = Enum.SurfaceType.Studs end },
	{ "CanQuery", function(Made) Made.CanCollide = false Made.CanQuery = false end },
	{ "CustomPhysicalProperties", function(Made) Made.CustomPhysicalProperties = PhysicalProperties.new(2, 0.3, 0.5) end },
	{ "a Decal", function(Made) Instance.new("Decal").Parent = Made end },
	{ "a SpecialMesh", function(Made) Instance.new("SpecialMesh").Parent = Made end },
	{ "a PointLight", function(Made) Instance.new("PointLight").Parent = Made end },
	{ "a Highlight", function(Made) Instance.new("Highlight").Parent = Made end },
} do
	At += 20
	A, B = Part("A", 0), Part("B", 13)
	Weld(A, B)
	Write[2](B)
	B.Anchored = true
	Show("new, " .. Write[1] .. " written", A, B)
end
At += 20
A, B = Part("A", 0), Part("B", 13)
Weld(A, B)
A.Material = Enum.Material.Ice
B.Anchored = true
Show("new, A's Material written", A, B)
