-- What WorldRoot:Raycast returns on a hit and a miss against one anchored axis-aligned box, printed only as far as the
-- documentation decides it (https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast,
-- https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult): the hit's Instance, Position, Normal, Distance
-- and Material, a ray too short to reach the box, a ray pointing away, and a long ray under the 15,000 stud maximum. The
-- numbers are chosen so the surface point and distance are exact in floats. The scene is 256 studs out.
local Root = Instance.new("Folder")
Root.Name = "DocsQueryRaycastHit"
Root.Parent = workspace
local Box = Instance.new("Part")
Box.Name = "Box"
Box.Anchored = true
Box.Size = Vector3.new(8, 2, 8)
Box.Position = Vector3.new(256, 31, 256)
Box.Material = Enum.Material.Neon
Box.Parent = Root
local Far = Instance.new("Part")
Far.Name = "Far"
Far.Anchored = true
Far.Size = Vector3.new(8, 8, 8)
Far.Position = Vector3.new(256, 31, 12256)
Far.Parent = Root
local function Name(Result)
	return if Result then Result.Instance.Name else "nil"
end

local Down = workspace:Raycast(Vector3.new(256, 64, 256), Vector3.new(0, -64, 0))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast: "If it finds an eligible BasePart or Terrain cell, a RaycastResult is returned"
print("down type", typeof(Down))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Instance: "The BasePart or Terrain cell that the ray intersected."
print("down instance", Name(Down))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Position: "The world space point at which the intersection occurred, usually a point directly on the surface"
print("down position", P.f32s(Down.Position.X, Down.Position.Y, Down.Position.Z))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Distance: "The distance between the ray origin and the intersection point."
print("down distance", P.f32(Down.Distance))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Normal: "The normal vector of the intersected face."
print("down normal is +Y", Down.Normal == Vector3.new(0, 1, 0))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Material: "For normal parts this is the BasePart.Material"
print("down material", Down.Material.Name)

local Side = workspace:Raycast(Vector3.new(220, 31, 256), Vector3.new(64, 0, 0))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Instance: "The BasePart or Terrain cell that the ray intersected."
print("side instance", Name(Side))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Position: "The world space point at which the intersection occurred, usually a point directly on the surface"
print("side position", P.f32s(Side.Position.X, Side.Position.Y, Side.Position.Z))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Distance: "The distance between the ray origin and the intersection point."
print("side distance", P.f32(Side.Distance))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Normal: "The normal vector of the intersected face."
print("side normal is -X", Side.Normal == Vector3.new(-1, 0, 0))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast: "objects/terrain further away than its length will not be tested"
print("short ray", Name(workspace:Raycast(Vector3.new(256, 64, 256), Vector3.new(0, -16, 0))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast: "Contains the results of a raycast operation, or nil if no eligible BasePart or Terrain cell was hit."
print("away ray", Name(workspace:Raycast(Vector3.new(256, 64, 256), Vector3.new(0, 64, 0))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Raycast: "The maximum length of the direction vector is 15,000 studs."
print("long ray", Name(workspace:Raycast(Vector3.new(256, 31, 268), Vector3.new(0, 0, 14000))))
Root:Destroy()
