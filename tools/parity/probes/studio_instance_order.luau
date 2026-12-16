-- Orders and copies the reference leaves open: the order deferred tree events reach their handlers in one batch (ChildAdded
-- against DescendantAdded, a grandchild's DescendantRemoving against its parent's ChildRemoved), Changed for Parent, whether
-- Clone and Instance.fromExisting copy attributes, tags and Parent, which attribute value types SetAttribute takes, and
-- GetChildren's order (no expected file: Studio records it)
-- members: Instance.ChildAdded, Instance.DescendantAdded, Instance.DescendantRemoving, Instance.ChildRemoved, Object.Changed
-- members: Instance:Clone, Instance.fromExisting, Instance:SetAttribute, Instance:GetChildren
P.sync()
local Root = Instance.new("Folder")
Root.Name = "Root"
local Log = {}
Root.ChildAdded:Connect(function(Child)
	table.insert(Log, "ChildAdded:" .. Child.Name)
end)
Root.DescendantAdded:Connect(function(Child)
	table.insert(Log, "DescendantAdded:" .. Child.Name)
end)
Root.ChildRemoved:Connect(function(Child)
	table.insert(Log, "ChildRemoved:" .. Child.Name)
end)
Root.DescendantRemoving:Connect(function(Child)
	table.insert(Log, "DescendantRemoving:" .. Child.Name)
end)
local Changed = {}
local A = Instance.new("Folder")
A.Name = "A"
local B = Instance.new("Folder")
B.Name = "B"
B.Parent = A
A.Changed:Connect(function(Property)
	table.insert(Changed, Property)
end)
A.Parent = Root
P.sync()
print("added-order " .. table.concat(Log, ","))
print("changed-on-parent " .. table.concat(Changed, ","))
table.clear(Log)
A.Parent = nil
P.sync()
print("removed-order " .. table.concat(Log, ","))

-- GetChildren's order after adding C1, C2, C3 in that order
local Ordered = Instance.new("Folder")
for Index = 1, 3 do
	local Child = Instance.new("Folder")
	Child.Name = "C" .. Index
	Child.Parent = Ordered
end
local Names = {}
for _, Child in Ordered:GetChildren() do
	table.insert(Names, Child.Name)
end
print("children-order " .. table.concat(Names, ","))

-- what Clone and fromExisting carry over
local Source = Instance.new("Folder")
Source.Parent = Root
Source:SetAttribute("Count", 3)
Source:AddTag("Tagged")
local Cloned = Source:Clone()
print("clone-attribute " .. tostring(Cloned:GetAttribute("Count")) .. " tag " .. tostring(Cloned:HasTag("Tagged")))
local Existing = Instance.fromExisting(Source)
print("from-existing-attribute " .. tostring(Existing:GetAttribute("Count")) .. " tag " .. tostring(Existing:HasTag("Tagged")) .. " parent " .. tostring(Existing.Parent == Root))

-- which values an attribute takes
local Holder = Instance.new("Folder")
local Cases = {
	{ "boolean", true }, { "number", 1.5 }, { "string", "s" }, { "UDim", UDim.new(1, 2) }, { "UDim2", UDim2.new(1, 2, 3, 4) },
	{ "BrickColor", BrickColor.new("Bright blue") }, { "Color3", Color3.new(1, 0, 0) }, { "Vector2", Vector2.new(1, 2) },
	{ "Vector3", Vector3.new(1, 2, 3) }, { "CFrame", CFrame.new(1, 2, 3) }, { "NumberSequence", NumberSequence.new(1) },
	{ "ColorSequence", ColorSequence.new(Color3.new(1, 1, 1)) }, { "NumberRange", NumberRange.new(1, 2) },
	{ "Rect", Rect.new(1, 2, 3, 4) }, { "EnumItem", Enum.NormalId.Top }, { "Font", Font.new("rbxasset://fonts/families/Arial.json") },
	{ "Instance", Instance.new("Folder") }, { "table", {} }, { "function", print }, { "Vector3int16", Vector3int16.new(1, 2, 3) },
}
for _, Case in Cases do
	print("attribute-type-" .. Case[1] .. " " .. P.try(function()
		Holder:SetAttribute("Value", Case[2])
		return typeof(Holder:GetAttribute("Value"))
	end))
end
