-- Clone, Archivable, Destroy and ClearAllChildren as Roblox's reference states them (expected/docs_instance_clone.txt names
-- the page): Clone copies the instance and its Archivable descendants with Parent nil, returns nil for a non-Archivable
-- instance, and points copied references at copies when the target was cloned too; Destroy sets Parent to nil for the
-- instance and its descendants, locks Parent and disconnects connections; ClearAllChildren (the page's example)
-- members: Instance:Clone, Instance.Archivable, Instance:Destroy, Instance:ClearAllChildren
local function Make(ClassName, Name, Parent)
	local Object = Instance.new(ClassName)
	Object.Name = Name
	Object.Archivable = true
	Object.Parent = Parent
	return Object
end
local function SortedNames(List)
	local Names = {}
	for _, Object in List do
		table.insert(Names, Object.Name)
	end
	table.sort(Names)
	return table.concat(Names, ",")
end

-- Archivable is a boolean property
local Flag = Instance.new("Folder")
Flag.Archivable = false
print("archivable-false " .. typeof(Flag.Archivable) .. " " .. tostring(Flag.Archivable))
Flag.Archivable = true
print("archivable-true " .. tostring(Flag.Archivable))

-- Holder
--   Src
--     Num (IntValue 5)
--       Deep
--     Hidden (Archivable false)
--       UnderHidden
--     RefIn (ObjectValue -> Num)
--     RefOut (ObjectValue -> Outside)
local Holder = Make("Folder", "Holder", nil)
local Outside = Make("Folder", "Outside", Holder)
local Src = Make("Folder", "Src", Holder)
local Num = Make("IntValue", "Num", Src)
Num.Value = 5
Make("Folder", "Deep", Num)
local Hidden = Make("Folder", "Hidden", Src)
Make("Folder", "UnderHidden", Hidden)
Hidden.Archivable = false
local RefIn = Make("ObjectValue", "RefIn", Src)
RefIn.Value = Num
local RefOut = Make("ObjectValue", "RefOut", Src)
RefOut.Value = Outside

local Copy = Src:Clone()
-- "The copy of the root instance is returned by this method and its Parent is set to nil"
print("clone-parent-nil " .. tostring(Copy.Parent == nil))
print("clone-new-object " .. tostring(Copy ~= Src))
print("clone-class-name " .. Copy.ClassName .. " " .. Copy.Name)
-- "a copy of an instance and all of its descendants, ignoring all instances that are not Archivable"
print("clone-children " .. SortedNames(Copy:GetChildren()))
print("clone-descendants " .. #Copy:GetDescendants() .. " " .. SortedNames(Copy:GetDescendants()))
local CopyNum = Copy:FindFirstChild("Num")
print("clone-property " .. P.num(CopyNum.Value))
print("clone-descendant-new " .. tostring(CopyNum ~= Num))
-- "If a reference property refers to an instance that was also cloned, the copy will refer to the copy"
local CopyRefIn = Copy:FindFirstChild("RefIn")
print("clone-reference-cloned " .. tostring(CopyRefIn.Value == CopyNum) .. " " .. tostring(CopyRefIn.Value ~= Num))
-- "If a reference property refers to an instance that was not cloned, the same value is maintained in the copy"
print("clone-reference-outside " .. tostring(Copy:FindFirstChild("RefOut").Value == Outside))
-- the original is untouched
print("clone-original " .. #Src:GetChildren() .. " " .. tostring(Src.Parent == Holder) .. " " .. tostring(RefIn.Value == Num))
-- "if the instance itself has Archivable set to false, this method will return nil"
print("clone-not-archivable " .. tostring(Hidden:Clone()))
-- Destroy: the page's example still reads the name afterwards
local Part = Instance.new("Part")
Part.Name = "Hello, world"
Part:Destroy()
print("destroy-name " .. Part.Name)
-- "Sets the Parent property to nil, locks the Parent property, disconnects all connections, and calls Destroy() on all children"
P.sync()
local Target = Make("Folder", "Target", Holder)
local TargetChild = Make("Folder", "TargetChild", Target)
local Fires = 0
local Connection = Target.Changed:Connect(function()
	Fires += 1
end)
Target:Destroy()
print("destroy-parent-nil " .. tostring(Target.Parent == nil))
print("destroy-removed-from-parent " .. tostring(Holder:FindFirstChild("Target") == nil))
-- "Calling Destroy() will set the Parent of an Instance and all of its descendants to nil"
print("destroy-descendant-parent-nil " .. tostring(TargetChild.Parent == nil))
-- "An error is raised when setting the Parent of a destroyed object"
print("destroy-parent-locked-ok " .. tostring((pcall(function()
	Target.Parent = Holder
end))))
print("destroy-descendant-locked-ok " .. tostring((pcall(function()
	TargetChild.Parent = Holder
end))))
print("destroy-still-unparented " .. tostring(Target.Parent == nil))
-- (whether the Parent change Destroy itself made reaches the handler is not stated: count only what follows)
P.sync()
Fires = 0
Target.Name = "Renamed"
P.sync()
print("destroy-disconnected " .. tostring(Connection.Connected) .. " " .. Fires)

-- ClearAllChildren: the page's example, three Sparkles each holding a Sparkles: "Children: 3", then "Children: 0"
local Sparkling = Instance.new("Part")
local Inner
for _ = 1, 3 do
	local Sparkles = Instance.new("Sparkles")
	Sparkles.Parent = Sparkling
	local Child = Instance.new("Sparkles")
	Child.Parent = Sparkles
	Inner = Child
end
print("clear-before " .. #Sparkling:GetChildren() .. " " .. #Sparkling:GetDescendants())
Sparkling:ClearAllChildren()
print("clear-after " .. #Sparkling:GetChildren() .. " " .. #Sparkling:GetDescendants())
-- "destroys all of an instance's children and descendants": a destroyed descendant's Parent is locked
print("clear-descendant-locked-ok " .. tostring((pcall(function()
	Inner.Parent = Sparkling
end))))
-- the instance itself is not destroyed
print("clear-self-usable-ok " .. tostring((pcall(function()
	Instance.new("Folder").Parent = Sparkling
end))) .. " " .. #Sparkling:GetChildren())
