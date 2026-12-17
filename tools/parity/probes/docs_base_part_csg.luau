-- BasePart's solid-modeling methods as Roblox's reference states them (expected/docs_base_part_csg.txt names the page):
-- UnionAsync and SubtractAsync return a UnionOperation named "Union", IntersectAsync an IntersectOperation named
-- "Intersect", each with no Parent and with the calling part's Color, MaterialVariant, Reflectance, Transparency,
-- CanCollide and Anchored; the original parts stay; a subtraction that leaves nothing fails; and the shape a ray meets: a union
-- leaves the corner neither part fills open, a subtraction is "minus the geometry occupied by the parts", an intersection is only
-- what the parts share
-- members: BasePart:UnionAsync, BasePart:IntersectAsync, BasePart:SubtractAsync
local Holder = Instance.new("Model")
Holder.Parent = workspace
local function Make(Size, Position, Color)
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.Size = Size
	Part.CFrame = CFrame.new(Position)
	Part.Color = Color
	Part.Parent = Holder
	return Part
end
local Main = Make(Vector3.new(4, 4, 4), Vector3.new(0, 400, 0), Color3.new(1, 0, 0))
Main.Transparency = 0.25
Main.Reflectance = 0.5
Main.CanCollide = false
Main.MaterialVariant = "Mossy"
local Other = Make(Vector3.new(4, 4, 4), Vector3.new(2, 400, 0), Color3.new(0, 0, 1))
Other.Transparency = 0.75
Other.Reflectance = 0
Other.CanCollide = true
Other.Anchored = false

local function Report(Label, Operation)
	print(Label .. "-class " .. Operation.ClassName .. " " .. tostring(Operation:IsA("PartOperation")))
	print(Label .. "-name " .. Operation.Name)
	print(Label .. "-parent " .. tostring(Operation.Parent))
	print(Label .. "-color " .. P.nums(Operation.Color.R, Operation.Color.G, Operation.Color.B))
	print(Label .. "-look " .. P.nums(Operation.Transparency, Operation.Reflectance) .. " " .. Operation.MaterialVariant)
	print(Label .. "-flags " .. tostring(Operation.Anchored) .. " " .. tostring(Operation.CanCollide))
	print(Label .. "-originals " .. tostring(Main.Parent == Holder) .. " " .. tostring(Other.Parent == Holder))
end

local Ok, Union = pcall(Main.UnionAsync, Main, { Other })
Ok = Ok and typeof(Union) == "Instance"
print("union-ok " .. tostring(Ok))
if Ok then
	Report("union", Union)
end
local IntersectOk, Intersect = pcall(Main.IntersectAsync, Main, { Other })
IntersectOk = IntersectOk and typeof(Intersect) == "Instance"
print("intersect-ok " .. tostring(IntersectOk))
if IntersectOk then
	Report("intersect", Intersect)
end
local SubtractOk, Subtract = pcall(Main.SubtractAsync, Main, { Other })
SubtractOk = SubtractOk and typeof(Subtract) == "Instance"
print("subtract-ok " .. tostring(SubtractOk))
if SubtractOk then
	Report("subtract", Subtract)
end

-- "If the operation would result in completely empty geometry, it will fail"
local Cover = Make(Vector3.new(8, 8, 8), Vector3.new(0, 400, 0), Color3.new(0, 1, 0))
local EmptyOk, Empty = pcall(Main.SubtractAsync, Main, { Cover })
print("subtract-empty-fails " .. tostring(not EmptyOk or Empty == nil))

-- The result's own shape, with the collision geometry that follows it most closely: rays straight down, each at (X, Z)
local function Hits(Operation, ...)
	if typeof(Operation) ~= "Instance" then
		return "none"
	end
	Operation.Parent = workspace
	local Params = RaycastParams.new()
	Params.FilterType = Enum.RaycastFilterType.Include
	Params.FilterDescendantsInstances = { Operation }
	local Seen = {}
	for _, At in { ... } do
		local Hit = workspace:Raycast(Vector3.new(At.X, 720, At.Y), Vector3.new(0, -40, 0), Params)
		table.insert(Seen, tostring(Hit ~= nil))
	end
	Operation.Parent = nil
	return table.concat(Seen, " ")
end
local function Shape(Part, Method, Other)
	local Done, Result = pcall(Part[Method], Part, { Other }, Enum.CollisionFidelity.PreciseConvexDecomposition)
	return if Done then Result else nil
end
local Plate = Make(Vector3.new(12, 2, 12), Vector3.new(0, 700, 0), Color3.new(1, 1, 1))
local Plug = Make(Vector3.new(4, 4, 4), Vector3.new(0, 700, 0), Color3.new(1, 1, 1))
print("subtract-hole " .. Hits(Shape(Plate, "SubtractAsync", Plug), Vector2.new(0, 0), Vector2.new(4, 0), Vector2.new(0, -4)))
local Long = Make(Vector3.new(12, 2, 2), Vector3.new(0, 700, 5), Color3.new(1, 1, 1))
local Side = Make(Vector3.new(2, 2, 12), Vector3.new(-5, 700, 0), Color3.new(1, 1, 1))
print("union-corner " .. Hits(Shape(Long, "UnionAsync", Side), Vector2.new(4, 5), Vector2.new(-5, -4), Vector2.new(4, -4)))
local Turned = Make(Vector3.new(6, 2, 6), Vector3.new(0, 700, 0), Color3.new(1, 1, 1))
Turned.CFrame *= CFrame.Angles(0, math.rad(45), 0)
print("intersect-turned " .. Hits(Shape(Plate, "IntersectAsync", Turned), Vector2.new(0, 0), Vector2.new(3, 0), Vector2.new(3, 3)))
Holder:Destroy()
