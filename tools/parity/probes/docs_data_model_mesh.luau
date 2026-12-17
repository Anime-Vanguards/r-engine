-- DataModelMesh as Roblox's reference states it (expected/docs_data_model_mesh.txt names the pages): an abstract class
-- that cannot be created, from which FileMesh, SpecialMesh, BlockMesh and CylinderMesh descend (BlockMesh and
-- CylinderMesh through BevelMesh); Offset, Scale and VertexColor are Vector3s read back as set on each
-- not counted (only type, existence, no-error or a read-back): DataModelMesh.Offset, DataModelMesh.Scale, DataModelMesh.VertexColor
local function Show(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end

-- tagged NotCreatable: "an abstract class from which mesh classes descend"
print("new-fails " .. tostring(not pcall(Instance.new, "DataModelMesh")))
local Block = Instance.new("BlockMesh")
print("block-isa " .. tostring(Block:IsA("BevelMesh")) .. " " .. tostring(Block:IsA("DataModelMesh")))
local Cylinder = Instance.new("CylinderMesh")
print("cylinder-isa " .. tostring(Cylinder:IsA("BevelMesh")) .. " " .. tostring(Cylinder:IsA("DataModelMesh")))
-- "Note the MeshPart and CharacterMesh classes do not descend from DataModelMesh"
print("mesh-part-not " .. tostring(Instance.new("MeshPart"):IsA("DataModelMesh")))

-- "an offset of 0, 5, 0 will cause the mesh to be displayed 5 studs above the position of the BasePart"; Scale is
-- relative to the mesh's original dimensions; VertexColor "is a Vector3 rather than a Color3"
for _, Mesh in { Instance.new("SpecialMesh"), Instance.new("FileMesh"), Block, Cylinder } do
	local Name = Mesh.ClassName
	print("types " .. Name .. " " .. typeof(Mesh.Offset) .. " " .. typeof(Mesh.Scale) .. " " .. typeof(Mesh.VertexColor))
	Mesh.Offset = Vector3.new(0, 5, 0)
	print("offset " .. Name .. " " .. Show(Mesh.Offset))
	Mesh.Scale = Vector3.new(2, 0.5, 4)
	print("scale " .. Name .. " " .. Show(Mesh.Scale))
	Mesh.VertexColor = Vector3.new(0.5, 0.25, 1)
	print("vertex-color " .. Name .. " " .. Show(Mesh.VertexColor))
end
