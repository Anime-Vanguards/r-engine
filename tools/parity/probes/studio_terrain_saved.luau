-- parity: capture=hand project=terrain-saved
-- parity-page: physics group="Terrain surface"
-- The cells of a Terrain that a place file saved (places/terrain-saved/Terrain.rbxm, a scene of our own that Studio's edit mode wrote with
-- WriteVoxelChannels and saved): every material, every occupancy of ground and of water, a run of cells across chunks, ground and
-- water in one cell, random cells, and chunks far out. A few cells are printed, the rest are summed. Captured by hand: a Script in
-- ServerScriptService of the project's place, in a Studio play test.
-- members: Terrain:ReadVoxels
local Terrain = workspace.Terrain
local V = Vector3.new
local function Read(X, Y, Z, W, H, D)
	return Terrain:ReadVoxels(Region3.new(V(X, Y, Z) * 4, V(X + W, Y + H, Z + D) * 4), 4)
end
local function Name(Material, Occupancy)
	return `{Material.Name}{math.round(Occupancy * 256)}`
end
-- every material, 4 occupancies of each
local Materials, Occupancies = Read(0, 0, 0, 21, 2, 4)
for X = 1, 21 do
	local Cells = {}
	for Z = 1, 4 do
		table.insert(Cells, Name(Materials[X][2][Z], Occupancies[X][2][Z]))
	end
	print(`material {X}`, table.concat(Cells, " "))
end
-- every occupancy, of ground and of water. A cell saved with a 256th is left out: Studio keeps it, r-engine's cells don't
-- (world/terrain.rs: a cell with b 0 is empty)
for _, Case in { { "ground", 40 }, { "water", 60 } } do
	local Label, From = Case[1], Case[2]
	local Of, At = Read(From, 0, 0, 16, 1, 16)
	for X = 1, 16 do
		local Cells = {}
		for Z = 1, 16 do
			local Occupancy = math.round(At[X][1][Z] * 256)
			table.insert(Cells, if Occupancy > 1 then `{Occupancy}` else "-")
		end
		print(`{Label} {X} {Of[X][1][16].Name}`, table.concat(Cells, " "))
	end
end
-- the rest: how many cells hold more than a 256th in each layer, and a sum of where, what and how full they are
for _, Case in { { "run", -42, -22, -42, 38, 10, 38 }, { "both", 78, -1, -1, 12, 6, 12 }, { "random", -22, 38, 8, 16, 16, 16 }, { "far", 1999, 2, -3001, 4, 4, 4 }, { "low", -2051, -301, 2989, 4, 4, 4 } } do
	local W, H, D = Case[5], Case[6], Case[7]
	local Of, At = Read(Case[2], Case[3], Case[4], W, H, D)
	for Y = 1, H do
		local Count, Sum = 0, 0
		for X = 1, W do
			for Z = 1, D do
				local Occupancy = math.round(At[X][Y][Z] * 256)
				if Occupancy > 1 then
					Count += 1
					Sum = (Sum * 31 + (X * 64 + Z) * 256 + Occupancy + Of[X][Y][Z].Value * 7919) % 1000000007
				end
			end
		end
		if Count > 0 then
			print(`{Case[1]} layer {Y}`, Count, Sum)
		end
	end
end
print("done")
