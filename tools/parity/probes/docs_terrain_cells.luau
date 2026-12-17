-- Terrain:CountCells as Roblox's reference states it (expected/docs_terrain_cells.txt names the page): "the approximate number of
-- non-empty cells", those with "a material other than Air and an occupancy greater than zero": none in a cleared Terrain, some in a
-- filled one, about twice as many for twice the volume, none again once cleared. No exact count is checked.
-- members: Terrain:CountCells
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Terrain = workspace.Terrain
local function Fill(Height, Material)
	Terrain:FillRegion(Region3.new(Vector3.zero, Vector3.new(64, Height, 64)), 4, Material)
	return Terrain:CountCells()
end
Show("cleared", function()
	Terrain:Clear()
	return Terrain:CountCells()
end)
Show("filled", function()
	local Once = Fill(32, Enum.Material.Grass)
	local Twice = Fill(64, Enum.Material.Grass)
	return `some {Once > 0}, twice the volume about twice {Twice / Once > 1.5 and Twice / Once < 2.5}`
end)
Show("emptied", function()
	local Full = Terrain:CountCells()
	return `fewer with half made Air {Fill(32, Enum.Material.Air) < Full}`
end)
Show("cleared-again", function()
	Terrain:Clear()
	return Terrain:CountCells()
end)
