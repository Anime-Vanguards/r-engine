-- parity: capture=hand
-- ContentProvider:PreloadAsync of files in Roblox's own content folder that Studio loads though no file of its install holds
-- them: it asks Roblox for them (recorded by hand through Studio's MCP server in a play test's client).
-- members: ContentProvider:PreloadAsync, ContentProvider:GetAssetFetchStatus
local ContentProvider = game:GetService("ContentProvider")
local function Preload(Label, Id, Item)
	local Before = ContentProvider:GetAssetFetchStatus(Id).Name
	local Seen, Outcome = {}, nil
	local Thread = task.spawn(function()
		local Ok, Result = pcall(function()
			ContentProvider:PreloadAsync({ Item }, function(Given, Status)
				table.insert(Seen, string.format("%s %s", if Given == Id then "the id" else string.format("%q", Given), Status.Name))
			end)
		end)
		Outcome = if Ok then "returned" else "error " .. P.err(Result)
	end)
	local Started = os.clock()
	while Outcome == nil and os.clock() - Started < 10 do
		task.wait()
	end
	if Outcome == nil then
		task.cancel(Thread)
		Outcome = "still waiting"
	end
	print(Label, "before", Before, Outcome, "callback [" .. table.concat(Seen, ", ") .. "]", "after", ContentProvider:GetAssetFetchStatus(Id).Name)
end
local function Through(Label, Class, Property, Id)
	local Item = Instance.new(Class)
	Item[Property] = Id
	Preload(Label, Id, Item)
	Item:Destroy()
end
Through("unheld Decal", "Decal", "Texture", "rbxasset://textures/SwordTexture.png")
Through("unheld ImageLabel", "ImageLabel", "Image", "rbxasset://textures/SpawnLocation.png")
