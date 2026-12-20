-- parity: clips
-- How ContentProvider reports an asset's fetch, as Roblox's reference states it (expected/docs_asset_fetches.txt names the pages), on
-- one own tone that loads (clips/7000000000000101.ogg) and an Animation's content id nothing holds (a Sound's file of Roblox's own reads
-- Success in Studio 0.751, there or not: studio_preload_files.luau): GetAssetFetchStatusChangedSignal's signal "fires
-- when the AssetFetchStatus of the provided content changes" with the status, AssetFetchFailed fires "passing the content ID of the
-- asset that failed", GetAssetFetchStatus reads what came of it, and PreloadAsync's callback gets each one's final status
-- members: ContentProvider:GetAssetFetchStatusChangedSignal, ContentProvider.AssetFetchFailed
local ContentProvider = game:GetService("ContentProvider")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local GOOD, BAD = "rbxassetid://7000000000000101", "rbxasset://docs_asset_fetches/none"
local Failed = {}
ContentProvider.AssetFetchFailed:Connect(function(Id)
	table.insert(Failed, Id)
end)
for Index, Id in { GOOD, BAD } do
	local Label = if Index == 1 then "loads" else "fails"
	local Changes = {}
	ContentProvider:GetAssetFetchStatusChangedSignal(Id):Connect(function(Status)
		table.insert(Changes, Status)
	end)
	local Item = Instance.new(if Index == 1 then "Sound" else "Animation")
	if Item:IsA("Sound") then
		Item.SoundId = Id
	else
		Item.AnimationId = Id
	end
	local Final = {}
	local Before = ContentProvider:GetAssetFetchStatus(Id)
	table.clear(Failed)
	ContentProvider:PreloadAsync({ Item }, function(Given, Status)
		table.insert(Final, `{Given == Id} {Status.Name}`)
	end)
	task.wait(0.1)
	Show(Label, function()
		local Last = Changes[#Changes]
		return `before {Before.Name}; called back {table.concat(Final, ", ")}; last change {if Last then Last.Name else "none"}`
			.. `, reads {ContentProvider:GetAssetFetchStatus(Id).Name}; failed {#Failed} {Failed[1] == Id}`
	end)
end
