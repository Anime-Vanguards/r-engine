-- parity: capture=hand
-- Where a ray meets smooth terrain: its height for each occupancy, around lone cells, over a step, a wedge and a blob of random
-- occupancies, the least a cell holds, the material it reads at a border, water with and without IgnoreWater, rays from inside and
-- below, filters and shape casts. Every ray waits for a physics step after the write, except the one that shows the wait. Captured by
-- hand: a Script in ServerScriptService of an empty place, in a Studio play test.
-- members: WorldRoot:Raycast, WorldRoot:Spherecast, WorldRoot:Blockcast, RaycastParams.IgnoreWater
local Terrain = workspace.Terrain
local V, M = Vector3.new, Enum.Material
local Dry, Wet = RaycastParams.new(), RaycastParams.new()
Dry.IgnoreWater = true
local function Fill(X, Y, Z, W, H, D, Material, Occupancy)
	local Materials, Occupancies = {}, {}
	for A = 1, W do
		Materials[A], Occupancies[A] = {}, {}
		for B = 1, H do
			Materials[A][B], Occupancies[A][B] = {}, {}
			for C = 1, D do
				Materials[A][B][C] = Material
				Occupancies[A][B][C] = if type(Occupancy) == "function" then Occupancy(A, B, C) else Occupancy
			end
		end
	end
	Terrain:WriteVoxels(Region3.new(V(X, Y, Z) * 4, V(X + W, Y + H, Z + D) * 4), 4, Materials, Occupancies)
end
-- hundredths of a stud: Studio keeps a vertex to about a thousandth
local function N(Value)
	local Text = string.format("%.2f", Value)
	return if Text == "-0.00" then "0.00" else Text
end
local function Hit(Result)
	if not Result then
		return "nil"
	end
	local At, Normal = Result.Position, Result.Normal
	return `{Result.Instance.Name} {N(At.X)} {N(At.Y)} {N(At.Z)} normal {N(Normal.X)} {N(Normal.Y)} {N(Normal.Z)} {Result.Material.Name}`
end
local function Height(X, Z, Params)
	local Result = workspace:Raycast(V(X, 80, Z), V(0, -160, 0), Params or Dry)
	return Result and N(Result.Position.Y) or "-"
end
local function Settle()
	game:GetService("RunService").PostSimulation:Wait()
	task.wait(0.5)
end
Terrain:Clear()
Settle()
-- a flat top: one cell of each occupancy over a full one, whose top is at 4
for Index = 1, 11 do
	local Occupancy = (Index - 1) / 10
	Fill(Index * 12, 0, 0, 8, 1, 8, M.Grass, 1)
	if Occupancy > 0 then
		Fill(Index * 12, 1, 0, 8, 1, 8, M.Grass, Occupancy)
	end
end
print("flat at once", Height(64.3, 16.3))
Settle()
for Index = 1, 11 do
	print(`flat {(Index - 1) / 10}`, Height(Index * 48 + 16.3, 16.3), Height(Index * 48 + 14.1, 17.7))
end
-- lone cells, met from each side
for Index, Case in { { M.Grass, 1 }, { M.Grass, 0.5 }, { M.Grass, 0.1 }, { M.Brick, 1 }, { M.Brick, 0.5 }, { M.Water, 1 }, { M.Water, 0.5 } } do
	Fill(Index * 8, 10, 20, 1, 1, 1, Case[1], Case[2])
end
Settle()
for Index = 1, 7 do
	local Centre = V(Index * 32 + 2, if Index > 5 then 40 else 42, 82)
	for _, Side in { Vector3.xAxis, Vector3.yAxis, Vector3.zAxis, -Vector3.xAxis, -Vector3.yAxis, -Vector3.zAxis } do
		print(`lone {Index} from {N(Side.X)} {N(Side.Y)} {N(Side.Z)}`, Hit(workspace:Raycast(Centre + Side * 10 + V(0.02, 0.03, 0.05), Side * -20, Wet)))
	end
end
-- a step a cell high, and a wedge
Fill(0, 0, 40, 12, 1, 8, M.Grass, 1)
Fill(6, 1, 40, 6, 1, 8, M.Grass, 1)
Terrain:FillWedge(CFrame.new(120, 8, 176), V(32, 16, 32), M.Grass)
Settle()
for Offset = -2, 50, 2 do
	print(`step {Offset}`, Height(Offset + 0.3, 176.3))
end
for Offset = 0, 32, 2 do
	print(`wedge {Offset}`, Height(120.3, 160.3 + Offset))
end
-- the material read across a border, by the occupancies of the top cells
for Index, Case in { { M.Sand, M.Grass, 1, 1 }, { M.Grass, M.Sand, 1, 1 }, { M.Mud, M.Snow, 1, 1 }, { M.Sand, M.Grass, 1, 0.5 }, { M.Grass, M.Sand, 0.5, 1 } } do
	Fill(Index * 12, 0, 60, 4, 1, 8, Case[1], 1)
	Fill(Index * 12 + 4, 0, 60, 4, 1, 8, Case[2], 1)
	Fill(Index * 12, 1, 60, 4, 1, 8, Case[1], Case[3])
	Fill(Index * 12 + 4, 1, 60, 4, 1, 8, Case[2], Case[4])
end
Settle()
for Index = 1, 5 do
	local Read = {}
	for Offset = -5, 5 do
		local Result = workspace:Raycast(V(Index * 48 + 16.3 + Offset, 40, 256.3), V(0, -80, 0), Dry)
		table.insert(Read, Result and Result.Material.Name or "-")
	end
	print(`border {Index}`, table.concat(Read, " "))
end
-- water over ground, beside a shore
Fill(0, 0, 80, 16, 1, 8, M.Grass, 1)
Fill(0, 1, 80, 8, 2, 8, M.Water, 1)
Fill(8, 1, 80, 8, 2, 8, M.Grass, 1)
Settle()
for Offset = 16, 44, 2 do
	print(`water {Offset}`, Height(Offset + 0.3, 336.3, Wet), Height(Offset + 0.3, 336.3, Dry))
end
local Over = V(16.3, 40, 336.3)
print("water met", Hit(workspace:Raycast(Over, V(0, -80, 0), Wet)))
print("water ignored", Hit(workspace:Raycast(Over, V(0, -80, 0), Dry)))
print("from inside the water", Hit(workspace:Raycast(V(16.3, 10, 336.3), V(0, -80, 0), Wet)))
print("from inside the ground", Hit(workspace:Raycast(V(16.3, 3, 336.3), V(0, -2, 0), Dry)))
print("up out of the ground", Hit(workspace:Raycast(V(16.3, 3, 336.3), V(0, 80, 0), Dry)))
print("from below", Hit(workspace:Raycast(V(16.3, -40, 336.3), V(0, 80, 0), Dry)))
print("sphere", Hit(workspace:Spherecast(Over, 1.5, V(0, -80, 0), Dry)))
print("sphere on water", Hit(workspace:Spherecast(Over, 1.5, V(0, -80, 0), Wet)))
local Block = workspace:Blockcast(CFrame.new(Over), V(2, 2, 2), V(0, -80, 0), Dry)
print("block", Block and Block.Instance.Name, Block and N(Block.Position.Y), Block and N(Block.Distance))
local Other = RaycastParams.new()
Other.FilterDescendantsInstances = { Terrain }
print("excluded", Hit(workspace:Raycast(Over, V(0, -80, 0), Other)))
Other.FilterType = Enum.RaycastFilterType.Include
print("included", Hit(workspace:Raycast(Over, V(0, -80, 0), Other)))
local Part, At, Normal, Material = workspace:FindPartOnRay(Ray.new(Over, V(0, -80, 0)), nil, false, true)
print("FindPartOnRay", tostring(Part), N(At.Y), N(Normal.Y), Material.Name)
-- every form of ignoreWater the three legacy methods take: at 12 they met the water, at 6 the ground under it
for _, Ignore in { true, false, "true", "false", 1, 0, -1, 0.5, 2, 0 / 0, math.huge } do
	local Down, Read = Ray.new(Over, V(0, -80, 0)), {}
	for Index, Call in {
		function() return workspace:FindPartOnRay(Down, nil, false, Ignore) end,
		function() return workspace:FindPartOnRayWithIgnoreList(Down, {}, false, Ignore) end,
		function() return workspace:FindPartOnRayWithWhitelist(Down, { Terrain }, Ignore) end,
	} do
		local Ok, _, Place = pcall(Call)
		Read[Index] = if Ok then N(Place.Y) else "raises"
	end
	print(`ignoring water {typeof(Ignore)} {Ignore}`, table.concat(Read, " "))
end
print("GetPartBoundsInBox", #workspace:GetPartBoundsInBox(CFrame.new(16, 4, 336), V(8, 8, 8)))
-- rays that end or start at a flat top, short of it, on it and past it, over ground whose top lies on its cells' (Brick) and at the
-- centres of the cells above (Grass), and over a part as high as each
local Kerb = Instance.new("Part")
Kerb.Anchored, Kerb.Size, Kerb.Parent = true, V(16, 4, 16), workspace
Fill(0, 0, 120, 8, 1, 8, M.Brick, 1)
Fill(12, 0, 120, 8, 1, 8, M.Grass, 1)
for _, Case in { { "Brick", 18, 4 }, { "Grass", 66, 6 }, { "Part", 114, 4 }, { "Part", 114, 6 } } do
	local Name, X, Top = Case[1], Case[2], Case[3]
	Kerb.Position = V(114, Top - 2, 496)
	Settle()
	for _, Past in { -0.01, -1 / 1024, 0, 1 / 1024, 0.01 } do
		local Ends = workspace:Raycast(V(X + 0.3, Top + 10, 496.3), V(0, -10 - Past, 0), Dry)
		local Starts = workspace:Raycast(V(X + 0.3, Top - Past, 496.3), V(0, -1, 0), Dry)
		local Short = workspace:Raycast(V(X + 0.3, Top - Past, 496.3), V(0, -1 / 512, 0), Dry)
		print(`{Name} at {Top}, {N(Past * 1024)} past`, `ends {if Ends then N(Ends.Distance) else "-"} starts {if Starts then N(Starts.Distance) else "-"} short {if Short then N(Short.Distance) else "-"}`)
	end
end
Kerb:Destroy()
-- a blob of random occupancies and materials, met from its six sides: the distance and a letter for the material
local Random = P.rng(7)
local Kinds = { M.Grass, M.Sand, M.Mud, M.Ground }
local Letters = { [M.Grass] = "G", [M.Sand] = "S", [M.Mud] = "M", [M.Ground] = "R" }
for X = 0, 5 do
	for Y = 0, 5 do
		for Z = 0, 5 do
			local Material, Empty, Occupancy = Random.pick(Kinds), Random.int(1, 5) <= 2, Random.int(2, 256) / 256
			if not Empty then
				Fill(100 + X, 20 + Y, 100 + Z, 1, 1, 1, Material, Occupancy)
			end
		end
	end
end
Settle()
local Low, Out = V(400, 80, 400), 10
for _, Side in { Vector3.xAxis, -Vector3.xAxis, Vector3.yAxis, -Vector3.yAxis, Vector3.zAxis, -Vector3.zAxis } do
	local Across, Up = V(Side.Y, Side.Z, Side.X):Abs(), V(Side.Z, Side.X, Side.Y):Abs()
	for Row = 0, 15 do
		local Read = {}
		for Column = 0, 15 do
			local At = Low + Across * (0.3 + Column * 1.6) + Up * (0.4 + Row * 1.6)
			At += if Side.X + Side.Y + Side.Z > 0 then Side * (24 + Out) else Side * Out
			local Result = workspace:Raycast(At, Side * -(24 + 2 * Out), Dry)
			table.insert(Read, if Result then N(Result.Distance) .. (Letters[Result.Material] or "?") else "-")
		end
		print(`blob {N(Side.X)} {N(Side.Y)} {N(Side.Z)} {Row}`, table.concat(Read, " "))
	end
end
-- the least a cell can hold, a 256th: over a full cell, whose top is at 4, and alone, where its centre is at 42
local Least = { { "Grass", M.Grass }, { "Brick", M.Brick }, { "Water", M.Water } }
for Index, Case in Least do
	Fill(Index * 12, 0, 140, 8, 1, 8, if Index == 3 then M.Grass else Case[2], 1)
	Fill(Index * 12, 1, 140, 8, 1, 8, Case[2], 0.001)
	Fill(Index * 12, 10, 150, 1, 1, 1, Case[2], 0.001)
end
Settle()
for Index, Case in Least do
	print(`least {Case[1]}`, Height(Index * 48 + 16.3, 576.3, Wet), Height(Index * 48 + 2, 602, Wet))
end
Terrain:Clear()
print("done")
