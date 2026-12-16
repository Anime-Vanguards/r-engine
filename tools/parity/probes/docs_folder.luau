-- Folder as Roblox's reference states it (expected/docs_folder.txt names the pages): a creatable container that inherits
-- only from Instance, and folders "can also be parented to each other"
-- members: Instance.new
local Outer = Instance.new("Folder")
print("classname " .. Outer.ClassName)
print("isa-instance " .. tostring(Outer:IsA("Instance")))
print("isa-model " .. tostring(Outer:IsA("Model")))
print("isa-configuration " .. tostring(Outer:IsA("Configuration")))
-- folders parented to each other, three deep
local Middle = Instance.new("Folder", Outer)
local Inner = Instance.new("Folder", Middle)
local Item = Instance.new("IntValue", Inner)
print("nested " .. tostring(Inner.Parent == Middle) .. " " .. tostring(Middle.Parent == Outer))
print("nested-descendants " .. #Outer:GetDescendants() .. " " .. tostring(Item:IsDescendantOf(Outer)))
