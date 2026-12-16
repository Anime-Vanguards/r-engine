-- What Spherecast, Blockcast and Shapecast return on a hit and a miss against one anchored axis-aligned box
-- (https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Spherecast, #Blockcast, #Shapecast): the hit's
-- Instance, the Distance the shape travels, the sphere's contact Position and the face Normal; a cast too short to reach;
-- a cast that starts inside the box, which the docs say is not detected; Shapecast leaving out the cast part and taking a
-- CFrame and size override. The numbers are chosen so distances are exact in floats. The scene is 256 studs out.
local Root = Instance.new("Folder")
Root.Name = "DocsQueryShapecastHit"
Root.Parent = workspace
local Box = Instance.new("Part")
Box.Name = "Box"
Box.Anchored = true
Box.Size = Vector3.new(8, 2, 8)
Box.Position = Vector3.new(256, 31, 256) -- top face at y = 32
Box.Material = Enum.Material.Slate
Box.Parent = Root
local Caster = Instance.new("Part")
Caster.Name = "Caster"
Caster.Anchored = true
Caster.Shape = Enum.PartType.Ball
Caster.Size = Vector3.new(4, 4, 4) -- radius 2
Caster.Position = Vector3.new(256, 64, 256)
Caster.Parent = Root
local function Name(Result)
	return if Result then Result.Instance.Name else "nil"
end
local Down = Vector3.new(0, -64, 0)

local Sphere = workspace:Spherecast(Vector3.new(256, 64, 256), 2, Down)
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Spherecast: "returns the first collision with a BasePart or Terrain cell"
print("sphere instance", Name(Sphere))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Spherecast: "The Distance property represents the distance the shape has to travel to find a hit"
print("sphere distance", P.f32(Sphere.Distance))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Spherecast: "the Position property represents the intersection point that causes the hit"
print("sphere position", P.f32s(Sphere.Position.X, Sphere.Position.Y, Sphere.Position.Z))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Normal: "The normal vector of the intersected face."
print("sphere normal is +Y", Sphere.Normal == Vector3.new(0, 1, 0))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Material: "For normal parts this is the BasePart.Material"
print("sphere material", Sphere.Material.Name)
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Spherecast: "Contains the result of the shapecast operation, or nil if no eligible BasePart or Terrain cell was hit."
print("sphere short", Name(workspace:Spherecast(Vector3.new(256, 64, 256), 2, Vector3.new(0, -16, 0))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Spherecast: "this method does not detect BaseParts that initially intersect the shape"
print("sphere from inside", Name(workspace:Spherecast(Vector3.new(256, 31, 256), 0.5, Vector3.new(0, -8, 0))))

local Block = workspace:Blockcast(CFrame.new(256, 64, 256), Vector3.new(2, 2, 2), Down)
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Blockcast: "returns the first collision with a BasePart or Terrain cell"
print("block instance", Name(Block))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Blockcast: "The Distance property represents the distance the shape has to travel to find a hit"
print("block distance", P.f32(Block.Distance))
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/RaycastResult#Normal: "The normal vector of the intersected face."
print("block normal is +Y", Block.Normal == Vector3.new(0, 1, 0))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Blockcast: "Contains the result of the shapecast operation, or nil if no eligible BasePart or Terrain cell was hit."
print("block short", Name(workspace:Blockcast(CFrame.new(256, 64, 256), Vector3.new(2, 2, 2), Vector3.new(0, -16, 0))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Blockcast: "this method does not detect BaseParts that initially intersect the shape"
print("block from inside", Name(workspace:Blockcast(CFrame.new(256, 31, 256), Vector3.new(1, 1, 1), Vector3.new(0, -8, 0))))

local Shape = workspace:Shapecast(Caster, Down)
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Shapecast: "The part being cast is always excluded from the results."
print("shape instance", Name(Shape))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Shapecast: "The Distance property represents the distance the shape has to travel to find a hit"
print("shape distance", P.f32(Shape.Distance))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Shapecast: "the Position property represents the intersection point that causes the hit"
print("shape position", P.f32s(Shape.Position.X, Shape.Position.Y, Shape.Position.Z))
local FromOverride = workspace:Shapecast(Caster, Down, nil, CFrame.new(256, 48, 256))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Shapecast: "The CFrame from which the shape begins the cast. If not provided, the part's own CFrame is used."
print("shape cframeOverride distance", P.f32(FromOverride.Distance))
local SizeOverride = workspace:Shapecast(Caster, Down, nil, nil, Vector3.new(8, 8, 8))
-- docs: https://create.roblox.com/docs/reference/engine/classes/WorldRoot#Shapecast: "The size of the cast shape. If not provided, the part's own Size is used."
print("shape sizeOverride distance", P.f32(SizeOverride.Distance))
Root:Destroy()
