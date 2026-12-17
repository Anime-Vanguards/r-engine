-- What Roblox's reference states of GrassLength written (expected/docs_terrain_conflict.txt names the page), kept apart
-- from docs_terrain.luau: an older measurement found a game script lacks the capability to write it, so r-engine stays
-- as it is until Studio is recorded.
-- members: Terrain.GrassLength
local Terrain = workspace.Terrain
-- GrassLength: "Valid values are between 0.1 and 1"; its write security is None (its capability is Environment)
local GrassLength = Terrain.GrassLength
print("grass-length-write-ok " .. tostring((pcall(function()
	Terrain.GrassLength = 0.5
end))))
print("grass-length " .. P.num(Terrain.GrassLength))
pcall(function()
	Terrain.GrassLength = GrassLength
end)
