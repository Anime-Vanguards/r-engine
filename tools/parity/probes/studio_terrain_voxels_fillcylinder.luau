-- Terrain cells after FillCylinder: every filled cell's material and occupancy, for cylinders upright, off the grid, turned, lying on
-- their side, flatter than a cell and thinner than one, over cells already filled in part, and of Air.
-- members: Terrain:FillCylinder
local Terrain = workspace.Terrain
local V = Vector3.new
local Codes = { Air = "A", Sand = "S", Grass = "G", Rock = "R" }

-- One line per row of cells that holds something: its y and z, then its ten cells along x, each a material and its occupancy in 256ths
local function Dump(Label: string, At: Vector3)
	local Materials, Occupancy = Terrain:ReadVoxels(Region3.new(At - Vector3.one * 20, At + Vector3.one * 20), 4)
	local Filled = 0
	for Y = 1, 10 do
		for Z = 1, 10 do
			local Row, Any = table.create(10), false
			for X = 1, 10 do
				local Value = Occupancy[X][Y][Z]
				if Value > 0 then
					Any = true
					Filled += 1
				end
				Row[X] = Codes[Materials[X][Y][Z].Name] .. string.format("%g", Value * 256)
			end
			if Any then
				print(string.format("%s y%d z%d %s", Label, Y - 6, Z - 6, table.concat(Row, " ")))
			end
		end
	end
	print(Label, "filled", Filled)
end

-- Label, frame about the case's own spot, height, radius
local Upright: { { any } } = {
	{ "small", CFrame.new(0, 2, 0), 4, 3 },
	{ "corner", CFrame.identity, 8, 6 },
	{ "corner-off", CFrame.new(1, 1.5, 0.5), 8, 6 },
	{ "flat", CFrame.identity, 3, 10 },
	{ "wide", CFrame.new(2, 2, 2), 13, 9.5 },
	{ "narrow-off", CFrame.new(1, 0, 1), 8, 3.5 },
	{ "low-off", CFrame.new(0, 1, 0), 7, 5 },
	{ "thin", CFrame.new(2, 2, 2), 4, 1 },
	{ "turned", CFrame.Angles(math.pi / 4, math.rad(20), 0), 12, 6 },
	{ "turned-off", CFrame.new(1.5, 0.5, -1) * CFrame.Angles(math.pi / 4, math.rad(20), 0), 11, 5 },
	{ "lying", CFrame.Angles(0, 0, math.pi / 2), 13, 6.5 },
	{ "lying-whole", CFrame.Angles(0, 0, math.pi / 2), 16, 4 },
}
for Index, Case in Upright do
	local At = V(Index * 80 - 520, 80, 0)
	Terrain:FillCylinder(CFrame.new(At) * Case[2], Case[3], Case[4], Enum.Material.Sand)
	Dump(Case[1], At)
end

for Index, Material in { Enum.Material.Sand, Enum.Material.Air } do
	local At = V(Index * 80, 80, 160)
	Terrain:FillBlock(CFrame.new(At + V(0, -1, 0)), V(18, 7, 18), Enum.Material.Grass)
	Terrain:FillCylinder(CFrame.new(At + V(1, 0, 1)), 8, 7, Material)
	Dump("over-" .. Material.Name, At)
end
