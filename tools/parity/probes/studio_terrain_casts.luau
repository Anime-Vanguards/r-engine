-- parity: capture=hand
-- parity-page: physics group="Terrain casts"
-- Where a sphere, a box, a turned box, a wedge and a ball meet smooth terrain: flat ground from above, at a slant and from a start in
-- it, the end of a slab, a slope, lone cells, water, a blob of random occupancies from its six sides, with a Margin or a SizeGradient,
-- and a part level with the ground. A sphere's and the turned box's lines have the Position too; another box's lies anywhere on what it
-- touches. Captured by hand: a Script in ServerScriptService of an empty place, in a Studio play test.
-- members: WorldRoot:Spherecast, WorldRoot:Blockcast, WorldRoot:Shapecast, RaycastParams.IgnoreWater, RaycastParams.Margin, RaycastParams.SizeGradient
local Terrain = workspace.Terrain
local V, M = Vector3.new, Enum.Material
local Dry, Wet = RaycastParams.new(), RaycastParams.new()
Dry.IgnoreWater = true
local function Fill(X, Y, Z, W, H, D, Material, Occupancy)
	local Materials, Occupancies = {}, {}
	for A = 1, W do
		Materials[A], Occupancies[A] = {}, {}
		for B = 1, H do
			Materials[A][B], Occupancies[A][B] = table.create(D, Material), table.create(D, Occupancy)
		end
	end
	Terrain:WriteVoxels(Region3.new(V(X, Y, Z) * 4, V(X + W, Y + H, Z + D) * 4), 4, Materials, Occupancies)
end
local function N(Value)
	local Text = string.format("%.2f", Value)
	return if Text == "-0.00" then "0.00" else Text
end
local Turned = CFrame.Angles(math.rad(20), math.rad(35), math.rad(50))
local function Part(Class, Size)
	local New = Instance.new(Class)
	New.Anchored, New.Size, New.Position, New.Parent = true, Size, V(0, -500, 0), workspace
	return New
end
local Wedge, Ball = Part("WedgePart", V(2, 2, 3)), Part("Part", V(3, 3, 3))
Ball.Shape = Enum.PartType.Ball
local Names = { "sphere", "big sphere", "box", "big box", "turned box", "wedge", "ball" }
local Shapes = {
	sphere = function(At, D, Q) return workspace:Spherecast(At, 1.5, D, Q) end,
	["big sphere"] = function(At, D, Q) return workspace:Spherecast(At, 4, D, Q) end,
	box = function(At, D, Q) return workspace:Blockcast(CFrame.new(At), V(2, 1, 3), D, Q) end,
	["big box"] = function(At, D, Q) return workspace:Blockcast(CFrame.new(At), V(6, 6, 6), D, Q) end,
	["turned box"] = function(At, D, Q) return workspace:Blockcast(Turned + At, V(2, 1, 3), D, Q) end,
	wedge = function(At, D, Q) return workspace:Shapecast(Wedge, D, Q, CFrame.new(At)) end,
	ball = function(At, D, Q) return workspace:Shapecast(Ball, D, Q, CFrame.new(At)) end,
}
local Placed = { sphere = true, ["big sphere"] = true, ["turned box"] = true, ball = true }
local function Say(Key, Name, At, Direction, Params)
	local Result = Shapes[Name](At, Direction, Params or Dry)
	if not Result then
		print(`{Name} {Key} nil`)
		return
	end
	local Position, Normal = Result.Position, Result.Normal
	local Where = if Placed[Name] then ` at {N(Position.X)} {N(Position.Y)} {N(Position.Z)}` else ""
	print(`{Name} {Key} {Result.Instance.Name} {N(Result.Distance)} normal {N(Normal.X)} {N(Normal.Y)} {N(Normal.Z)} {Result.Material.Name}{Where}`)
end
Terrain:Clear()
-- a slab with the ground at 6, lone cells, a slope, and water over sand
Fill(0, 0, 0, 16, 1, 16, M.Grass, 1)
Fill(30, 10, 10, 1, 1, 1, M.Grass, 1)
Fill(40, 10, 10, 1, 1, 1, M.Brick, 1)
Terrain:FillWedge(CFrame.new(16, 8, 116), V(32, 16, 32), M.Grass)
Fill(0, 0, 40, 16, 1, 8, M.Sand, 1)
Fill(0, 1, 40, 8, 2, 8, M.Water, 1)
local Random = P.rng(7)
for X = 0, 5 do
	for Y = 0, 5 do
		for Z = 0, 5 do
			local Empty, Occupancy = Random.int(1, 5) <= 2, Random.int(2, 256) / 256
			if not Empty then
				Fill(100 + X, 20 + Y, 100 + Z, 1, 1, 1, M.Grass, Occupancy)
			end
		end
	end
end
task.wait(1)
local Down = V(0, -80, 0)
for _, Name in Names do
	Say("flat", Name, V(33.3, 40, 31.7), Down)
	Say("slant", Name, V(20.3, 40, 31.7), V(20, -60, 7))
	for _, Y in { 7, 5, 1 } do
		Say(`from {Y} down`, Name, V(33.3, Y, 31.7), V(0, -40, 0))
		Say(`from {Y} up`, Name, V(33.3, Y, 31.7), V(0, 40, 0))
	end
	Say("from below", Name, V(33.3, -40, 31.7), V(0, 80, 0))
	for X = 63, 69, 2 do
		Say(`end {X}`, Name, V(X + 0.3, 40, 31.7), Down)
	end
	Say("slope", Name, V(16.3, 60, 111.3), Down)
	Say("lone Grass", Name, V(123.1, 54, 42.7), V(0, -24, 0))
	Say("lone Brick", Name, V(163.1, 54, 42.7), V(0, -24, 0))
	Say("lone Brick side", Name, V(150, 43.1, 43.4), V(24, 0, 0))
	Say("water", Name, V(12.3, 40, 176.3), Down, Wet)
	Say("under water", Name, V(12.3, 40, 176.3), Down)
end
for _, Side in { Vector3.xAxis, -Vector3.xAxis, Vector3.yAxis, -Vector3.yAxis, Vector3.zAxis, -Vector3.zAxis } do
	local Across, Up = V(Side.Y, Side.Z, Side.X):Abs(), V(Side.Z, Side.X, Side.Y):Abs()
	for Row = 1, 7, 2 do
		for _, Name in { "sphere", "box", "turned box" } do
			local Read = {}
			for Column = 0, 8 do
				local At = V(400, 80, 400) + Across * (0.3 + Column * 2.9) + Up * (0.4 + Row * 2.9)
				At += if Side.X + Side.Y + Side.Z > 0 then Side * 38 else Side * 14
				local Result = Shapes[Name](At, Side * -52, Dry)
				table.insert(Read, if Result then N(Result.Distance) else "-")
			end
			print(`blob {N(Side.X)} {N(Side.Y)} {N(Side.Z)} {Row} {Name}`, table.concat(Read, " "))
		end
	end
end
-- (a ray with a Margin is a sphere)
Dry.Margin = 0.5
local Ray = workspace:Raycast(V(16.3, 60, 111.3), Down, Dry)
print("margin ray", N(Ray.Distance), N(Ray.Position.Y), N(Ray.Position.Z))
Dry.Margin = 0
Dry.SizeGradient = 1
for _, Name in Names do
	Say("growing", Name, V(16.3, 60, 111.3), Down)
end
-- (growing into the ground it goes along, off, or starts in; and going off faster than it grows)
Say("parallel growth", "sphere", V(33.3, 8, 31.7), V(1, 0, 0))
Say("parallel growth", "box", V(33.3, 6.9, 31.7), V(1, 0, 0))
Say("growth on the way up", "sphere", V(33.3, 8, 31.7), V(1, 0.5, 0))
Say("growth on the way off", "sphere", V(33.3, 8, 31.7), V(1, 4, 0))
Say("growth inside", "sphere", V(33.3, 3.8, 31.7), V(3, 0, 0))
Dry.SizeGradient = 0
local Flat = workspace:Blockcast(CFrame.new(20.3, 16, 20.7), V(2, -4, 2), Down, Dry)
print("negative side", Flat.Instance.Name, N(Flat.Distance))
local Lid = Part("Part", V(8, 2, 8))
Lid.Position = V(33, 5, 32)
task.wait(0.5)
for _, Name in Names do
	Say("over a part level with the ground", Name, V(33.3, 40, 31.7), Down)
end
local Level = workspace:Raycast(V(33.3, 40, 31.7), Down)
print("over a part level with the ground ray", Level.Instance.Name, N(Level.Distance), N(Level.Position.Y))
Terrain:Clear()
print("done")
