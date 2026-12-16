-- CollectionService's tags as Roblox's reference states them (expected/docs_collection_service.txt names the page): AddTag
-- doing nothing for a tag already applied, HasTag and GetTags agreeing, GetTagged returning only DataModel descendants,
-- the added and removed signals firing on AddTag / RemoveTag and on a tagged instance entering or leaving the DataModel
-- (and the same signal object per tag), GetAllTags following a tag's use, TagAdded and TagRemoved firing once per tag
-- lifetime and deferred, and GetCollections empty for an instance no query matches
-- members: CollectionService:AddTag, CollectionService:RemoveTag, CollectionService:HasTag, CollectionService:GetTags
-- members: CollectionService:GetTagged, CollectionService:GetAllTags, CollectionService:GetInstanceAddedSignal
-- members: CollectionService:GetInstanceRemovedSignal, CollectionService.TagAdded, CollectionService.TagRemoved
-- members: CollectionService:GetCollections
local CollectionService = game:GetService("CollectionService")
P.sync()
local Tag = "DocsProbeTag"
local function Has(List, Item)
	for _, Each in List do
		if Each == Item then
			return true
		end
	end
	return false
end

local Part = Instance.new("Part")
Part.Parent = workspace
local Added, Removed = {}, {}
local AddedConnection = CollectionService:GetInstanceAddedSignal(Tag):Connect(function(Instance)
	table.insert(Added, if Instance == Part then "part" else Instance.Name)
end)
local RemovedConnection = CollectionService:GetInstanceRemovedSignal(Tag):Connect(function(Instance)
	table.insert(Removed, if Instance == Part then "part" else Instance.Name)
end)
local TagAdded, TagRemoved = {}, {}
local TagAddedConnection = CollectionService.TagAdded:Connect(function(Name)
	if Name == Tag then
		table.insert(TagAdded, Name)
	end
end)
local TagRemovedConnection = CollectionService.TagRemoved:Connect(function(Name)
	if Name == Tag then
		table.insert(TagRemoved, Name)
	end
end)
-- "Subsequent calls to this method with the same tag return the same signal object"
print("same-added-signal " .. tostring(CollectionService:GetInstanceAddedSignal(Tag) == CollectionService:GetInstanceAddedSignal(Tag)))
print("same-removed-signal " .. tostring(CollectionService:GetInstanceRemovedSignal(Tag) == CollectionService:GetInstanceRemovedSignal(Tag)))

print("before " .. tostring(CollectionService:HasTag(Part, Tag)) .. " " .. #CollectionService:GetTags(Part) .. " " .. #CollectionService:GetTagged(Tag)
	.. " " .. tostring(Has(CollectionService:GetAllTags(), Tag)))
CollectionService:AddTag(Part, Tag)
-- TagAdded "fires asynchronously (deferred to the next resumption point), not synchronously inside the AddTag() call"
print("tag-added-inside-call " .. #TagAdded)
local Tags = CollectionService:GetTags(Part)
print("added " .. tostring(CollectionService:HasTag(Part, Tag)) .. " " .. #Tags .. " " .. tostring(Tags[1]))
local Tagged = CollectionService:GetTagged(Tag)
print("tagged " .. #Tagged .. " " .. tostring(Tagged[1] == Part))
-- "A tag appears in the result as soon as any instance bearing it enters the DataModel"
print("all-tags-in-use " .. tostring(Has(CollectionService:GetAllTags(), Tag)))
-- "doing nothing if the tag is already applied to that instance"
CollectionService:AddTag(Part, Tag)
print("added-twice " .. #CollectionService:GetTags(Part) .. " " .. #CollectionService:GetTagged(Tag))
task.wait()
print("added-signal " .. table.concat(Added, ",") .. " tag-added " .. #TagAdded)

-- a second instance with the tag: the instance signal fires again, TagAdded does not ("once per tag lifetime")
local Other = Instance.new("Part")
Other.Name = "Other"
Other.Parent = workspace
CollectionService:AddTag(Other, Tag)
task.wait()
print("second-instance " .. table.concat(Added, ",") .. " tag-added " .. #TagAdded .. " tagged " .. #CollectionService:GetTagged(Tag))

-- RemoveTag: the removed signal fires; HasTag false; GetTagged leaves it out
CollectionService:RemoveTag(Part, Tag)
print("removed " .. tostring(CollectionService:HasTag(Part, Tag)) .. " " .. #CollectionService:GetTags(Part) .. " " .. #CollectionService:GetTagged(Tag))
task.wait()
print("removed-signal " .. table.concat(Removed, ",") .. " tag-removed " .. #TagRemoved)

-- a tagged instance outside the DataModel: it has the tag, GetTagged leaves it out
local Loose = Instance.new("Part")
Loose.Name = "Loose"
CollectionService:AddTag(Loose, Tag)
print("loose " .. tostring(CollectionService:HasTag(Loose, Tag)) .. " " .. tostring(Has(CollectionService:GetTagged(Tag), Loose)))
task.wait()
-- entering the DataModel fires the added signal; leaving it fires the removed one
Loose.Parent = workspace
print("loose-parented " .. tostring(Has(CollectionService:GetTagged(Tag), Loose)))
task.wait()
Loose.Parent = nil
task.wait()
print("loose-signals added " .. table.concat(Added, ",") .. " removed " .. table.concat(Removed, ","))

-- the last instance with the tag leaves: TagRemoved once, and GetAllTags drops it at once
Other:Destroy()
print("all-tags-after-last " .. tostring(Has(CollectionService:GetAllTags(), Tag)))
task.wait()
print("tag-removed " .. #TagRemoved .. " " .. tostring(TagRemoved[1]) .. " tag-added " .. #TagAdded .. " " .. tostring(TagAdded[1]))
print("removed-final " .. table.concat(Removed, ","))

-- "Empty if the instance matches no active query"
print("collections " .. #CollectionService:GetCollections(Part))

AddedConnection:Disconnect()
RemovedConnection:Disconnect()
TagAddedConnection:Disconnect()
TagRemovedConnection:Disconnect()
Part:Destroy()
