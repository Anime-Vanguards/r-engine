-- What a SpecialMesh's MeshType becomes beside its asset ids: a write of MeshId, MeshContent, TextureId or TextureContent, one that
-- changes nothing, one that empties the id, a MeshType written after the id, the events beside a write and a copy's MeshType
-- (recorded through Studio's own play test client, by hand)
-- members: SpecialMesh.MeshType, FileMesh.MeshId, FileMesh.TextureId, FileMesh.MeshContent, FileMesh.TextureContent
local Id = "rbxassetid://1"
local function After(Name, Before, Write)
	local Mesh = Instance.new("SpecialMesh")
	Before(Mesh)
	task.wait()
	local Heard = {}
	Mesh.Changed:Connect(function(Property)
		table.insert(Heard, Property)
	end)
	for _, Property in { "MeshType", "MeshId", "MeshContent", "TextureId", "TextureContent" } do
		Mesh:GetPropertyChangedSignal(Property):Connect(function()
			table.insert(Heard, "signal-" .. Property)
		end)
	end
	Write(Mesh)
	local Now = Mesh.MeshType.Name
	task.wait()
	task.wait()
	print(Name, Now, table.concat(Heard, " "))
end
local function Fresh() end
local function Shaped(Property, Shape)
	return function(Mesh)
		Mesh[Property] = Id
		Mesh.MeshType = Shape
	end
end
local function Writes(Property, Value)
	return function(Mesh)
		Mesh[Property] = Value
	end
end
After("mesh-id", Fresh, Writes("MeshId", Id))
After("mesh-content", Fresh, Writes("MeshContent", Content.fromUri(Id)))
After("texture-id", Fresh, Writes("TextureId", Id))
After("texture-content", Fresh, Writes("TextureContent", Content.fromUri(Id)))
After("mesh-id-empty-already", Fresh, Writes("MeshId", ""))
After("brick-texture-id", Writes("MeshType", Enum.MeshType.Brick), Writes("TextureId", Id))
After("file-mesh-mesh-id", Writes("MeshType", Enum.MeshType.FileMesh), Writes("MeshId", Id))
After("mesh-id-then-shape", Fresh, Shaped("MeshId", Enum.MeshType.Sphere))
After("same-mesh-id", Shaped("MeshId", Enum.MeshType.Sphere), Writes("MeshId", Id))
After("same-texture-id", Shaped("TextureId", Enum.MeshType.Brick), Writes("TextureId", Id))
After("mesh-id-emptied", Shaped("MeshId", Enum.MeshType.Sphere), Writes("MeshId", ""))
After("texture-id-emptied", Shaped("TextureId", Enum.MeshType.Torso), Writes("TextureId", ""))
After("vertex-color", Fresh, Writes("VertexColor", Vector3.new(1, 0, 0)))
for _, Shape in { Enum.MeshType.Sphere, Enum.MeshType.Head } do
	for _, Property in { "MeshId", "TextureId" } do
		local Mesh = Instance.new("SpecialMesh")
		Shaped(Property, Shape)(Mesh)
		print("copy", Shape.Name, Property, Mesh:Clone().MeshType.Name, Instance.fromExisting(Mesh).MeshType.Name)
	end
	local Plain = Instance.new("SpecialMesh")
	Plain.MeshType = Shape
	print("copy", Shape.Name, "none", Plain:Clone().MeshType.Name, Instance.fromExisting(Plain).MeshType.Name)
end
