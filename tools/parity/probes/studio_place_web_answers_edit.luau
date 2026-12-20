-- parity: context=edit capture=studio
-- What Studio's edit session answers a plugin's MarketplaceService:GetDeveloperProductsAsync in a place that belongs to no experience
-- (studio_place_web_answers asks a play test's client the same): the method waits for Roblox's web, "Returns a Pages object which
-- contains information for all of the current experience's developer products". A call that yields is marked so; one that answers after
-- 8 s prints "waits".
local function Say(Label, Function, ...)
	local Text
	local Args = table.pack(...)
	local Thread = task.spawn(function()
		local Results = table.pack(pcall(Function, table.unpack(Args, 1, Args.n)))
		if Results[1] then
			local Parts = {}
			for Index = 2, Results.n do
				local Value = Results[Index]
				table.insert(Parts, if type(Value) == "table" then "table" else tostring(Value))
			end
			Text = "ok " .. table.concat(Parts, " ")
		else
			Text = "error " .. P.err(Results[2])
		end
	end)
	local Immediate = Text ~= nil
	local Waited = 0
	while not Text and Waited < 160 do
		Waited += 1
		task.wait(0.05)
	end
	if not Text then
		pcall(task.cancel, Thread)
		Text = "waits"
	end
	print(`{Label}: {if Immediate then "" else "(yielded) "}{Text}`)
end
local Marketplace = game:GetService("MarketplaceService")
print(`unpublished: place {game.PlaceId} experience {game.GameId}`)
Say("developer-products", function() return Marketplace:GetDeveloperProductsAsync() end)
Say("developer-products-argument", function() return Marketplace:GetDeveloperProductsAsync(5) end)
