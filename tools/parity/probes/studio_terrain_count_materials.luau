-- What a mean of 2 x 2 x 2 Terrain cells holds, as Terrain:CountCells shows it: how full it is, and which of its materials it takes.
-- Each line is a seeded pattern of up to four materials, some of its cells empty (material:occupancy in 256ths, x slowest, z fastest),
-- the count of a block tiled with it, and four counts that tell its material: the one that is lowest names it.
-- members: Terrain:CountCells
local Terrain = workspace.Terrain
local Kinds = { Enum.Material.Rock, Enum.Material.Water, Enum.Material.Grass, Enum.Material.Sand }
local Seed = 60117
local function Next(Count: number): number
	Seed = (Seed * 1103515245 % 2147483648 + 12345) % 2147483648
	return math.floor(Seed / 65536) % Count
end
local From = Vector3.new(0, 96, 0) * 4
local Box = Region3.new(From, From + Vector3.one * 32)
local function Block(Of: (number, number, number) -> (number, number)): number
	Terrain:Clear()
	local Materials, Occupancy = {}, {}
	for X = 1, 8 do
		Materials[X], Occupancy[X] = {}, {}
		for Y = 1, 8 do
			Materials[X][Y], Occupancy[X][Y] = {}, {}
			for Z = 1, 8 do
				local Kind, Steps = Of(X - 1, Y - 1, Z - 1)
				Materials[X][Y][Z], Occupancy[X][Y][Z] = Kinds[Kind], Steps / 256
			end
		end
	end
	Terrain:WriteVoxels(Box, 4, Materials, Occupancy)
	return Terrain:CountCells()
end
local function Pattern(Count: number, Filled: number)
	local Made = {}
	for At = 1, 8 do
		Made[At] = { 1 + Next(Count), if Next(100) < Filled then 2 + Next(255) else 0 }
	end
	return Made
end
local function Text(Made): string
	local Out = {}
	for _, Cell in Made do
		table.insert(Out, `{Cell[1]}:{Cell[2]}`)
	end
	return table.concat(Out, ",")
end
local Rest = { 16, 32, 48, 64, 80, 240, 112, 128 }
for Index = 1, 110 do
	local Made = Pattern(2 + Index % 3, ({ 100, 75, 50 })[Index % 3 + 1])
	local Mean = Block(function(X, Y, Z)
		local Cell = Made[X % 2 * 4 + Y % 2 * 2 + Z % 2 + 1]
		return Cell[1], Cell[2]
	end)
	-- the pattern as the first of eight parts of a 4 x 4 x 4 tile whose seven others are one kind: the count tells whether it is that kind
	local Told = {}
	for Kind = 1, 4 do
		table.insert(Told, Block(function(X, Y, Z)
			local Part = X // 2 % 2 * 4 + Y // 2 % 2 * 2 + Z // 2 % 2 + 1
			if Part > 1 then
				return Kind, Rest[Part]
			end
			local Cell = Made[X % 2 * 4 + Y % 2 * 2 + Z % 2 + 1]
			return Cell[1], Cell[2]
		end))
	end
	print(`{Text(Made)} mean {Mean} told {table.concat(Told, " ")}`)
end
