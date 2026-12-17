-- BasePart's properties as Roblox's reference states them (expected/docs_base_part.txt names the pages): BasePart is not
-- creatable; the six surface properties take Enum.SurfaceType; BrickColor and Color keep each other in step (Color picks
-- the closest BrickColor); CFrame is set exactly, with no overlap checking; PivotOffset makes GetPivot() equal CFrame *
-- PivotOffset; Size takes 0.001 to 2048 per dimension; Rotation is in degrees; ResizeIncrement (1 on a Part, 2 on a
-- TrussPart) and ResizeableFaces (every face on a Part or WedgePart, two on a TrussPart) are read-only; and the plain
-- boolean, number and string properties read back as written
-- members: BasePart.BrickColor, BasePart.Color, BasePart.CFrame
-- members: BasePart.PivotOffset, BasePart.ResizeableFaces
-- members: BasePart.ResizeIncrement, BasePart.Rotation, BasePart.Size
-- not counted (only type, existence, no-error or a read-back): BasePart.AudioCanCollide, BasePart.BackSurface, BasePart.BottomSurface, BasePart.FrontSurface, BasePart.LeftSurface, BasePart.RightSurface, BasePart.TopSurface, BasePart.CastShadow, BasePart.Locked, BasePart.MaterialVariant, BasePart.Reflectance, BasePart.Transparency
local function F(Value)
	if math.abs(Value) < 5e-6 then
		return "0.00000"
	end
	return string.format("%.5f", Value)
end
local function Ok(Function)
	return if pcall(Function) then "ok" else "error"
end
local function FaceList(Faces)
	local Out = {}
	for _, Name in { "Top", "Bottom", "Left", "Right", "Back", "Front" } do
		table.insert(Out, Name .. "=" .. tostring(Faces[Name]))
	end
	return table.concat(Out, " ")
end
local function CountFaces(Faces)
	local Count = 0
	for _, Name in { "Top", "Bottom", "Left", "Right", "Back", "Front" } do
		if Faces[Name] then
			Count += 1
		end
	end
	return Count
end

-- BasePart is tagged NotCreatable: "an abstract base class"
print("new-basepart " .. Ok(function()
	return Instance.new("BasePart")
end))

local Part = Instance.new("Part")
print("part-isa-basepart " .. tostring(Part:IsA("BasePart")))

-- the surface properties are of type SurfaceType (Back is +Z, Top is +Y)
local Surfaces = {
	{ "BackSurface", Enum.SurfaceType.Studs },
	{ "BottomSurface", Enum.SurfaceType.Inlet },
	{ "FrontSurface", Enum.SurfaceType.Weld },
	{ "LeftSurface", Enum.SurfaceType.Glue },
	{ "RightSurface", Enum.SurfaceType.Universal },
	{ "TopSurface", Enum.SurfaceType.SmoothNoOutlines },
}
for _, Case in Surfaces do
	Part[Case[1]] = Case[2]
	local Value = Part[Case[1]]
	print(string.lower(Case[1]) .. " " .. typeof(Value) .. " " .. tostring(Value.EnumType == Enum.SurfaceType) .. " " .. Value.Name)
	Part[Case[1]] = Enum.SurfaceType.Smooth
	print(string.lower(Case[1]) .. "-smooth " .. Part[Case[1]].Name)
end

-- "If this property is set, BrickColor will use the closest match to this Color value"; the palette's exact colours:
-- Really red is 255, 0, 0 and Really blue 0, 0, 255
Part.Color = Color3.new(1, 0, 0)
print("color-red-brickcolor " .. Part.BrickColor.Name)
Part.Color = Color3.fromRGB(0, 0, 255)
print("color-blue-brickcolor " .. Part.BrickColor.Name)
Part.Color = BrickColor.new("Bright red").Color
print("color-bright-red-brickcolor " .. Part.BrickColor.Name)
print("color-type " .. typeof(Part.Color) .. " " .. typeof(Part.BrickColor))
-- BrickColor "determines the color of a part"
Part.BrickColor = BrickColor.new("Really blue")
print("brickcolor-color " .. P.nums(Part.Color.R, Part.Color.G, Part.Color.B))
Part.BrickColor = BrickColor.new("Really red")
print("brickcolor-name " .. Part.BrickColor.Name .. " " .. P.nums(Part.Color.R, Part.Color.G, Part.Color.B))

-- "Transparency ... on a scale of 0 to 1"; Reflectance: 0 not reflective, 1 fully reflective (float)
for _, Value in { 0, 0.25, 0.5, 1 } do
	Part.Transparency = Value
	Part.Reflectance = Value
	print("transparency " .. P.num(Value) .. " " .. P.num(Part.Transparency))
	print("reflectance " .. P.num(Value) .. " " .. P.num(Part.Reflectance))
end
print("transparency-type " .. typeof(Part.Transparency))

-- booleans
for _, Name in { "AudioCanCollide", "CastShadow", "Locked" } do
	Part[Name] = true
	local A = Part[Name]
	Part[Name] = false
	local B = Part[Name]
	print(string.lower(Name) .. " " .. typeof(A) .. " " .. tostring(A) .. " " .. tostring(B))
end

-- MaterialVariant: "The name of MaterialVariant" (a string)
Part.MaterialVariant = "Mossy"
print("materialvariant " .. typeof(Part.MaterialVariant) .. " " .. Part.MaterialVariant)
Part.MaterialVariant = ""
print("materialvariant-empty [" .. Part.MaterialVariant .. "]")

-- Size: "The individual dimensions ... can be as low as 0.001 and as high as 2048"
Part.Size = Vector3.new(4, 1, 2)
print("size " .. P.nums(Part.Size.X, Part.Size.Y, Part.Size.Z) .. " " .. typeof(Part.Size))
Part.Size = Vector3.new(2048, 0.5, 16)
print("size-max " .. P.nums(Part.Size.X, Part.Size.Y, Part.Size.Z))
Part.Size = Vector3.new(0.0001, 1, 5000)
print("size-clamped " .. F(Part.Size.X) .. " " .. F(Part.Size.Y) .. " " .. F(Part.Size.Z))
Part.Size = Vector3.new(4, 4, 4)

-- CFrame: "setting CFrame will always move the part to the exact given CFrame ... no overlap checking is done"
local Holder = Instance.new("Model")
Holder.Parent = workspace
local Other = Instance.new("Part")
Other.Anchored = true
Other.Size = Vector3.new(4, 4, 4)
Other.CFrame = CFrame.new(0, 50, 0)
Other.Parent = Holder
Part.Anchored = true
Part.Parent = Holder
local Target = CFrame.new(1, 50, 0) * CFrame.Angles(0, math.rad(30), 0)
Part.CFrame = Target
print("cframe-exact " .. tostring(Part.CFrame == Target) .. " " .. typeof(Part.CFrame))
Part.CFrame = CFrame.new(0.5, 50, 0)
print("cframe-overlap " .. P.nums(Part.CFrame.X, Part.CFrame.Y, Part.CFrame.Z))

-- Rotation, in degrees, for a rotation about one axis
Part.CFrame = CFrame.new(0, 50, 0) * CFrame.Angles(0, math.rad(30), 0)
print("rotation-y " .. F(Part.Rotation.X) .. " " .. F(Part.Rotation.Y) .. " " .. F(Part.Rotation.Z))
Part.CFrame = CFrame.new(0, 50, 0) * CFrame.Angles(math.rad(-45), 0, 0)
print("rotation-x " .. F(Part.Rotation.X) .. " " .. F(Part.Rotation.Y) .. " " .. F(Part.Rotation.Z))
Part.Rotation = Vector3.new(0, 0, 60)
print("rotation-set " .. F(Part.Rotation.X) .. " " .. F(Part.Rotation.Y) .. " " .. F(Part.Rotation.Z) .. " " .. typeof(Part.Rotation))

-- PivotOffset: "GetPivot() is the same as CFrame multiplied by PivotOffset"
Part.CFrame = CFrame.new(1, 2, 3)
Part.PivotOffset = CFrame.new(0, 5, 0)
local Pivot = Part:GetPivot()
print("pivotoffset " .. P.nums(Pivot.X, Pivot.Y, Pivot.Z) .. " " .. typeof(Part.PivotOffset))
Part.CFrame = CFrame.new(1, 2, 3) * CFrame.Angles(0, math.rad(90), 0)
Part.PivotOffset = CFrame.new(0, 0, -2) * CFrame.Angles(math.rad(10), 0, 0)
print("pivotoffset-product " .. tostring(Part:GetPivot():FuzzyEq(Part.CFrame * Part.PivotOffset)))
print("pivotoffset-readback " .. tostring(Part.PivotOffset:FuzzyEq(CFrame.new(0, 0, -2) * CFrame.Angles(math.rad(10), 0, 0))))
Holder:Destroy()

-- ResizeIncrement: "Part has this set to 1 while TrussPart has this set to 2"; read-only
print("resizeincrement-part " .. P.num(Part.ResizeIncrement) .. " " .. typeof(Part.ResizeIncrement))
local Truss = Instance.new("TrussPart")
print("resizeincrement-truss " .. P.num(Truss.ResizeIncrement))
print("resizeincrement-write " .. Ok(function()
	Part.ResizeIncrement = 4
end))
print("resizeincrement-after " .. P.num(Part.ResizeIncrement))
-- ResizeableFaces: all faces for Part and WedgePart; TrussPart "set to only two faces"; read-only
print("resizeablefaces-part " .. typeof(Part.ResizeableFaces) .. " " .. FaceList(Part.ResizeableFaces))
print("resizeablefaces-wedge " .. FaceList(Instance.new("WedgePart").ResizeableFaces))
print("resizeablefaces-truss-count " .. CountFaces(Truss.ResizeableFaces))
print("resizeablefaces-write " .. Ok(function()
	Part.ResizeableFaces = Faces.new(Enum.NormalId.Top)
end))
print("resizeablefaces-after " .. CountFaces(Part.ResizeableFaces))
