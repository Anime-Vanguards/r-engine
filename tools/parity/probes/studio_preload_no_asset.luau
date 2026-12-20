-- ContentProvider:PreloadAsync of things that name no asset: the empty text, an ImageLabel with no image, a file Roblox's content folder
-- lacks, a text that is no id and an empty list. For each, whether the call returns within 10 seconds, what its callback gets, and what
-- GetAssetFetchStatus reads before and after. (The empty id's own status is left out: two play tests of one Studio, the same probe, read
-- Failure and None from the first line to the last.)
-- members: ContentProvider:PreloadAsync, ContentProvider:GetAssetFetchStatus
local ContentProvider = game:GetService("ContentProvider")
local function Preload(Label, List)
	local Seen, Outcome = {}, nil
	local Thread = task.spawn(function()
		local Ok, Result = pcall(function()
			ContentProvider:PreloadAsync(List, function(Id, Status)
				table.insert(Seen, string.format("%q %s", Id, Status.Name))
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
	table.sort(Seen)
	print(Label, Outcome, "callback [" .. table.concat(Seen, ", ") .. "]")
end
Preload("empty list", {})
Preload("empty text", { "" })
local Image = Instance.new("ImageLabel")
Preload("ImageLabel", { Image })
Image:Destroy()
local Missing, NoId = "rbxasset://textures/parity_missing.png", "parity no id"
for _, Id in { Missing, NoId } do
	print(string.format("%q", Id), ContentProvider:GetAssetFetchStatus(Id).Name)
	Preload(string.format("%q", Id), { Id })
	print(string.format("%q", Id), ContentProvider:GetAssetFetchStatus(Id).Name)
	Preload(string.format("%q again", Id), { Id })
end
Preload("both", { Missing, NoId })
