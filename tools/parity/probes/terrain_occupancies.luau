-- What a Terrain cell keeps of an occupancy written to it (world/terrain.rs written_byte, fill_byte): WriteVoxels with one
-- Grass cell each of many occupancies, FillBlock with blocks that cover known shares of a cell, each read back in 256ths.
local Terrain = workspace.Terrain
Terrain:Clear()
local function Read(Count, Y)
	local _, Occupancies = Terrain:ReadVoxels(Region3.new(Vector3.new(0, Y, 0), Vector3.new(4 * Count, Y + 4, 4)), 4)
	local Read = {}
	for X = 1, Count do
		Read[X] = Occupancies[X][1][1] * 256
	end
	return Read
end
local function Written(Values, Y)
	local Materials, Occupancies = {}, {}
	for X, Value in Values do
		Materials[X] = { { Enum.Material.Grass } }
		Occupancies[X] = { { Value } }
	end
	Terrain:WriteVoxels(Region3.new(Vector3.new(0, Y, 0), Vector3.new(4 * #Values, Y + 4, 4)), 4, Materials, Occupancies)
	return Read(#Values, Y)
end
local function Show(Label, Values, Got)
	local Shown = {}
	for At, Value in Values do
		Shown[At] = string.format("%.6g=%g", Value, Got[At])
	end
	print(Label, table.concat(Shown, " "))
end
local Tenths, Steps, Ends = {}, {}, { 0, 0.001, 0.002, 0.003, 0.0038, 0.0039, 0.004, 0.005, 0.0077, 0.0078, 0.0079, 0.0118, 0.99, 0.996, 0.9961, 0.997, 0.999, 1, 1.5, -1 }
for At = 1, 19 do
	Tenths[At] = At / 20
end
for At = 1, 64 do
	Steps[At] = (At * 4 - 1) / 256
end
Show("write twentieths", Tenths, Written(Tenths, 0))
Show("write 256ths", Steps, Written(Steps, 8))
Show("write ends", Ends, Written(Ends, 16))
local Between = {}
for At = 1, 32 do
	Between[At] = (At * 8 - 0.5) / 256
end
Show("write between 256ths", Between, Written(Between, 24))
-- (a block 4 studs square and `Share` of a cell high, on the cell's floor)
Terrain:Clear()
for At, Share in Tenths do
	Terrain:FillBlock(CFrame.new(4 * At - 2, 32 + 2 * Share, 2), Vector3.new(4, 4 * Share, 4), Enum.Material.Grass)
end
Show("fill twentieths", Tenths, Read(#Tenths, 32))
Terrain:Clear()
