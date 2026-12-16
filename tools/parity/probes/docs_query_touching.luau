-- WorldRoot:ArePartsTouchingOthers (https://create.roblox.com/docs/reference/engine/classes/WorldRoot#ArePartsTouchingOthers):
-- false for an empty list, true when a listed part overlaps a part not in the list, false when the only overlap is between
-- listed parts or a part is clear of everything, and an overlap smaller than overlapIgnored not counted. Anchored blocks;
-- the scene is 256 studs out.
local Root = Instance.new("Folder")
Root.Name = "DocsQueryTouching"
Root.Parent = workspace
local function Block(Name, Position)
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Anchored = true
	Made.Size = Vector3.new(4, 4, 4)
	Made.Position = Position
	Made.Parent = Root
	return Made
end
-- A and B overlap by 1 stud along X; Alone is clear of both
local A = Block("A", Vector3.new(256, 32, 256))
local B = Block("B", Vector3.new(259, 32, 256))
local Alone = Block("Alone", Vector3.new(256, 32, 320))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#ArePartsTouchingOthers: "If no parts are provided, false is returned."
print("empty list", workspace:ArePartsTouchingOthers({}))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#ArePartsTouchingOthers: "True if and only if any of the parts in partList are touching any other parts (parts not in the partList)."
print("{A}", workspace:ArePartsTouchingOthers({ A }))
print("{B}", workspace:ArePartsTouchingOthers({ B }))
print("{A, B}", workspace:ArePartsTouchingOthers({ A, B }))
print("{Alone}", workspace:ArePartsTouchingOthers({ Alone }))
print("{A, Alone}", workspace:ArePartsTouchingOthers({ A, Alone }))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#ArePartsTouchingOthers: "The part overlap threshold in studs that is ignored before parts are considered to be touching."
print("{A} overlapIgnored 0.5", workspace:ArePartsTouchingOthers({ A }, 0.5))
print("{A} overlapIgnored 2", workspace:ArePartsTouchingOthers({ A }, 2))
Root:Destroy()
