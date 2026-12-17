-- What the reference leaves open for Model, MeshPart, PartOperation, the mesh classes, Decal, Texture and
-- SurfaceAppearance, for a Studio recording: defaults the pages do not state, whether a game script may read and write
-- Model.LevelOfDetail, ScaleTo's outcome for a zero or negative factor, an empty model's extents, a fresh model's
-- WorldPivot, a non-descendant PrimaryPart a few frames later, how empty content IDs and Content.none convert, the error
-- texts of refused writes, PartOperation.RenderFidelity set to Performance, out-of-range Decal emissive values and a
-- zero Texture tile size
-- members: Model.LevelOfDetail, Model:ScaleTo, Model:GetExtentsSize, Model.WorldPivot, Model.PrimaryPart
-- members: MeshPart.MeshId, MeshPart.TextureID, MeshPart.TextureContent, PartOperation.RenderFidelity, PartOperation.TriangleCount
-- members: PartOperation:SubstituteGeometry, FileMesh.MeshId, FileMesh.MeshContent, FileMesh.TextureId, SpecialMesh.MeshType
-- members: DataModelMesh.Offset, DataModelMesh.Scale, DataModelMesh.VertexColor, FaceInstance.Face, Decal.Color3
-- members: Decal.Transparency, Decal.Rotation, Decal.UVOffset, Decal.UVScale, Decal.ZIndex, Decal.AutoLocalize
-- members: Decal.EmissiveStrength, Decal.EmissiveTint, Texture.OffsetStudsU, Texture.StudsPerTileU, Texture.StudsPerTileV
-- members: SurfaceAppearance.AlphaMode, SurfaceAppearance.Color, SurfaceAppearance.EmissiveStrength
-- members: SurfaceAppearance.EmissiveTint, SurfaceAppearance.ColorMapContent, SurfaceAppearance.EmissiveMaskContent
local function F(Value)
	local Text = string.format("%.5f", Value)
	return if Text == "-0.00000" then "0.00000" else Text
end
local function V(Vector)
	return F(Vector.X) .. " " .. F(Vector.Y) .. " " .. F(Vector.Z)
end
local function Write(Object, Property, Value)
	return P.try(function()
		(Object :: any)[Property] = Value
		return (Object :: any)[Property]
	end)
end
local function Src(Value)
	return Value.SourceType.Name .. " " .. tostring(Value.Uri)
end

-- Model
local Model = Instance.new("Model")
print("lod-read " .. P.try(function()
	return Model.LevelOfDetail
end))
print("lod-write " .. Write(Model, "LevelOfDetail", Enum.ModelLevelOfDetail.Disabled))
print("extents-empty " .. P.try(function()
	return V(Model:GetExtentsSize())
end))
print("bbox-empty " .. P.try(function()
	local Frame, Size = Model:GetBoundingBox()
	return V(Frame.Position) .. " / " .. V(Size)
end))
local Part = Instance.new("Part")
Part.Anchored = true
Part.Size = Vector3.new(2, 2, 2)
Part.CFrame = CFrame.new(10, 4, 0)
Part.Parent = Model
print("world-pivot-fresh " .. V(Model.WorldPivot.Position))
print("scale-to-zero " .. P.try(function()
	Model:ScaleTo(0)
	return Model:GetScale()
end))
print("scale-to-negative " .. P.try(function()
	Model:ScaleTo(-2)
	return Model:GetScale()
end))
print("scale-to-nan " .. P.try(function()
	Model:ScaleTo(0 / 0)
	return Model:GetScale()
end))
Model.Parent = workspace
local Outside = Instance.new("Part")
Outside.Anchored = true
Outside.Parent = workspace
Model.PrimaryPart = Outside
local FrameCount, FrameConnection = P.frames()
while FrameCount() < 5 do
	task.wait()
end
FrameConnection:Disconnect()
print("primary-outside-later " .. tostring(Model.PrimaryPart))
print("primary-folder " .. Write(Model, "PrimaryPart", Instance.new("Folder")))
Model:Destroy()
Outside:Destroy()

-- MeshPart
local Mesh = Instance.new("MeshPart")
print("mesh-id-default " .. string.format("%q", Mesh.MeshId))
print("mesh-content-default " .. Src(Mesh.MeshContent))
print("mesh-texture-default " .. string.format("%q", Mesh.TextureID) .. " " .. Src(Mesh.TextureContent))
print("mesh-double-sided-default " .. tostring(Mesh.DoubleSided))
print("mesh-id-write " .. Write(Mesh, "MeshId", "rbxassetid://1"))
print("mesh-content-write " .. Write(Mesh, "MeshContent", Content.none))
Mesh.TextureID = "rbxassetid://5"
Mesh.TextureID = ""
print("mesh-texture-id-empty " .. Src(Mesh.TextureContent))
Mesh.TextureID = "rbxassetid://5"
Mesh.TextureContent = Content.none
print("mesh-texture-content-none " .. string.format("%q", Mesh.TextureID))

-- PartOperation
local Union = Instance.new("UnionOperation")
print("union-performance " .. Write(Union, "RenderFidelity", Enum.RenderFidelity.Performance))
print("union-triangle-count " .. P.num(Union.TriangleCount))
print("union-triangle-write " .. Write(Union, "TriangleCount", 12))
print("union-smoothing-default " .. P.num(Union.SmoothingAngle))
print("union-use-part-color-default " .. tostring(Union.UsePartColor))
print("substitute-part " .. P.try(function()
	Union:SubstituteGeometry(Instance.new("Part"))
end))
print("substitute-empty-union " .. P.try(function()
	Union:SubstituteGeometry(Instance.new("UnionOperation"))
end))

-- mesh classes
local Special = Instance.new("SpecialMesh")
print("special-mesh-type-default " .. Special.MeshType.Name)
print("special-defaults " .. V(Special.Offset) .. " / " .. V(Special.Scale) .. " / " .. V(Special.VertexColor))
local File = Instance.new("FileMesh")
File.MeshId = "rbxassetid://5"
File.MeshId = ""
print("file-mesh-id-empty " .. Src(File.MeshContent))
File.MeshId = "rbxassetid://5"
File.MeshContent = Content.none
print("file-mesh-content-none " .. string.format("%q", File.MeshId))
File.TextureId = ""
print("file-texture-id-empty " .. Src(File.TextureContent))

-- Decal and Texture
local Decal = Instance.new("Decal")
print("decal-defaults " .. Decal.Face.Name .. " " .. P.num(Decal.Transparency) .. " " .. P.num(Decal.Rotation) .. " " .. P.num(Decal.ZIndex) .. " " .. tostring(Decal.AutoLocalize))
print("decal-color-default " .. P.nums(Decal.Color3.R, Decal.Color3.G, Decal.Color3.B))
print("decal-uv-default " .. P.nums(Decal.UVOffset.X, Decal.UVOffset.Y, Decal.UVScale.X, Decal.UVScale.Y))
print("decal-emissive-negative " .. Write(Decal, "EmissiveStrength", -3))
print("decal-emissive-tint-out-of-range " .. P.try(function()
	Decal.EmissiveTint = Color3.new(2, -1, 0.5)
	return P.nums(Decal.EmissiveTint.R, Decal.EmissiveTint.G, Decal.EmissiveTint.B)
end))
print("decal-transparency-out-of-range " .. Write(Decal, "Transparency", 1.5))
local Texture = Instance.new("Texture")
print("texture-defaults " .. P.nums(Texture.OffsetStudsU, Texture.OffsetStudsV, Texture.StudsPerTileU, Texture.StudsPerTileV))
print("texture-studs-zero " .. Write(Texture, "StudsPerTileU", 0))
print("texture-studs-negative " .. Write(Texture, "StudsPerTileV", -2))

-- SurfaceAppearance
local Surface = Instance.new("SurfaceAppearance")
print("surface-defaults " .. Surface.AlphaMode.Name .. " " .. P.nums(Surface.Color.R, Surface.Color.G, Surface.Color.B) .. " " .. P.num(Surface.EmissiveStrength))
print("surface-emissive-tint-default " .. P.nums(Surface.EmissiveTint.R, Surface.EmissiveTint.G, Surface.EmissiveTint.B))
print("surface-emissive-mask-default " .. Src(Surface.EmissiveMaskContent))
print("surface-color-map-write " .. Write(Surface, "ColorMapContent", Content.fromUri("rbxassetid://1")))
