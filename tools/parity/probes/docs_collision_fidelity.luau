-- parity: physics=on
-- CollisionFidelity of a mesh built in a script, a channel with sloping outer walls: where a ball dropped into it and
-- one dropped beside its slope come to rest with Box, Hull, PreciseConvexDecomposition and Default.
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
-- how high over the channel's middle a ball 1 wide dropped X studs from it is after a second and a half
local function Drop(Place, X)
	local Ball = Block(Vector3.new(Place + X, 103.5, 0), Vector3.one)
	Ball.Shape = Enum.PartType.Ball
	Ball.CanCollide = true
	return Ball
end
local Kinds = { Enum.CollisionFidelity.Box, Enum.CollisionFidelity.Hull, Enum.CollisionFidelity.PreciseConvexDecomposition, Enum.CollisionFidelity.Default }
local Balls = {}
for Index, Kind in Kinds do
	local Part = AssetService:CreateMeshPartAsync(Content.fromObject(Channel()), { CollisionFidelity = Kind })
	Part.Anchored = true
	Part.CFrame = CFrame.new(Index * 40, 100, 0)
	Part.Parent = workspace
	Balls[Index] = { Drop(Index * 40, 0), Drop(Index * 40, 4.6) }
end
Simulate(1.5)
local function In(Ball)
	return if Ball.Position.Y > 102.3 then "stays on top" elseif Ball.Position.Y > 99 and Ball.Position.Y < 99.8 then "lies in the notch" else "elsewhere"
end
-- docs: https://create.roblox.com/docs/reference/engine/enums/CollisionFidelity#Box: "Collision model uses a bounding box that encompasses the visual mesh."
print("Box: over the notch", In(Balls[1][1]), "- over the slope", In(Balls[1][2]))
-- docs: https://create.roblox.com/docs/reference/engine/enums/CollisionFidelity#Hull: "Collision model uses the convex hull of the visual mesh."
print("Hull: over the notch", In(Balls[2][1]), "- slides off the slope:", Balls[2][2].Position.Y < 98)
-- docs: https://create.roblox.com/docs/reference/engine/enums/CollisionFidelity#PreciseConvexDecomposition: "This option is the most accurate representation of collision geometry for complex objects"
print("PreciseConvexDecomposition: over the notch", In(Balls[3][1]), "- slides off the slope:", Balls[3][2].Position.Y < 98)
-- docs: https://create.roblox.com/docs/reference/engine/enums/CollisionFidelity#Default: "Collision model uses a voxel-based convex-hull decomposition that is relatively fast but may not be highly accurate"
print("Default: holds the ball between the notch's floor and its top:", Balls[4][1].Position.Y > 99 and Balls[4][1].Position.Y < 102.6)
