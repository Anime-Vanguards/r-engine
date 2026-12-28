-- parity: physics=on
-- parity-page: physics group="Documented: collisions"
-- Enum.CollisionFidelity.Tunable, "Collision model that supports precision tuning of convex decomposition fidelity": what a mesh built in
-- a script says of itself when it is made with it, and where a ball dropped into docs_collision_fidelity's channel and one dropped beside
-- its slope come to rest, next to the same drops on Default and PreciseConvexDecomposition.
local function Block(Position, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size or Vector3.new(2, 2, 2)
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
	Made.CFrame = if typeof(Position) == "CFrame" then Position else CFrame.new(Position)
	Made.Anchored = Anchored or false
	Made.CanCollide = false
	Made.Parent = workspace
	return Made
end
local function Simulate(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
local AssetService = game:GetService("AssetService")
-- 10 wide and 4 high, a notch 2 wide and 3 deep along Z, its outer walls sloping out from 3 at the top to 5 at the bottom
local function Channel()
	local Mesh = AssetService:CreateEditableMesh()
	local Outline = { { -5, -2 }, { 5, -2 }, { 3, 2 }, { 1, 2 }, { 1, -1 }, { -1, -1 }, { -1, 2 }, { -3, 2 } }
	local Front, Back = {}, {}
	for Index, Point in Outline do
		Front[Index] = Mesh:AddVertex(Vector3.new(Point[1], Point[2], 3))
		Back[Index] = Mesh:AddVertex(Vector3.new(Point[1], Point[2], -3))
	end
	for Index = 1, #Outline do
		local Next = Index % #Outline + 1
		Mesh:AddTriangle(Front[Index], Back[Index], Back[Next])
		Mesh:AddTriangle(Front[Index], Back[Next], Front[Next])
	end
	for _, Side in { { 1, 2, 5 }, { 1, 5, 6 }, { 2, 3, 4 }, { 2, 4, 5 }, { 1, 6, 7 }, { 1, 7, 8 } } do
		Mesh:AddTriangle(Front[Side[1]], Front[Side[2]], Front[Side[3]])
		Mesh:AddTriangle(Back[Side[1]], Back[Side[3]], Back[Side[2]])
	end
	return Mesh
end
-- (to the nearest half stud: a ball lies at 99.55 on one kind, and tenths of that go either way)
-- how high over the channel's middle a ball 1 wide dropped X studs from it is after a second and a half
local function Drop(Place, X)
	local Ball = Block(Vector3.new(Place + X, 103.5, 0), Vector3.one)
	Ball.Shape = Enum.PartType.Ball
	Ball.CanCollide = true
	return Ball
end
local Kinds = { Enum.CollisionFidelity.Tunable, Enum.CollisionFidelity.PreciseConvexDecomposition, Enum.CollisionFidelity.Default }
local Balls = {}
for Index, Kind in Kinds do
	local Part
	print(Kind.Name, "made", P.try(function()
		Part = AssetService:CreateMeshPartAsync(Content.fromObject(Channel()), { CollisionFidelity = Kind })
		return Part.CollisionFidelity
	end))
	if Part then
		Part.Anchored = true
		Part.CFrame = CFrame.new(Index * 40, 100, 0)
		Part.Parent = workspace
		Balls[Index] = { Drop(Index * 40, 0), Drop(Index * 40, 4.6) }
	end
end
Simulate(1.5)
local function In(Ball)
	return if Ball.Position.Y > 102.3 then "stays on top" elseif Ball.Position.Y > 99 and Ball.Position.Y < 99.8 then "lies in the notch" else "elsewhere"
end
for Index, Kind in Kinds do
	local Two = Balls[Index]
	if Two then
		print(Kind.Name, "over the notch", In(Two[1]), string.format("%.1f", math.round(Two[1].Position.Y * 2) / 2), "- over the slope", if Two[2].Position.Y < 98 then "slides off" else In(Two[2]))
	end
end
