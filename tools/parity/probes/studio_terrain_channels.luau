-- How full a Terrain cell reads after a write, in both of Terrain's forms: ReadVoxels' occupancy and ReadVoxelChannels'
-- SolidOccupancy, for a cell written with WriteVoxels and for one written with WriteVoxelChannels.
-- members: Terrain:ReadVoxels, Terrain:WriteVoxels, Terrain:ReadVoxelChannels, Terrain:WriteVoxelChannels
local Terrain = workspace.Terrain
local Rock = Enum.Material.Rock
local Cell = Region3.new(Vector3.new(0, 384, 0), Vector3.new(4, 388, 4))

local function Reads(Label: string)
	local Materials, Occupancy = Terrain:ReadVoxels(Cell, 4)
	local Channels = Terrain:ReadVoxelChannels(Cell, 4, { "SolidMaterial", "SolidOccupancy", "LiquidOccupancy" })
	print(`{Label}: ReadVoxels {Materials[1][1][1].Name} {Occupancy[1][1][1]}, ReadVoxelChannels {Channels.SolidMaterial[1][1][1].Name} {Channels.SolidOccupancy[1][1][1]} {Channels.LiquidOccupancy[1][1][1]}`)
end

for _, Steps in { 0, 1, 2, 3, 5, 31, 64, 100, 127, 128, 129, 192, 253, 254, 255, 256 } do
	Terrain:Clear()
	Terrain:WriteVoxels(Cell, 4, { { { Rock } } }, { { { Steps / 256 } } })
	Reads(`WriteVoxels {Steps}/256`)
	Terrain:Clear()
	Terrain:WriteVoxelChannels(Cell, 4, {
		SolidMaterial = { { { Rock } } },
		SolidOccupancy = { { { Steps / 256 } } },
		LiquidOccupancy = { { { 0 } } },
	})
	Reads(`WriteVoxelChannels {Steps}/256`)
end
for _, Value in { 0.001, 0.0039, 0.004, 0.1, 0.3, 1 / 3, 0.7, 0.997, 0.999 } do
	Terrain:Clear()
	Terrain:WriteVoxels(Cell, 4, { { { Rock } } }, { { { Value } } })
	Reads(`WriteVoxels {Value}`)
	Terrain:Clear()
	Terrain:WriteVoxelChannels(Cell, 4, {
		SolidMaterial = { { { Rock } } },
		SolidOccupancy = { { { Value } } },
		LiquidOccupancy = { { { 0 } } },
	})
	Reads(`WriteVoxelChannels {Value}`)
end
