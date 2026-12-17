-- FileMesh and SpecialMesh as Roblox's reference states them (expected/docs_file_mesh.txt names the pages): a FileMesh
-- is a creatable DataModelMesh; MeshId writes through to MeshContent and reads from it, and TextureId to TextureContent,
-- on a FileMesh and on a SpecialMesh (which inherits them and may change MeshId at runtime); SpecialMesh.MeshType takes
-- each of the documented mesh types
-- members: FileMesh.MeshId, FileMesh.MeshContent, FileMesh.TextureId, FileMesh.TextureContent
-- not counted (only type, existence, no-error or a read-back): SpecialMesh.MeshType
local function Describe(Value)
	return Value.SourceType.Name .. " " .. tostring(Value.Uri)
end

-- "Although it is not an abstract class, and can be used by developers"
local File = Instance.new("FileMesh")
print("file-classname " .. File.ClassName .. " " .. tostring(File:IsA("DataModelMesh")))
local Special = Instance.new("SpecialMesh")
-- "all FileMesh properties are inherited by the SpecialMesh object"
print("special-isa " .. tostring(Special:IsA("FileMesh")) .. " " .. tostring(Special:IsA("DataModelMesh")))

for _, Mesh in { File, Special } do
	local Name = Mesh.ClassName
	print("types " .. Name .. " " .. type(Mesh.MeshId) .. " " .. typeof(Mesh.MeshContent) .. " " .. type(Mesh.TextureId) .. " " .. typeof(Mesh.TextureContent))
	-- "Setting MeshId writes through to this property, and reading MeshId derives its value from this property"
	Mesh.MeshId = "rbxassetid://111"
	print("mesh-id " .. Name .. " " .. Mesh.MeshId .. " " .. Describe(Mesh.MeshContent))
	Mesh.MeshContent = Content.fromUri("rbxassetid://222")
	print("mesh-content " .. Name .. " " .. Describe(Mesh.MeshContent) .. " " .. Mesh.MeshId)
	-- "When MeshContent is set to Content.none, no mesh is displayed"
	Mesh.MeshContent = Content.none
	print("mesh-content-none " .. Name .. " " .. Mesh.MeshContent.SourceType.Name)
	-- the same for TextureId and TextureContent
	Mesh.TextureId = "rbxassetid://333"
	print("texture-id " .. Name .. " " .. Mesh.TextureId .. " " .. Describe(Mesh.TextureContent))
	Mesh.TextureContent = Content.fromUri("rbxassetid://444")
	print("texture-content " .. Name .. " " .. Describe(Mesh.TextureContent) .. " " .. Mesh.TextureId)
	Mesh.TextureContent = Content.none
	print("texture-content-none " .. Name .. " " .. Mesh.TextureContent.SourceType.Name)
end

-- "A number of options are available": Brick, Cylinder, FileMesh, Head, Sphere, Wedge, Torso
print("mesh-type-type " .. typeof(Special.MeshType) .. " " .. tostring(Special.MeshType.EnumType == Enum.MeshType))
for _, Kind in { "Brick", "Cylinder", "FileMesh", "Head", "Sphere", "Wedge", "Torso" } do
	Special.MeshType = Enum.MeshType[Kind]
	print("mesh-type " .. Kind .. " " .. Special.MeshType.Name)
end
