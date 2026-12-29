-- What the solid-modeling methods and GetClosestPointOnSurface take a part for: a part whose CFrame mirrors it, and a Seat,
-- SpawnLocation or SkateboardPlatform whose Shape is Ball or Cylinder (expected/csg_part_shapes.txt names the recording). A result
-- is told by its size and by where rays from above meet it at a few points.
-- members: BasePart:UnionAsync, BasePart:SubtractAsync, BasePart:IntersectAsync, BasePart:GetClosestPointOnSurface, Part.Shape
local X = 0
local function Make(Class, Shape, Size, At)
	local New = Instance.new(Class)
	New.Anchored, New.Size, New.CFrame = true, Size, At
	if Shape then
		New.Shape = Shape
	end
	New.Parent = workspace
	return New
end
local function Vec(Value)
	-- (+ 0: a hair below zero is not told from zero)
	return P.num(math.round(Value.X * 100) / 100 + 0) .. " " .. P.num(math.round(Value.Y * 100) / 100 + 0) .. " " .. P.num(math.round(Value.Z * 100) / 100 + 0)
end
local POINTS = { { -1.5, -1.5 }, { 0, 0 }, { 1.4, 0.35 }, { 1.4, 1.35 }, { 2.7, 0.35 }, { 2.7, 1.35 }, { 3.4, -1.05 } }
local GeometryService = game:GetService("GeometryService")
local FIDELITY = Enum.CollisionFidelity.PreciseConvexDecomposition
local function Tell(Label, Main, Method, With, Middle, Service)
	local Ok, Result = pcall(function()
		if Service then
			return GeometryService[Method](GeometryService, Main, With, { CollisionFidelity = FIDELITY, SplitApart = false })[1]
		end
		return Main[Method](Main, With, FIDELITY)
	end)
	Label ..= if Service then " by GeometryService" else ""
	if not Ok then
		print(Label .. " " .. Method .. ": error " .. P.err(Result))
		return
	end
	Result.Anchored = true
	Result.Parent = workspace
	task.wait()
	local Params = RaycastParams.new()
	Params.FilterType = Enum.RaycastFilterType.Include
	Params.FilterDescendantsInstances = { Result }
	local Tops = {}
	for Index, At in POINTS do
		local Hit = workspace:Raycast(Middle + Vector3.new(At[1], 20, At[2]), Vector3.new(0, -40, 0), Params)
		Tops[Index] = if Hit then P.num(math.round((Hit.Position.Y - Middle.Y) * 10) / 10 + 0) else "-"
	end
	print(Label .. " " .. Method .. ": size " .. Vec(Result.Size) .. ", tops " .. table.concat(Tops, " "))
	Result:Destroy()
end
local MIRROR = CFrame.new(0, 0, 0, -1, 0, 0, 0, 1, 0, 0, 0, 1)
local Ball, Cylinder, Wedge = Enum.PartType.Ball, Enum.PartType.Cylinder, Enum.PartType.Wedge
local Mirrored = Make("Part", nil, Vector3.one, MIRROR)
print("a mirrored part's CFrame " .. tostring(Mirrored.CFrame))
Mirrored:Destroy()
local CASES = {
	{ "block", "Part", nil, false }, { "mirrored block", "Part", nil, true },
	{ "wedge", "Part", Wedge, false }, { "mirrored wedge", "Part", Wedge, true },
	{ "ball", "Part", Ball, false }, { "mirrored ball", "Part", Ball, true },
	{ "cylinder", "Part", Cylinder, false }, { "mirrored cylinder", "Part", Cylinder, true },
	{ "Seat", "Seat", nil, false }, { "Seat ball", "Seat", Ball, false }, { "Seat cylinder", "Seat", Cylinder, false },
	{ "SpawnLocation ball", "SpawnLocation", Ball, false }, { "SpawnLocation cylinder", "SpawnLocation", Cylinder, false },
	{ "SkateboardPlatform ball", "SkateboardPlatform", Ball, false }, { "SkateboardPlatform cylinder", "SkateboardPlatform", Cylinder, false },
}
for _, Case in CASES do
	X += 40
	local Middle = Vector3.new(X, 300, 0)
	local At = CFrame.new(Middle + Vector3.new(2, 1, 0.25))
	local Other = Make(Case[2], Case[3], Vector3.new(3, 3, 3), if Case[4] then At * MIRROR else At)
	local Main = Make("Part", nil, Vector3.new(4, 4, 4), CFrame.new(Middle))
	for _, Method in { "UnionAsync", "SubtractAsync", "IntersectAsync" } do
		Tell(Case[1], Main, Method, { Other }, Middle)
	end
	Tell(Case[1] .. " as the main part", Other, "SubtractAsync", { Main }, Middle)
	local One, Two = Other:GetClosestPointOnSurface(At.Position + Vector3.new(6, 8, 0)), Other:GetClosestPointOnSurface(At.Position + Vector3.new(1, 5, 7))
	print(Case[1] .. " closest: " .. Vec(One - At.Position) .. " and " .. Vec(Two - At.Position))
	Main:Destroy()
	Other:Destroy()
end
-- both mirrored, one of several, and GeometryService's
do
	X += 40
	local Middle = Vector3.new(X, 300, 0)
	local At = CFrame.new(Middle + Vector3.new(2, 1, 0.25))
	local Main, Other = Make("Part", nil, Vector3.new(4, 4, 4), CFrame.new(Middle)), Make("Part", nil, Vector3.new(3, 3, 3), At * MIRROR)
	local Corner = Make("Part", nil, Vector3.new(2, 2, 2), CFrame.new(Middle + Vector3.new(-2, 2, -1)))
	for _, Method in { "UnionAsync", "SubtractAsync", "IntersectAsync" } do
		Tell("mirrored block", Main, Method, { Other }, Middle, true)
	end
	Tell("mirrored block as the main part", Other, "SubtractAsync", { Main }, Middle, true)
	Tell("a plain and a mirrored part", Main, "SubtractAsync", { Corner, Other }, Middle)
	Tell("a mirrored and a plain part", Main, "SubtractAsync", { Other, Corner }, Middle)
	Main.CFrame *= MIRROR
	Tell("both mirrored", Main, "SubtractAsync", { Other }, Middle)
	Tell("a plain part from a mirrored one", Main, "SubtractAsync", { Corner }, Middle)
end
