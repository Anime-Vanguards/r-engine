-- parity: loopback
-- The CollisionGroup of a query's parameters as Roblox's reference states it (expected/loopback/docs_query_collision_group.txt
-- names the pages): "Parts in collision groups that are set to not collide with this group are ignored. If this property is
-- omitted, the raycast assumes the Default collision group"
-- members: RaycastParams.CollisionGroup, OverlapParams.CollisionGroup
--- server
P.player()
P.meet("ready")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local PhysicsService = game:GetService("PhysicsService")
local Origin = Vector3.new(1000, 600, 0)
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local function Block(Name, Y)
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Anchored = true
	Part.Size = Vector3.new(4, 2, 4)
	Part.Position = Origin + Vector3.new(0, Y, 0)
	Part.Parent = Folder
	return Part
end
local High, Low = Block("High", 10), Block("Low", 0)
High.Material = Enum.Material.Slate
local function Hit(Set)
	local Params = RaycastParams.new()
	for Name, Value in Set or {} do
		Params[Name] = Value
	end
	local Result = workspace:Raycast(Origin + Vector3.new(0, 20, 0), Vector3.new(0, -40, 0), Params)
	return if Result then Result.Instance.Name else "nothing"
end
local function Within(Set)
	local Params = OverlapParams.new()
	for Name, Value in Set or {} do
		Params[Name] = Value
	end
	local Names = {}
	for _, Part in workspace:GetPartBoundsInBox(CFrame.new(Origin + Vector3.new(0, 5, 0)), Vector3.new(4, 20, 4), Params) do
		table.insert(Names, Part.Name)
	end
	table.sort(Names)
	return if #Names == 0 then "nothing" else table.concat(Names, " ")
end
Show("collision-group", function()
	PhysicsService:RegisterCollisionGroup("DocsQuery")
	PhysicsService:RegisterCollisionGroup("DocsGhost")
	PhysicsService:CollisionGroupSetCollidable("DocsQuery", "DocsGhost", false)
	High.CollisionGroup = "DocsGhost"
	local Default, Set = {}, { CollisionGroup = "DocsQuery" }
	return `Default: ray {Hit(Default)}, box {Within(Default)}; the other: ray {Hit(Set)}, box {Within(Set)}`
end)
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
