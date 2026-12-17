-- PathfindingLink as Roblox's reference states it (expected/docs_pathfinding_link.txt names the page): IsBidirectional's
-- default of true, the two Attachment references and the Label string reading back as written, and an Attachment
-- property refusing an instance of another class
-- members: PathfindingLink.IsBidirectional
-- not counted (only type, existence, no-error or a read-back): PathfindingLink.Attachment0, PathfindingLink.Attachment1, PathfindingLink.Label
local Link = Instance.new("PathfindingLink")
-- "The default value is true."
print("bidirectional-default " .. tostring(Link.IsBidirectional))
Link.IsBidirectional = false
print("bidirectional-false " .. tostring(Link.IsBidirectional))
Link.IsBidirectional = true
print("bidirectional-true " .. tostring(Link.IsBidirectional))

local Part = Instance.new("Part")
local From = Instance.new("Attachment")
From.Parent = Part
local To = Instance.new("Attachment")
To.Parent = Part
Link.Attachment0 = From
Link.Attachment1 = To
print("attachments " .. tostring(Link.Attachment0 == From) .. " " .. tostring(Link.Attachment1 == To))
Link.Attachment0 = nil
print("attachment0-nil " .. tostring(Link.Attachment0))
-- type: Attachment
print("attachment1-wrong-class " .. tostring((pcall(function()
	Link.Attachment1 = Instance.new("Folder")
end))) .. " " .. tostring(Link.Attachment1 == To))

print("label-type " .. typeof(Link.Label))
Link.Label = "Boat"
print("label " .. Link.Label)
