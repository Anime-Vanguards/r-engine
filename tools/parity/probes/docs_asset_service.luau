-- AssetService's local creation methods as Roblox's reference states them (expected/docs_asset_service.txt names the
-- pages): CreateEditableMeshAsync from another EditableMesh (fixed-size by default, FixedSize = false on request, a
-- fixed-size mesh keeping its vertex count and refusing Clear but taking new positions), CreateMeshPartAsync's fidelity
-- defaults and options, CreateDecalAsync (an unparented Decal with the given map set and the others unset; no maps, asset
-- IDs, URIs and Content.none refused), CreateSurfaceAppearanceAsync's class, CreateDataModelContentAsync's Opaque content
-- that CreateEditableImageAsync and CreateEditableMeshAsync take back, and GetBundleDetailsAsync's cast error
-- members: AssetService:CreateEditableMeshAsync, AssetService:CreateMeshPartAsync, AssetService:CreateDecalAsync
-- members: AssetService:CreateDataModelContentAsync
-- members: AssetService:CreateEditableImageAsync, AssetService:GetBundleDetailsAsync
-- not counted (only type, existence, no-error or a read-back): AssetService:CreateSurfaceAppearanceAsync
local AssetService = game:GetService("AssetService")

local function check(Label, Call)
	local Ok, Result = pcall(Call)
	print(Label .. " " .. (if Ok then tostring(Result) else "error " .. P.err(Result)))
end
local function throws(Label, Call)
	print(Label .. " " .. tostring(not pcall(Call)))
end
-- a closed tetrahedron, faces wound outward
local function tetrahedron()
	local Mesh = AssetService:CreateEditableMesh()
	local A, B, C, D = Mesh:AddVertex(Vector3.new(0, 0, 0)), Mesh:AddVertex(Vector3.new(1, 0, 0)), Mesh:AddVertex(Vector3.new(0, 1, 0)), Mesh:AddVertex(Vector3.new(0, 0, 1))
	Mesh:AddTriangle(A, C, B)
	Mesh:AddTriangle(A, B, D)
	Mesh:AddTriangle(A, D, C)
	Mesh:AddTriangle(B, C, D)
	return Mesh
end
local function image()
	local Image = AssetService:CreateEditableImage({ Size = Vector2.new(2, 2) })
	local Bytes = buffer.create(16)
	for Index = 0, 15 do
		buffer.writeu8(Bytes, Index, Index * 16)
	end
	Image:WritePixelsBuffer(Vector2.zero, Vector2.new(2, 2), Bytes)
	return Image
end

-- CreateEditableMeshAsync: "created from an existing EditableMesh or mesh Content ID"; "By default, an EditableMesh created
-- from this method will be fixed size"; FixedSize "Default value is true ... Set to false if the ability to change the mesh
-- topology is required"
local Source = tetrahedron()
local Fixed
check("mesh-async-fixed", function()
	Fixed = AssetService:CreateEditableMeshAsync(Content.fromObject(Source))
	return tostring(Fixed.FixedSize) .. " " .. #Fixed:GetVertices() .. " vertices " .. #Fixed:GetFaces() .. " faces"
end)
check("mesh-async-not-fixed", function()
	local Mesh = AssetService:CreateEditableMeshAsync(Content.fromObject(Source), { FixedSize = false })
	local Line = tostring(Mesh.FixedSize) .. " " .. #Mesh:GetVertices() .. " vertices"
	Mesh:Destroy()
	return Line
end)
-- "you cannot change the number of vertices, faces, or attributes. Only the values of vertex attributes and positions can be
-- edited"; Clear "cannot be called on a fixed-size mesh ... Attempting to do so throws an error"
check("fixed-vertex-count", function()
	pcall(Fixed.AddVertex, Fixed, Vector3.new(5, 5, 5))
	return #Fixed:GetVertices()
end)
check("fixed-set-position", function()
	local Vertex = Fixed:GetVertices()[1]
	Fixed:SetPosition(Vertex, Vector3.new(0.5, 0.25, 2))
	local Position = Fixed:GetPosition(Vertex)
	return P.f32s(Position.X, Position.Y, Position.Z)
end)
throws("fixed-clear-throws", function()
	Fixed:Clear()
end)
if Fixed then
	Fixed:Destroy()
end

-- CreateMeshPartAsync: CollisionFidelity "Defaults to Enum.CollisionFidelity.Default", RenderFidelity and FluidFidelity to
-- Automatic "if the option is absent or the options table is nil"
local function fidelity(Part)
	return Part.ClassName .. " " .. Part.CollisionFidelity.Name .. " " .. Part.RenderFidelity.Name .. " " .. Part.FluidFidelity.Name
end
check("mesh-part-defaults", function()
	return fidelity(AssetService:CreateMeshPartAsync(Content.fromObject(Source)))
end)
check("mesh-part-empty-options", function()
	return fidelity(AssetService:CreateMeshPartAsync(Content.fromObject(Source), {}))
end)
check("mesh-part-options", function()
	return fidelity(AssetService:CreateMeshPartAsync(Content.fromObject(Source), {
		CollisionFidelity = Enum.CollisionFidelity.Hull,
		RenderFidelity = Enum.RenderFidelity.Precise,
		FluidFidelity = Enum.FluidFidelity.UseCollisionGeometry,
	}))
end)

-- CreateDecalAsync: "Omitted maps remain unset ... the returned decal has no parent"; "The method raises an error if no
-- supported maps are provided, or if any supported key has a value that is not Content containing an EditableImage";
-- "Asset IDs, URI-based content, and Content.none are not accepted"
local Picture = image()
check("decal", function()
	local Decal = AssetService:CreateDecalAsync({ TextureContent = Content.fromObject(Picture) })
	return Decal.ClassName .. " parent " .. tostring(Decal.Parent) .. " texture " .. Decal.TextureContent.SourceType.Name .. " normal " .. Decal.NormalMapContent.SourceType.Name
end)
check("decal-normal-only", function()
	local Decal = AssetService:CreateDecalAsync({ NormalMapContent = Content.fromObject(Picture) })
	return Decal.ClassName .. " texture " .. Decal.TextureContent.SourceType.Name .. " normal " .. Decal.NormalMapContent.SourceType.Name
end)
throws("decal-no-maps-throws", function()
	AssetService:CreateDecalAsync({})
end)
throws("decal-asset-id-throws", function()
	AssetService:CreateDecalAsync({ TextureContent = Content.fromAssetId(1) })
end)
throws("decal-uri-throws", function()
	AssetService:CreateDecalAsync({ TextureContent = Content.fromUri("rbxasset://textures/face.png") })
end)
throws("decal-none-throws", function()
	AssetService:CreateDecalAsync({ TextureContent = Content.none })
end)

-- CreateSurfaceAppearanceAsync: "A new SurfaceAppearance instance with the given maps"
check("surface-appearance", function()
	return AssetService:CreateSurfaceAppearanceAsync({ ColorMap = Content.fromObject(Picture) }).ClassName
end)

-- CreateDataModelContentAsync: "an Enum.CreateContentResult ... and the resulting DataModel-scoped Content with a SourceType
-- of Enum.ContentSourceType.Opaque"; "To edit the image again, pass the opaque content to CreateEditableImageAsync()"
local Opaque
check("data-model-content-image", function()
	local Result, Made = AssetService:CreateDataModelContentAsync(Content.fromObject(Picture))
	Opaque = Made
	return Result.EnumType == Enum.CreateContentResult and Result.Name .. " " .. Made.SourceType.Name
end)
check("editable-image-async-from-opaque", function()
	local Copy = AssetService:CreateEditableImageAsync(Opaque)
	local Same = buffer.tostring(Copy:ReadPixelsBuffer(Vector2.zero, Copy.Size)) == buffer.tostring(Picture:ReadPixelsBuffer(Vector2.zero, Picture.Size))
	local Line = Copy.ClassName .. " " .. P.nums(Copy.Size.X, Copy.Size.Y) .. " same pixels " .. tostring(Same)
	Copy:Destroy()
	return Line
end)
local OpaqueMesh
check("data-model-content-mesh", function()
	local Result, Made = AssetService:CreateDataModelContentAsync(Content.fromObject(Source))
	OpaqueMesh = Made
	return Result.Name .. " " .. Made.SourceType.Name
end)
check("editable-mesh-async-from-opaque", function()
	local Copy = AssetService:CreateEditableMeshAsync(OpaqueMesh, { FixedSize = false })
	local Line = Copy.ClassName .. " " .. #Copy:GetVertices() .. " vertices " .. #Copy:GetFaces() .. " faces"
	Copy:Destroy()
	return Line
end)
Picture:Destroy()
Source:Destroy()

-- GetBundleDetailsAsync: "If bundleId is not convertible to an integer, it throws Unable to cast string to int64"
print("bundle-details-cast " .. P.try(AssetService.GetBundleDetailsAsync, AssetService, "not a number"))
