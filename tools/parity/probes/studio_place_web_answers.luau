-- What a Studio play test's client answers, after the web's wait, for two web methods whose answer an unpublished place decides
-- (expected/studio_place_web_answers.txt names the recording): GetDeveloperProductsAsync, which "Returns a Pages object which
-- contains information for all of the current experience's developer products", in a place that belongs to no experience, and
-- GetAssetIdsForPackageAsync for package ids no asset can have (0 and -1), and their argument casts. A call that yields is
-- marked so; one that answers after 8 s of game time prints "waits".
-- members: MarketplaceService:GetDeveloperProductsAsync, AssetService:GetAssetIdsForPackageAsync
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
local Assets = game:GetService("AssetService")
print(`unpublished: place {game.PlaceId} experience {game.GameId}`)
Say("developer-products", function() return Marketplace:GetDeveloperProductsAsync() end)
Say("developer-products-argument", function() return Marketplace:GetDeveloperProductsAsync(5) end)
Say("package-ids-zero", function() return Assets:GetAssetIdsForPackageAsync(0) end)
Say("package-ids-negative", function() return Assets:GetAssetIdsForPackageAsync(-1) end)
Say("package-ids-text", function() return Assets:GetAssetIdsForPackageAsync("x") end)
Say("package-ids-none", function() return Assets:GetAssetIdsForPackageAsync() end)
