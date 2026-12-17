-- MeshPart as Roblox's reference states it (expected/docs_mesh_part.txt names the pages), on a MeshPart with no mesh:
-- a BasePart whose RenderFidelity defaults to Automatic and takes Enum.RenderFidelity's values, DoubleSided a boolean,
-- MeshId and MeshContent refusing a script's write, TextureID and TextureContent reading and writing the same texture,
-- and ApplyMesh copying TextureContent and RenderFidelity from another MeshPart and throwing for anything else
-- members: MeshPart.RenderFidelity, MeshPart.MeshId, MeshPart.MeshContent, MeshPart.TextureID
-- members: MeshPart.TextureContent, MeshPart:ApplyMesh
-- not counted (only type, existence, no-error or a read-back): MeshPart.DoubleSided
-- a write a probe line reads back; a refused write leaves the old value, so only that line differs
local function Set(Object, Property, Value)
	pcall(function()
		(Object :: any)[Property] = Value
	end)
end
local Mesh = Instance.new("MeshPart")
print("classname " .. Mesh.ClassName)
-- "a form of BasePart"; it inherits TriangleMeshPart
print("isa " .. tostring(Mesh:IsA("BasePart")) .. " " .. tostring(Mesh:IsA("TriangleMeshPart")))

-- "The default value is Enum.RenderFidelity.Automatic"; "It can be set to the possible values of the
-- Enum.RenderFidelity enum"
print("render-fidelity-default " .. Mesh.RenderFidelity.Name)
for _, Fidelity in { Enum.RenderFidelity.Precise, Enum.RenderFidelity.Performance, Enum.RenderFidelity.Automatic } do
	Set(Mesh, "RenderFidelity", Fidelity)
	print("render-fidelity " .. Fidelity.Name .. " " .. Mesh.RenderFidelity.Name)
end

print("double-sided-type " .. type(Mesh.DoubleSided))
Set(Mesh, "DoubleSided", true)
print("double-sided-set " .. tostring(Mesh.DoubleSided))
Set(Mesh, "DoubleSided", false)
print("double-sided-reset " .. tostring(Mesh.DoubleSided))

-- "this property cannot be changed directly by scripts" (MeshContent and MeshId)
print("mesh-id-type " .. type(Mesh.MeshId))
print("mesh-content-type " .. typeof(Mesh.MeshContent))
print("mesh-id-write-fails " .. tostring(not pcall(function()
	Mesh.MeshId = "rbxassetid://1"
end)))
print("mesh-content-write-fails " .. tostring(not pcall(function()
	Mesh.MeshContent = Content.fromUri("rbxassetid://1")
end)))

-- TextureID "Reads and writes to TextureContent"; "the texture can" be changed at runtime
Set(Mesh, "TextureID", "rbxassetid://123")
print("texture-id " .. Mesh.TextureID)
print("texture-id-content " .. Mesh.TextureContent.SourceType.Name .. " " .. tostring(Mesh.TextureContent.Uri))
Set(Mesh, "TextureContent", Content.fromUri("rbxassetid://456"))
print("texture-content " .. Mesh.TextureContent.SourceType.Name .. " " .. tostring(Mesh.TextureContent.Uri))
print("texture-content-id " .. Mesh.TextureID)
-- "When this property is set to Content.none, no texture will be applied"
Set(Mesh, "TextureContent", Content.none)
print("texture-content-none " .. Mesh.TextureContent.SourceType.Name)

-- "Copies the following properties: MeshContent ..., TextureContent (implicitly updates TextureID), RenderFidelity ..."
local Source = Instance.new("MeshPart")
Set(Source, "TextureID", "rbxassetid://789")
Set(Source, "RenderFidelity", Enum.RenderFidelity.Precise)
local Target = Instance.new("MeshPart")
local Ok, Count = pcall(function()
	return select("#", Target:ApplyMesh(Source))
end)
print("apply-mesh " .. tostring(Ok) .. " " .. tostring(Count))
print("apply-mesh-texture " .. Target.TextureContent.SourceType.Name .. " " .. tostring(Target.TextureContent.Uri))
print("apply-mesh-texture-id " .. Target.TextureID)
print("apply-mesh-render-fidelity " .. Target.RenderFidelity.Name)
-- "The object must be a MeshPart, otherwise the call throws an error"
print("apply-mesh-part-fails " .. tostring(not pcall(function()
	Target:ApplyMesh(Instance.new("Part"))
end)))
print("apply-mesh-folder-fails " .. tostring(not pcall(function()
	Target:ApplyMesh(Instance.new("Folder"))
end)))
print("apply-mesh-nil-fails " .. tostring(not pcall(function()
	Target:ApplyMesh(nil)
end)))
