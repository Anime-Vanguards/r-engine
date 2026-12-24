-- What Terrain:CountCells counts: cells filled in part, water, solid and water in one cell, a full block of 8 x 8 x 8 cells and one
-- nearly full, small amounts spread out or side by side, blocks tiled with one small pattern, seeded random blocks, and several blocks at
-- once. The terrain is cleared before each case; a case prints its label and the count.
-- members: Terrain:CountCells
local Terrain = workspace.Terrain
local Rock, Water, Grass = Enum.Material.Rock, Enum.Material.Water, Enum.Material.Grass

-- A cell of the block of 8 x 8 x 8 cells whose first cell is (Block * 8, 96, 0), at an occupancy of Steps / 256
local function Cell(Block: number, X: number, Y: number, Z: number, Steps: number, Material: Enum.Material?)
	local From = Vector3.new(Block * 8 + X, 96 + Y, Z) * 4
	Terrain:WriteVoxels(Region3.new(From, From + Vector3.one * 4), 4, { { { Material or Rock } } }, { { { Steps / 256 } } })
end
-- Count cells of a block at an occupancy, in the order z, y, x
local function Cells(Block: number, Count: number, Steps: number, Material: Enum.Material?)
	for Index = 0, Count - 1 do
		Cell(Block, Index // 64, Index // 8 % 8, Index % 8, Steps, Material)
	end
end
-- One cell of a block with solid and water in it
local function Both(Block: number, Solid: number, Liquid: number)
	local From = Vector3.new(Block * 8, 96, 0) * 4
	Terrain:WriteVoxelChannels(Region3.new(From, From + Vector3.one * 4), 4, {
		SolidMaterial = { { { Rock } } },
		SolidOccupancy = { { { Solid / 256 } } },
		LiquidOccupancy = { { { Liquid / 256 } } },
	})
end
local function Case(Label: string, Make: () -> ())
	Terrain:Clear()
	local Ok, Message = pcall(Make)
	print(Label .. " " .. (if Ok then tostring(Terrain:CountCells()) else "error " .. P.err(Message)))
end

for _, Steps in { 2, 32, 64, 96, 128, 129, 160, 192, 224, 255, 256 } do
	Case(`one cell at {Steps}/256`, function() Cells(0, 1, Steps) end)
end
for _, Steps in { 32, 64, 96, 128, 160, 192, 224 } do
	Case(`three cells at {Steps}/256`, function() Cells(0, 3, Steps) end)
end
for _, Steps in { 32, 64, 96, 128, 160, 192, 224 } do
	Case(`two full cells and one at {Steps}/256`, function()
		Cells(0, 2, 256)
		Cell(0, 5, 5, 5, Steps)
	end)
end
for _, Steps in { 16, 64, 128, 192, 240 } do
	Case(`four full cells and one at {Steps}/256`, function()
		Cells(0, 4, 256)
		Cell(0, 5, 5, 5, Steps)
	end)
end
for _, Count in { 1, 2, 3, 4, 5 } do
	Case(`{Count} cells of water`, function() Cells(0, Count, 256, Water) end)
end
Case("a cell of water at 128/256", function() Cells(0, 1, 128, Water) end)
Case("two rock and one water", function()
	Cells(0, 2, 256)
	Cell(0, 5, 5, 5, 256, Water)
end)
Case("one rock and two water", function()
	Cell(0, 5, 5, 5, 256)
	Cells(0, 2, 256, Water)
end)
Case("one rock and one grass", function()
	Cell(0, 0, 0, 0, 256)
	Cell(0, 5, 5, 5, 256, Grass)
end)
Case("half solid, half water in one cell", function() Both(0, 128, 128) end)
Case("a quarter solid, no water in one cell", function() Both(0, 64, 0) end)
Case("no solid, all water in one cell", function() Both(0, 0, 256) end)
for _, Count in { 6, 7, 8, 15, 63, 65, 255, 256, 257, 511, 512 } do
	Case(`{Count} full cells of a block`, function() Cells(0, Count, 256) end)
end
for _, Steps in { 2, 3, 4, 8, 16, 64, 128, 192 } do
	Case(`a whole block at {Steps}/256`, function() Cells(0, 512, Steps) end)
end
for _, Steps in { 2, 4, 8, 16, 32 } do
	Case(`eight cells side by side at {Steps}/256`, function()
		for Index = 0, 7 do
			Cell(0, Index // 4, Index // 2 % 2, Index % 2, Steps)
		end
	end)
	Case(`eight cells in the corners at {Steps}/256`, function()
		for Index = 0, 7 do
			Cell(0, Index // 4 * 7, Index // 2 % 2 * 7, Index % 2 * 7, Steps)
		end
	end)
end
Case("two blocks of one cell at 64/256", function()
	Cells(0, 1, 64)
	Cells(3, 1, 64)
end)
Case("two blocks of three cells at 128/256", function()
	Cells(0, 3, 128)
	Cells(3, 3, 128)
end)
Case("three blocks of five cells", function()
	Cells(0, 5, 256)
	Cells(2, 5, 256)
	Cells(9, 5, 256)
end)
Case("a ball of radius 10", function() Terrain:FillBall(Vector3.new(16, 400, 16), 10, Rock) end)
Case("a ball of radius 23 off the grid", function() Terrain:FillBall(Vector3.new(17, 401, 14.5), 23, Rock) end)
Case("a turned block", function() Terrain:FillBlock(CFrame.new(16, 400, 16) * CFrame.Angles(0.3, 0.5, 0.2), Vector3.new(30, 14, 22), Rock) end)
Case("a wedge", function() Terrain:FillWedge(CFrame.new(16, 400, 16), Vector3.new(20, 24, 28), Rock) end)
Case("a ball of water", function() Terrain:FillBall(Vector3.new(16, 400, 16), 14, Water) end)
-- A block tiled with one pattern of 2 x 2 x 2 cells (x, y, z order), in 256ths: the count is 512 times what the pattern comes to
local Kinds = { R = Rock, G = Grass, W = Water }
local function Block(Label: string, Of: (number, number, number) -> (Enum.Material, number))
	local Materials, Occupancy = {}, {}
	for X = 1, 8 do
		Materials[X], Occupancy[X] = {}, {}
		for Y = 1, 8 do
			Materials[X][Y], Occupancy[X][Y] = {}, {}
			for Z = 1, 8 do
				local Material, Steps = Of(X - 1, Y - 1, Z - 1)
				Materials[X][Y][Z], Occupancy[X][Y][Z] = Material, Steps / 256
			end
		end
	end
	local From = Vector3.new(0, 96, 0) * 4
	Case(Label, function() Terrain:WriteVoxels(Region3.new(From, From + Vector3.one * 32), 4, Materials, Occupancy) end)
end
local function Tiled(Letters: string, ...: number)
	local Steps = { ... }
	Block(`tiled {Letters} {table.concat(Steps, " ")}`, function(X, Y, Z)
		local At = X % 2 * 4 + Y % 2 * 2 + Z % 2 + 1
		return Kinds[string.sub(Letters, At, At)], Steps[At]
	end)
end
for _, Letters in { "RRRRRRRR", "WWWWWWWW", "RRWWRRWW", "WWRRWWRR", "RRGGRRGG", "RRRRRRRW", "WRRRRRRR", "RRRRRGWR" } do
	Tiled(Letters, 256, 256, 64, 64, 256, 256, 64, 64)
	Tiled(Letters, 10, 20, 40, 60, 80, 200, 120, 140)
end
Tiled("RRRRRRRR", 10, 20, 40, 60, 80, 200, 120, 0)
Tiled("RRRRRRRR", 0, 20, 40, 60, 80, 200, 120, 140)
-- Eight parts of 4 x 4 x 4 cells, each of one occupancy and material
for _, Letters in { "RRRRRRRR", "WWWWWWWW", "RRRRRRRW", "RRRRGGGG", "RWRWRWRW" } do
	Block(`parts {Letters}`, function(X, Y, Z)
		local At = X // 4 * 4 + Y // 4 * 2 + Z // 4 + 1
		return Kinds[string.sub(Letters, At, At)], ({ 16, 32, 48, 64, 80, 240, 112, 128 })[At]
	end)
end
-- Seeded random blocks (a linear congruential generator, so the cells are the script's own): how many of the 512 cells, and of what
local Seed = 90210
local function Next(Count: number): number
	Seed = (Seed * 1103515245 % 2147483648 + 12345) % 2147483648
	return math.floor(Seed / 65536) % Count
end
for Index = 1, 36 do
	local Letters = ({ "R", "W", "RG", "RW", "RRRRRRRW" })[Index % 5 + 1]
	local Filled = ({ 100, 97, 80, 40 })[Index % 4 + 1]
	Block(`random {Index} of {Letters}, {Filled} in 100`, function()
		local At = 1 + Next(#Letters)
		local Steps = if Next(100) < Filled then 2 + Next(255) else 0
		return Kinds[string.sub(Letters, At, At)], Steps
	end)
end
Terrain:Clear()
print("cleared " .. Terrain:CountCells())
