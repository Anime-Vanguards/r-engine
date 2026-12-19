-- WorldToCellPreferEmpty and WorldToCellPreferSolid at points inside a cell, for a recording: the page prefers a kind only "on a grid
-- edge", but a Studio 0.751 play test answers the centre of a solid cell (242, 402, 2) with its empty neighbour on X (docs_terrain.luau).
-- Points across one cell, with its neighbours filled in turn, show which neighbour it takes and from where.
-- members: Terrain:WorldToCell, Terrain:WorldToCellPreferEmpty, Terrain:WorldToCellPreferSolid
local Terrain = workspace.Terrain
local function V(Value)
	return `{Value.X} {Value.Y} {Value.Z}`
end
local function Cells(MinX, MinY, MinZ, MaxX, MaxY, MaxZ)
	return Region3.new(Vector3.new(MinX, MinY, MinZ) * 4, Vector3.new(MaxX, MaxY, MaxZ) * 4)
end
local Points = {
	{ "centre", 242, 402, 2 },
	{ "x-quarter", 241, 402, 2 },
	{ "x-three-quarters", 243, 402, 2 },
	{ "x-just-below-centre", 241.9, 402, 2 },
	{ "x-just-above-centre", 242.1, 402, 2 },
	{ "y-quarter", 242, 401, 2 },
	{ "y-three-quarters", 242, 403, 2 },
	{ "z-quarter", 242, 402, 1 },
	{ "z-three-quarters", 242, 402, 3 },
	{ "low-corner-side", 240.5, 400.5, 0.5 },
	{ "high-corner-side", 243.5, 403.5, 3.5 },
	{ "x-edge-low", 240, 402, 2 },
	{ "x-edge-high", 244, 402, 2 },
}
local function Scene(Label)
	local Parts = {}
	for _, Point in Points do
		local At = Vector3.new(Point[2], Point[3], Point[4])
		table.insert(Parts, `{Point[1]}={V(Terrain:WorldToCell(At))}/{V(Terrain:WorldToCellPreferSolid(At))}/{V(Terrain:WorldToCellPreferEmpty(At))}`)
	end
	print(Label .. " " .. table.concat(Parts, "; "))
end
-- one solid cell, (60, 100, 0)
Terrain:FillRegion(Cells(60, 100, 0, 61, 101, 1), 4, Enum.Material.Rock)
Scene("alone")
-- its X neighbours solid too
Terrain:FillRegion(Cells(59, 100, 0, 60, 101, 1), 4, Enum.Material.Rock)
Terrain:FillRegion(Cells(61, 100, 0, 62, 101, 1), 4, Enum.Material.Rock)
Scene("x-row")
-- and its Y neighbours
Terrain:FillRegion(Cells(60, 99, 0, 61, 100, 1), 4, Enum.Material.Rock)
Terrain:FillRegion(Cells(60, 101, 0, 61, 102, 1), 4, Enum.Material.Rock)
Scene("x-and-y")
-- an empty cell among solid ones: (60, 100, 0) cleared, its neighbours kept
Terrain:FillRegion(Cells(60, 100, 0, 61, 101, 1), 4, Enum.Material.Air)
Scene("hole")
Terrain:Clear()
