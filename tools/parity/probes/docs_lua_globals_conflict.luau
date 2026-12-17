-- What Roblox's reference states of pairs returning next (expected/docs_lua_globals_conflict.txt names the page), kept
-- apart from docs_lua_globals.luau: Luau's open source (MIT) does otherwise, and r-engine runs it.
-- members: pairs
local Dictionary = { a = 1, b = 2, 3 }
-- pairs: next, the table and nil
local PairsIterator, PairsTable, PairsStart = pairs(Dictionary)
print("pairs-returns " .. tostring(PairsIterator == next) .. " " .. tostring(PairsTable == Dictionary) .. " " .. tostring(PairsStart))
