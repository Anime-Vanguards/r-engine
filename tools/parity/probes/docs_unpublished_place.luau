-- DataModel.PlaceVersion of a place that was never published, as Roblox's reference states it (expected/docs_unpublished_place.txt
-- names the page): "0 for all unpublished experiences"
-- members: DataModel.PlaceVersion
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
Show("place-version", function()
	return if game.GameId == 0 then tostring(game.PlaceVersion) else "a published place"
end)
