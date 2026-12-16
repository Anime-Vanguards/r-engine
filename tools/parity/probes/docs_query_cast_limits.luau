-- The documented size limits of the shape casts and the inputs they throw on
-- (https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Blockcast, #Spherecast, #Shapecast,
-- https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#Margin): a block at the 512 stud maximum and past
-- it, a sphere at the 256 stud maximum radius and past it, a Margin that takes an otherwise valid cast past the maximum, and
-- Shapecast given no part or Terrain. Printed as pcall's status only. Casts run 256 studs out, where nothing is.
local function Status(Function)
	return if pcall(Function) then "ok" else "error"
end
local Origin = CFrame.new(256, 64, 256)
local Down = Vector3.new(0, -8, 0)

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Blockcast: "The size of the cast block shape in studs. The maximum size is 512 studs."
print("blockcast size 512", Status(function()
	workspace:Blockcast(Origin, Vector3.new(512, 1, 1), Down)
end))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Blockcast: "This method throws an error if it is passed invalid CFrame, size, or direction inputs."
print("blockcast size 600", Status(function()
	workspace:Blockcast(Origin, Vector3.new(600, 1, 1), Down)
end))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Spherecast: "The radius of the cast spherical shape in studs. The maximum radius is 256 studs."
print("spherecast radius 256", Status(function()
	workspace:Spherecast(Origin.Position, 256, Down)
end))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Spherecast: "This method throws an error if it is passed invalid radius or direction inputs."
print("spherecast radius 300", Status(function()
	workspace:Spherecast(Origin.Position, 300, Down)
end))

local Wide = RaycastParams.new()
Wide.Margin = 20
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastParams#Margin: "The expanded shape is what the maximum-size limit is checked against, so a large Margin can make an otherwise valid cast throw."
print("blockcast size 500 margin 0", Status(function()
	workspace:Blockcast(Origin, Vector3.new(500, 1, 1), Down)
end))
print("blockcast size 500 margin 20", Status(function()
	workspace:Blockcast(Origin, Vector3.new(500, 1, 1), Down, Wide)
end))
print("spherecast radius 250 margin 0", Status(function()
	workspace:Spherecast(Origin.Position, 250, Down)
end))
print("spherecast radius 250 margin 20", Status(function()
	workspace:Spherecast(Origin.Position, 250, Down, Wide)
end))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Shapecast: "This method throws an error if it is passed a non-existent part, an invalid direction, or a part with Terrain geometry."
print("shapecast nil part", Status(function()
	workspace:Shapecast(nil, Down)
end))
print("shapecast Terrain", Status(function()
	workspace:Shapecast(workspace.Terrain, Down)
end))
