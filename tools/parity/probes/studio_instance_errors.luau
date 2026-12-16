-- Error messages of Instance, Object and the value classes that the reference does not quote word for word: a destroyed
-- instance's locked Parent, a ClassName write, Instance.new of abstract classes and services, a missing child by dot, the
-- disabled FindFirstDescendant, IsDescendantOf(nil), attribute names the reference refuses, an overlong StringValue and an
-- overlong Name (no expected file: Studio records it)
-- members: Instance:Destroy, Object.ClassName, Instance.new, Instance:FindFirstDescendant, Instance:IsDescendantOf
-- members: Instance:SetAttribute, StringValue.Value, Instance.Name
local Dead = Instance.new("Folder")
Dead:Destroy()
print("destroyed-parent " .. P.try(function()
	Dead.Parent = Instance.new("Folder")
end))
print("classname-write " .. P.try(function()
	(Instance.new("Folder") :: any).ClassName = "Model"
end))
for _, ClassName in { "Instance", "BasePart", "ValueBase", "Object", "Workspace", "NotAClass" } do
	print("new-" .. ClassName .. " " .. P.try(Instance.new, ClassName))
end
print("missing-child " .. P.try(function()
	return (Instance.new("Folder") :: any).Nothing
end))
print("find-first-descendant " .. P.try(function()
	return Instance.new("Folder"):FindFirstDescendant("x")
end))
print("is-descendant-nil " .. P.try(function()
	return Instance.new("Folder"):IsDescendantOf(nil :: any)
end))
for Index, Name in { "a b", "a@b", string.rep("y", 101), "RBXName", "" } do
	print("attribute-name-" .. Index .. " " .. P.try(function()
		Instance.new("Folder"):SetAttribute(Name, 1)
	end))
end
local Text = Instance.new("StringValue")
print("string-too-long " .. P.try(function()
	Text.Value = string.rep("b", 200001)
end))
print("string-too-long-kept " .. #Text.Value)
local Named = Instance.new("Folder")
print("name-101 " .. P.try(function()
	Named.Name = string.rep("m", 101)
end))
print("name-101-length " .. #Named.Name)
