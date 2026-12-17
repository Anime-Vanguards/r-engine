-- Collection as Roblox's reference states it: Query and Root as passed (Root defaulting to Workspace), Enabled
-- defaulting to true, OnAdded firing for members already there when first assigned, GetCount and ForEach over the
-- members, a callback assignable only once, a misspelled event callback and a non-boolean Enabled raising errors,
-- Enabled false firing OnRemoved for every member and true firing OnAdded again, OnRemoved firing when an instance
-- stops matching, and Destroy firing OnRemoved for every member, after which ForEach raises an error. Each line runs
-- on its own, printing "error" if its calls raise one.
-- (a Collection's typeof: docs_collection_conflict.luau)
-- members: CollectionService:CreateCollection, Collection.Query, Collection.Root, Collection.Enabled, Collection:GetCount, Collection:ForEach, Collection:Destroy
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
-- "Read-only. The query passed to CreateCollection()" / "The root passed to CreateCollection()"
Line("query", function()
	return Collection.Query
end)
Line("root", function()
	return Collection.Root == Root
end)
-- "Defaults to true"
Line("enabled-default", function()
	return Collection.Enabled
end)
-- "which defaults to Workspace"
Line("root-default", function()
	local Other = CollectionService:CreateCollection(Query)
	local IsWorkspace = Other.Root == Workspace
	pcall(function()
		Other:Destroy()
	end)
	return IsWorkspace
end)

local Added, Removed = {}, {}
local function Names(List)
	local Out = table.clone(List)
	table.sort(Out)
	return P.num(#Out) .. " " .. table.concat(Out, ",")
end
local function Count()
	local Ok, Value = pcall(function()
		return Collection:GetCount()
	end)
	return if Ok then P.num(Value) else "error"
end
-- "When you first assign OnAdded, it also fires once for every instance already in the collection"
pcall(function()
	function Collection.OnAdded(Instance)
		table.insert(Added, Instance.Name)
	end
	function Collection.OnRemoved(Instance)
		table.insert(Removed, Instance.Name)
	end
end)
Settle()
print("on-added-existing " .. Names(Added))
print("get-count " .. Count())
Line("for-each", function()
	local Visited = {}
	Collection:ForEach(function(Instance)
		table.insert(Visited, Instance.Name)
	end)
	return Names(Visited)
end)
-- "Each callback can be assigned only once. Reassigning it raises an error"
print("reassign-errors " .. tostring(not pcall(function()
	Collection.OnAdded = function() end
end)))
-- "An event or property name that doesn't exist on any class, such as a misspelled OnTuched, raises an error when assigned"
print("misspelled-errors " .. tostring(not pcall(function()
	(Collection :: any).OnTuched = function() end
end)))
-- "Assigning a non-boolean value raises an error"
Line("enabled-non-boolean-errors", function()
	local Raised = not pcall(function()
		(Collection :: any).Enabled = 1
	end)
	return tostring(Raised) .. " " .. tostring(Collection.Enabled)
end)

-- OnRemoved "Fires when an instance stops matching. For example, its tag is removed"
Parts[1]:RemoveTag(Tag)
Settle()
print("tag-removed " .. Names(Removed) .. " count " .. Count())
-- a new matching instance joins
Untagged:AddTag(Tag)
Settle()
print("tag-added " .. Names(Added) .. " count " .. Count())

-- "Setting it to false fires OnRemoved for every member ... Setting it back to true ... fires OnAdded for every matching instance"
table.clear(Added)
table.clear(Removed)
local Disabled = pcall(function()
	Collection.Enabled = false
end)
Settle()
print("disabled " .. tostring(Disabled and not Collection.Enabled) .. " removed " .. Names(Removed))
pcall(function()
	Collection.Enabled = true
end)
Settle()
print("enabled-again added " .. Names(Added) .. " count " .. Count())

-- Destroy: "Fires OnRemoved for every member" and "calling ForEach() raises an error"
table.clear(Removed)
local Destroyed = pcall(function()
	Collection:Destroy()
end)
Settle()
print("destroy-removed " .. tostring(Destroyed) .. " " .. Names(Removed))
print("for-each-after-destroy-errors " .. tostring(Destroyed and not pcall(function()
	Collection:ForEach(function() end)
end)))
Root:Destroy()
