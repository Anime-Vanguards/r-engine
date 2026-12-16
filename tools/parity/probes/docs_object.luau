-- Object as Roblox's reference states it (expected/docs_object.txt names the pages): ClassName names the class, ignores
-- inheritance and is read-only; IsA respects inheritance, is case-sensitive and is always true for "Object"; Changed passes
-- the changed property's name; GetPropertyChangedSignal fires only for its property, passes no arguments, returns the same
-- event for the same name, and is the way to see a ValueBase's other properties change
-- members: Object.ClassName, Object:IsA, Object.Changed, Object:GetPropertyChangedSignal
local Folder = Instance.new("Folder")
local Part = Instance.new("Part")
local Int = Instance.new("IntValue")

-- "A read-only string representing the class this Object belongs to"
print("classname-folder " .. Folder.ClassName)
print("classname-part " .. Part.ClassName)
print("classname-intvalue " .. Int.ClassName)
-- "this property is read only and cannot be altered by scripts"
local Wrote = pcall(function()
	(Folder :: any).ClassName = "Model"
end)
print("classname-write-ok " .. tostring(Wrote))
print("classname-after-write " .. Folder.ClassName)

-- "true if the object's class is equivalent to or a subclass of a given class"
print("isa-folder-folder " .. tostring(Folder:IsA("Folder")))
print("isa-folder-instance " .. tostring(Folder:IsA("Instance")))
-- "calling object:IsA("Object") will always return true"
print("isa-folder-object " .. tostring(Folder:IsA("Object")))
print("isa-part-object " .. tostring(Part:IsA("Object")))
-- the className argument is "Case-sensitive"
print("isa-folder-lowercase " .. tostring(Folder:IsA("folder")))
-- Folder inherits only from Instance
print("isa-folder-configuration " .. tostring(Folder:IsA("Configuration")))
print("isa-folder-valuebase " .. tostring(Folder:IsA("ValueBase")))
-- the page's example: a part IsA Part, BasePart and Instance
print("isa-part-part " .. tostring(Part:IsA("Part")))
print("isa-part-basepart " .. tostring(Part:IsA("BasePart")))
print("isa-part-instance " .. tostring(Part:IsA("Instance")))
-- IntValue inherits from ValueBase
print("isa-int-valuebase " .. tostring(Int:IsA("ValueBase")))
print("isa-int-instance " .. tostring(Int:IsA("Instance")))
print("isa-int-numbervalue " .. tostring(Int:IsA("NumberValue")))

P.sync()
-- Changed passes "The name of the property that changed"
local ChangedNames = {}
Folder.Changed:Connect(function(Property)
	table.insert(ChangedNames, tostring(Property))
end)
-- GetPropertyChangedSignal "only fires when the given property changes" and "will not pass any arguments"
local NameFires, NameArgs, ArchivableFires = 0, -1, 0
Folder:GetPropertyChangedSignal("Name"):Connect(function(...)
	NameFires += 1
	NameArgs = select("#", ...)
end)
Folder:GetPropertyChangedSignal("Archivable"):Connect(function()
	ArchivableFires += 1
end)
-- a ValueBase's Changed fires only for Value; GetPropertyChangedSignal sees its other properties
local IntNameFires = 0
Int:GetPropertyChangedSignal("Name"):Connect(function()
	IntNameFires += 1
end)
Folder.Name = "Renamed"
Int.Name = "Renamed"
P.sync()
print("changed-properties " .. table.concat(ChangedNames, ","))
print("changed-value-read " .. Folder.Name)
print("property-signal-fires " .. NameFires)
print("property-signal-args " .. NameArgs)
print("property-signal-other " .. ArchivableFires)
print("property-signal-valuebase-name " .. IntNameFires)
-- "Subsequent calls to this method on the same object with the same property name return the same event"
print("property-signal-same " .. tostring(Folder:GetPropertyChangedSignal("Name") == Folder:GetPropertyChangedSignal("Name")))
print("property-signal-type " .. typeof(Folder:GetPropertyChangedSignal("Name")))
