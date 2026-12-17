-- What a new Part, TrussPart and SpawnLocation hold and how BasePart's members treat edge inputs where the reference
-- does not state the exact result: Instance.new defaults, out-of-range Transparency, Reflectance and Size, the error text
-- for read-only writes and for BindToCollisionSummaries, Resize's return values, a TrussPart's coerced Size, a
-- fractional SpawnLocation.Duration, and the outcome of the CSG methods on a client (recorded by Studio, no expected file)
-- members: BasePart.AudioCanCollide, BasePart.BackSurface, BasePart.BottomSurface, BasePart.FrontSurface, BasePart.LeftSurface
-- members: BasePart.RightSurface, BasePart.TopSurface, BasePart.BrickColor, BasePart.Color, BasePart.CastShadow, BasePart.Locked
-- members: BasePart.MaterialVariant, BasePart.PivotOffset, BasePart.Reflectance, BasePart.ResizeableFaces, BasePart.ResizeIncrement
-- members: BasePart.Size, BasePart.Transparency, BasePart:BindToCollisionSummaries, BasePart:Resize, BasePart:UnionAsync
-- members: BasePart:SubtractAsync, BasePart:IntersectAsync, Part.Shape, TrussPart.Style, SpawnLocation.Duration
-- members: SpawnLocation.AllowTeamChangeOnTouch, SpawnLocation.Enabled, SpawnLocation.Neutral, SpawnLocation.TeamColor
local function F(Value)
	return string.format("%.5f", Value)
end
local function V(Vector)
	return F(Vector.X) .. " " .. F(Vector.Y) .. " " .. F(Vector.Z)
end

local Part = Instance.new("Part")
print("default-size " .. V(Part.Size))
print("default-color " .. Part.BrickColor.Name .. " " .. V(Vector3.new(Part.Color.R, Part.Color.G, Part.Color.B)))
print("default-surfaces " .. Part.TopSurface.Name .. " " .. Part.BottomSurface.Name .. " " .. Part.FrontSurface.Name .. " "
	.. Part.BackSurface.Name .. " " .. Part.LeftSurface.Name .. " " .. Part.RightSurface.Name)
print("default-flags " .. tostring(Part.AudioCanCollide) .. " " .. tostring(Part.CastShadow) .. " " .. tostring(Part.Locked))
print("default-look " .. F(Part.Transparency) .. " " .. F(Part.Reflectance) .. " [" .. Part.MaterialVariant .. "]")
print("default-shape " .. Part.Shape.Name)
print("default-pivotoffset " .. tostring(Part.PivotOffset == CFrame.identity))
print("default-truss " .. Instance.new("TrussPart").Style.Name .. " " .. V(Instance.new("TrussPart").Size))
local Spawn = Instance.new("SpawnLocation")
print("default-spawn " .. tostring(Spawn.AllowTeamChangeOnTouch) .. " " .. tostring(Spawn.Enabled) .. " "
	.. tostring(Spawn.Neutral) .. " " .. Spawn.TeamColor.Name)

for _, Value in { -1, 2, 0.3 } do
	Part.Transparency = Value
	Part.Reflectance = Value
	print("range " .. P.num(Value) .. " " .. F(Part.Transparency) .. " " .. F(Part.Reflectance))
end
Part.Size = Vector3.new(0, -5, 1e9)
print("size-extreme " .. V(Part.Size))
Part.Size = Vector3.new(0 / 0, 1, 1)
print("size-nan " .. V(Part.Size))
print("write-resizeincrement " .. P.try(function()
	Part.ResizeIncrement = 4
end))
print("write-resizeablefaces " .. P.try(function()
	Part.ResizeableFaces = Faces.new()
end))
print("bind-outside " .. P.try(function()
	Part:BindToCollisionSummaries(function() end)
end))
Part.Parent = workspace
print("bind-nil " .. P.try(function()
	Part:BindToCollisionSummaries(nil)
end))
Part.Parent = nil
Part.Size = Vector3.new(4, 1, 2)
print("resize-grow " .. tostring(Part:Resize(Enum.NormalId.Top, 1)) .. " " .. V(Part.Size))
print("resize-to-zero " .. tostring(Part:Resize(Enum.NormalId.Top, -2)) .. " " .. V(Part.Size))
print("resize-zero-delta " .. tostring(Part:Resize(Enum.NormalId.Top, 0)) .. " " .. V(Part.Size))

local Truss = Instance.new("TrussPart")
Truss.Size = Vector3.new(6, 4, 7)
print("truss-coerced " .. V(Truss.Size))
Truss.Size = Vector3.new(2, 2, 1000)
print("truss-long " .. V(Truss.Size))
Spawn.Duration = 2.7
print("duration-fraction " .. P.num(Spawn.Duration))
Spawn.Duration = -3
print("duration-negative " .. P.num(Spawn.Duration))

local A = Instance.new("Part")
A.Anchored = true
A.Parent = workspace
local B = Instance.new("Part")
B.Anchored = true
B.CFrame = CFrame.new(1, 0, 0)
B.Parent = workspace
print("csg-union " .. P.try(function()
	local Result = A:UnionAsync({ B })
	return Result and Result.ClassName
end))
print("csg-meshpart " .. P.try(function()
	local Result = A:UnionAsync({ Instance.new("MeshPart") })
	return Result and Result.ClassName
end))
print("csg-empty " .. P.try(function()
	local Cover = Instance.new("Part")
	Cover.Anchored = true
	Cover.Size = Vector3.new(10, 10, 10)
	Cover.Parent = workspace
	local Result = A:SubtractAsync({ Cover })
	Cover:Destroy()
	return Result and Result.ClassName
end))
A:Destroy()
B:Destroy()
