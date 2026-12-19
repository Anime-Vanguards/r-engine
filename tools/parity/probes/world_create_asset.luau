-- parity: studio=false
-- AssetService:CreateAssetAsync and CreateAssetVersionAsync from a running game's client and server, as a recording of Roblox shows
-- them (expected/world_create_asset.txt and expected/server/ name it): refused at once outside Studio, after the casts of their
-- arguments. (In Studio they need a beta feature and could upload, so no Studio play test calls them.)
-- members: AssetService:CreateAssetAsync, AssetService:CreateAssetVersionAsync
local Assets = game:GetService("AssetService")
local function Say(Label, Function)
	local Text
	local Thread = task.spawn(function()
		Text = P.try(Function)
	end)
	if not Text then
		pcall(task.cancel, Thread)
		Text = "waits"
	end
	print(`{Label}: {Text}`)
end
Say("create", function() return Assets:CreateAssetAsync(Instance.new("Part"), Enum.AssetType.Model) end)
Say("create-image", function() return Assets:CreateAssetAsync(Instance.new("Part"), Enum.AssetType.Image) end)
Say("create-none", function() return (Assets :: any):CreateAssetAsync() end)
Say("create-number", function() return (Assets :: any):CreateAssetAsync(5, Enum.AssetType.Model) end)
Say("create-no-type", function() return (Assets :: any):CreateAssetAsync(Instance.new("Part")) end)
Say("create-type-text", function() return (Assets :: any):CreateAssetAsync(Instance.new("Part"), "x") end)
Say("version", function() return Assets:CreateAssetVersionAsync(Instance.new("Part"), Enum.AssetType.Model, 1) end)
Say("version-no-id", function() return (Assets :: any):CreateAssetVersionAsync(Instance.new("Part"), Enum.AssetType.Model) end)
Say("version-id-text", function() return (Assets :: any):CreateAssetVersionAsync(Instance.new("Part"), Enum.AssetType.Model, "x") end)
