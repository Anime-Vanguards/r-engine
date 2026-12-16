-- Debris:AddItem as Roblox's reference states it (expected/docs_debris.txt names the page): it does not yield, the item is
-- destroyed once its lifetime has elapsed (Parent nil), the lifetime defaults to 10 seconds (so an item is still there a
-- moment later), and past the hardcoded maximum of 1,000 items the oldest is destroyed at once to make room
-- members: Debris:AddItem
local Debris = game:GetService("Debris")
P.sync()
local function Item(Name)
	local Part = Instance.new("Folder")
	Part.Name = Name
	Part.Parent = workspace
	return Part
end

-- "it does not yield the current thread"
local Frames, Counter = P.frames()
local Short = Item("Short")
local Child = Instance.new("Folder")
Child.Parent = Short
Debris:AddItem(Short, 0.2)
print("no-yield " .. P.num(Frames()) .. " " .. tostring(Short.Parent == workspace))
Counter:Disconnect()
-- the default lifetime is 10 seconds
local Default = Item("Default")
Debris:AddItem(Default)
task.wait(0.6)
-- "After the lifetime argument has elapsed, the object is destroyed in the same manner as Instance:Destroy()"
print("short-destroyed " .. tostring(Short.Parent == nil) .. " child " .. tostring(Child.Parent == nil))
print("default-kept " .. tostring(Default.Parent == workspace))

-- "if more than 1,000 items are added, the oldest debris will be destroyed instantly to make room for new debris"
-- (Default is the oldest of the 1,000 below plus it)
local Items = {}
for Index = 1, 999 do
	local Each = Instance.new("Folder")
	Each.Parent = workspace
	Debris:AddItem(Each, 60)
	table.insert(Items, Each)
end
print("at-limit " .. tostring(Default.Parent == workspace) .. " " .. tostring(Items[1].Parent == workspace))
local Extra = Instance.new("Folder")
Extra.Parent = workspace
Debris:AddItem(Extra, 60)
print("over-limit " .. tostring(Default.Parent == nil) .. " " .. tostring(Items[1].Parent == workspace) .. " " .. tostring(Extra.Parent == workspace))
for _, Each in Items do
	Each:Destroy()
end
Extra:Destroy()
