-- What Roblox's reference states of a Collection's typeof (expected/docs_collection_conflict.txt names the page), kept
-- apart from docs_collection.luau: an older measurement kept by r-engine's tests disagrees, so r-engine stays as it is
-- until Studio is recorded.
-- not counted (what the page states of the type, no one member's)
local CollectionService = game:GetService("CollectionService")
local Workspace = game:GetService("Workspace")
local Tag = "DocsCollectionProbe"
local function Line(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error"))
end
local function Settle()
	task.wait()
	task.wait()
end

local Root = Instance.new("Folder")
Root.Name = "DocsCollection"
local Parts = {}
for Index = 1, 3 do
	local Part = Instance.new("Part")
	Part.Name = "P" .. Index
	Part.Anchored = true
	Part.CFrame = CFrame.new(Index * 3, 900, 0)
	Part:AddTag(Tag)
	Part.Parent = Root
	Parts[Index] = Part
end
local Untagged = Instance.new("Part")
Untagged.Name = "Untagged"
Untagged.Anchored = true
Untagged.Parent = Root
Root.Parent = Workspace

local Query = "Part." .. Tag
local Collection = CollectionService:CreateCollection(Query, Root)
Line("type", function()
	return typeof(Collection)
end)
Collection:Destroy()
Root:Destroy()
