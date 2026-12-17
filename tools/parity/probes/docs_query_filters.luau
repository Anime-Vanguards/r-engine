-- What the older filters, the collision options and the result of a query do, as Roblox's reference states them
-- (expected/docs_query_filters.txt names the pages): FilterDescendantsInstances with FilterType as an exclude or include list,
-- RespectCanCollide's "CanCollide value in favor of its CanQuery value", BruteForceAllSlow's "ignore all part collision
-- properties", and a RaycastResult's distance, instance, material, position and normal (CollisionGroup:
-- loopback/docs_query_collision_group.luau)
-- members: RaycastParams.FilterDescendantsInstances, RaycastParams.FilterType
-- members: RaycastParams.RespectCanCollide, RaycastParams.BruteForceAllSlow
-- members: OverlapParams.FilterDescendantsInstances, OverlapParams.FilterType
-- members: OverlapParams.RespectCanCollide, OverlapParams.BruteForceAllSlow
-- members: RaycastResult.Distance, RaycastResult.Instance, RaycastResult.Material, RaycastResult.Position, RaycastResult.Normal
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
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
Show("plain", function()
	return `ray {Hit()}, box {Within()}`
end)
Show("result", function()
	local Result = workspace:Raycast(Origin + Vector3.new(1, 20, 1), Vector3.new(0, -40, 0))
	local At = Result.Position - Origin
	return `distance {Result.Distance} {Result.Instance == High} {Result.Material.Name} at {At.X} {At.Y} {At.Z} normal {Result.Normal.X} {Result.Normal.Y} {Result.Normal.Z}`
end)
Show("exclude", function()
	local Set = { FilterDescendantsInstances = { High }, FilterType = Enum.RaycastFilterType.Exclude }
	return `ray {Hit(Set)}, box {Within(Set)}`
end)
Show("include", function()
	local Set = { FilterDescendantsInstances = { Low }, FilterType = Enum.RaycastFilterType.Include }
	return `ray {Hit(Set)}, box {Within(Set)}`
end)
Show("exclude-descendants", function()
	local Set = { FilterDescendantsInstances = { Folder }, FilterType = Enum.RaycastFilterType.Exclude }
	return `ray {Hit(Set)}, box {Within(Set)}`
end)
Show("respect-can-collide", function()
	High.CanCollide = false
	local Off, On = { RespectCanCollide = false }, { RespectCanCollide = true }
	local Line = `false: ray {Hit(Off)}, box {Within(Off)}; true: ray {Hit(On)}, box {Within(On)}`
	High.CanCollide = true
	return Line
end)
Show("brute-force", function()
	High.CanCollide, High.CanQuery, High.CanTouch = false, false, false
	local Off, On = { BruteForceAllSlow = false }, { BruteForceAllSlow = true }
	local Line = `false: ray {Hit(Off)}, box {Within(Off)}; true: ray {Hit(On)}, box {Within(On)}`
	High.CanQuery, High.CanCollide, High.CanTouch = true, true, true
	return Line
end)
