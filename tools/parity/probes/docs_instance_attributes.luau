-- Instance attributes and tags as Roblox's reference states them (expected/docs_instance_attributes.txt names the page):
-- GetAttribute's nil for an unset name, SetAttribute and the values the page's examples store, nil removing an attribute,
-- GetAttributes' dictionary of non-nil values, the naming rules (allowed characters, 100 characters, no RBX prefix),
-- AttributeChanged (with the name, also for nil), GetAttributeChangedSignal (only its attribute, the same event per name),
-- and AddTag (no effect when present), HasTag, GetTags and RemoveTag (no error when absent)
-- members: Instance:GetAttribute, Instance:SetAttribute, Instance:GetAttributes, Instance.AttributeChanged, Instance:GetAttributeChangedSignal
-- members: Instance:AddTag, Instance:HasTag, Instance:GetTags, Instance:RemoveTag
local Part = Instance.new("Part")

-- "If no attribute has been assigned, nil is returned"
print("get-unset " .. tostring(Part:GetAttribute("InitialPosition")))
-- the page's examples: a Vector3 and a boolean
Part:SetAttribute("InitialPosition", Vector3.new(0, 10, 0))
Part:SetAttribute("CanUse", true)
local Position = Part:GetAttribute("InitialPosition")
print("get-vector3 " .. typeof(Position) .. " " .. P.nums(Position.X, Position.Y, Position.Z))
print("get-boolean " .. typeof(Part:GetAttribute("CanUse")) .. " " .. tostring(Part:GetAttribute("CanUse")))
Part:SetAttribute("Count", 75)
Part:SetAttribute("Label", "Fuji")
print("get-number " .. P.num(Part:GetAttribute("Count")))
print("get-string " .. Part:GetAttribute("Label"))
Part:SetAttribute("Count", -2.5)
print("get-overwritten " .. P.num(Part:GetAttribute("Count")))

-- GetAttributes: "a dictionary of key-value pairs for each attribute where the key is the attribute's name and the value is a non-nil value"
local function Keys(Instance_)
	local Names = {}
	for Name, Value in Instance_:GetAttributes() do
		if Value ~= nil then
			table.insert(Names, Name)
		end
	end
	table.sort(Names)
	return table.concat(Names, ",")
end
print("attributes-type " .. type(Part:GetAttributes()))
print("attributes " .. Keys(Part))
print("attributes-value " .. tostring(Part:GetAttributes().CanUse) .. " " .. P.num(Part:GetAttributes().Count))
print("attributes-empty " .. tostring(next(Instance.new("Folder"):GetAttributes()) == nil))
-- "If the value given is nil, the attribute will be removed"
Part:SetAttribute("Label", nil)
print("set-nil-get " .. tostring(Part:GetAttribute("Label")))
print("set-nil-attributes " .. Keys(Part))

-- naming: alphanumeric characters, plus periods, hyphens, slashes and underscores; 100 characters or less
local Folder = Instance.new("Folder")
for Index, Name in { "Alpha9", "a.b", "a-b", "a/b", "a_b", string.rep("x", 100) } do
	print("name-allowed-" .. Index .. " " .. P.try(function()
		Folder:SetAttribute(Name, Index)
		return Folder:GetAttribute(Name)
	end))
end
-- "No spaces or unique symbols (such as @, ~, !) are allowed"; longer than 100; the RBX prefix is reserved for core scripts
for Index, Name in { "a b", "a@b", "a~b", "a!b", string.rep("y", 101), "RBXName" } do
	pcall(function()
		Folder:SetAttribute(Name, Index)
	end)
	print("name-refused-" .. Index .. " " .. tostring(Folder:GetAttributes()[Name] == nil))
end

P.sync()
-- AttributeChanged: "fires whenever any attribute is changed on the instance, including when an attribute is set to nil",
-- passing the attribute's name
local Changed = {}
Part.AttributeChanged:Connect(function(Name)
	table.insert(Changed, tostring(Name))
end)
-- GetAttributeChangedSignal "only fires when the specific given attribute changes"
local CountFires = 0
Part:GetAttributeChangedSignal("Count"):Connect(function()
	CountFires += 1
end)
Part:SetAttribute("Count", 10)
P.sync()
Part:SetAttribute("CanUse", false)
P.sync()
Part:SetAttribute("InitialPosition", nil)
P.sync()
print("attribute-changed " .. table.concat(Changed, ","))
print("attribute-signal-fires " .. CountFires)
-- "Subsequent calls to this method on the same object with the same attribute name return the same event"
print("attribute-signal-same " .. tostring(Part:GetAttributeChangedSignal("Count") == Part:GetAttributeChangedSignal("Count")))
print("attribute-signal-type " .. typeof(Part:GetAttributeChangedSignal("Count")))

-- tags
local Tagged = Instance.new("Folder")
print("tags-none " .. #Tagged:GetTags() .. " " .. tostring(Tagged:HasTag("Fruit")))
Tagged:AddTag("Fruit")
print("has-tag " .. tostring(Tagged:HasTag("Fruit")))
print("has-tag-other " .. tostring(Tagged:HasTag("Apple")))
-- "with no effect if the tag is already applied"
Tagged:AddTag("Fruit")
Tagged:AddTag("Apple")
local Tags = Tagged:GetTags()
table.sort(Tags)
print("get-tags " .. type(Tags) .. " " .. #Tags .. " " .. table.concat(Tags, ","))
print("get-tags-strings " .. typeof(Tags[1]) .. " " .. typeof(Tags[2]))
Tagged:RemoveTag("Fruit")
print("remove-tag " .. tostring(Tagged:HasTag("Fruit")) .. " " .. tostring(Tagged:HasTag("Apple")) .. " " .. #Tagged:GetTags())
-- "It will not throw an error if the object does not have the tag"
print("remove-absent-ok " .. tostring((pcall(function()
	Tagged:RemoveTag("Missing")
end))))
