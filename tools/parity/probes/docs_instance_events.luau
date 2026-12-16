-- Instance's tree events as Roblox's reference states them (expected/docs_instance_events.txt names the page), read after a
-- resumption point (signals are deferred): ChildAdded and ChildRemoved only for immediate children (also on Destroy and on a
-- move to another parent), DescendantAdded for the object and each of its descendants, DescendantRemoving with the descendant
-- first and before ChildRemoved, AncestryChanged's child and new parent, and Destroying for the object and its descendants at
-- the next resumption point after Destroy
-- members: Instance.ChildAdded, Instance.ChildRemoved, Instance.DescendantAdded, Instance.DescendantRemoving, Instance.AncestryChanged, Instance.Destroying
local function Make(Name, Parent)
	local Object = Instance.new("Folder")
	Object.Name = Name
	Object.Parent = Parent
	return Object
end
local function Sorted(List)
	local Copy = table.clone(List)
	table.sort(Copy)
	return table.concat(Copy, ",")
end

P.sync()
local Root = Make("Root", nil)
local Log = {}
local function Clear()
	table.clear(Log)
end
local function Of(Kind)
	local Names = {}
	for _, Entry in Log do
		if Entry[1] == Kind then
			table.insert(Names, Entry[2])
		end
	end
	return Names
end
local function IndexOf(Kind, Name)
	for Index, Entry in Log do
		if Entry[1] == Kind and Entry[2] == Name then
			return Index
		end
	end
	return 0
end
local AddedParentSet = true
Root.ChildAdded:Connect(function(Child)
	table.insert(Log, { "ChildAdded", Child.Name })
	-- "Fires after an object is parented to this Instance"
	AddedParentSet = AddedParentSet and Child.Parent == Root
end)
Root.ChildRemoved:Connect(function(Child)
	table.insert(Log, { "ChildRemoved", Child.Name })
end)
Root.DescendantAdded:Connect(function(Descendant)
	table.insert(Log, { "DescendantAdded", Descendant.Name })
end)
Root.DescendantRemoving:Connect(function(Descendant)
	table.insert(Log, { "DescendantRemoving", Descendant.Name })
end)

-- parenting a tree: ChildAdded for the child only; DescendantAdded "for this object and all of its descendants individually"
local A = Make("A", nil)
local A1 = Make("A1", A)
Make("A2", A1)
A.Parent = Root
P.sync()
print("child-added " .. Sorted(Of("ChildAdded")))
print("child-added-parent-set " .. tostring(AddedParentSet))
print("descendant-added " .. #Of("DescendantAdded") .. " " .. Sorted(Of("DescendantAdded")))
print("removed-on-add " .. #Of("ChildRemoved") + #Of("DescendantRemoving"))

-- a grandchild: "this event only operates for immediate children"; DescendantAdded sees it
Clear()
Make("X", A1)
P.sync()
print("grandchild-child-added " .. #Of("ChildAdded"))
print("grandchild-descendant-added " .. Sorted(Of("DescendantAdded")))

-- removing a child that has descendants: DescendantRemoving "fires with the descendant first, followed by its
-- descendants", and before ChildRemoved for a direct child
Clear()
A.Parent = nil
P.sync()
local Removing = Of("DescendantRemoving")
print("descendant-removing-count " .. #Removing)
print("descendant-removing-first " .. tostring(Removing[1]))
print("descendant-removing-all " .. Sorted(Removing))
print("child-removed " .. Sorted(Of("ChildRemoved")))
local RemovingA, RemovedA = IndexOf("DescendantRemoving", "A"), IndexOf("ChildRemoved", "A")
print("descendant-removing-before-child-removed " .. tostring(RemovingA > 0 and RemovedA > 0 and RemovingA < RemovedA))

-- ChildRemoved: "when an object's parent is changed from this Instance to something other than this Instance"
local Other = Make("Other", nil)
local Moved = Make("Moved", Root)
P.sync()
Clear()
Moved.Parent = Other
P.sync()
print("child-removed-moved " .. Sorted(Of("ChildRemoved")))
print("descendant-removing-moved " .. Sorted(Of("DescendantRemoving")))
-- "this event will also fire when a child is destroyed"
local Doomed = Make("Doomed", Root)
P.sync()
Clear()
Doomed:Destroy()
P.sync()
print("child-removed-destroyed " .. Sorted(Of("ChildRemoved")))
print("descendant-removing-destroyed " .. Sorted(Of("DescendantRemoving")))
-- a grandchild's removal: DescendantRemoving fires, ChildRemoved does not
local Holder = Make("Holder", Root)
local Inner = Make("Inner", Holder)
P.sync()
Clear()
Inner.Parent = nil
P.sync()
print("grandchild-child-removed " .. #Of("ChildRemoved"))
print("grandchild-descendant-removing " .. Sorted(Of("DescendantRemoving")))

-- AncestryChanged: "Fires when this instance is reparented or when any of its ancestors is reparented", with child "the
-- instance whose Parent property changed" and parent "The new parent of the child parameter"
local Top1, Top2 = Make("Top1", nil), Make("Top2", nil)
local M = Make("M", Top1)
local N = Make("N", M)
local Ancestry = {}
N.AncestryChanged:Connect(function(Child, Parent)
	table.insert(Ancestry, "N<" .. Child.Name .. ">" .. (if Parent then Parent.Name else "nil"))
end)
M.AncestryChanged:Connect(function(Child, Parent)
	table.insert(Ancestry, "M<" .. Child.Name .. ">" .. (if Parent then Parent.Name else "nil"))
end)
M.Parent = Top2
P.sync()
print("ancestry-ancestor-moved " .. Sorted(Ancestry))
table.clear(Ancestry)
N.Parent = Top1
P.sync()
print("ancestry-self-moved " .. Sorted(Ancestry))
table.clear(Ancestry)
N.Parent = nil
P.sync()
print("ancestry-to-nil " .. Sorted(Ancestry))

-- Destroying: with Deferred signal behavior it "fires at the next resumption point, which will be after the Instance or one
-- of its ancestors is destroyed"
local Q = Make("Q", nil)
local R = Make("R", Q)
local Destroying = {}
local ParentInHandler = "unset"
Q.Destroying:Connect(function()
	table.insert(Destroying, "Q")
end)
R.Destroying:Connect(function()
	table.insert(Destroying, "R")
	ParentInHandler = tostring(R.Parent)
end)
Q:Destroy()
print("destroying-before-resume " .. #Destroying)
P.sync()
print("destroying " .. Sorted(Destroying))
print("destroying-descendant-parent " .. ParentInHandler)
