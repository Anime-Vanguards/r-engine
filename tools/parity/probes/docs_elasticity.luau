-- parity: physics=on
-- PhysicalProperties.Elasticity: a ball dropped on a floor stays down at 0 and at 1 leaves as fast as it came; its
-- weight decides whose counts.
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
-- how fast the ball leaves the floor, as a share of how fast it came
local function Drop(Row, Elasticity, Own, Weight)
	local Floor = Block(Vector3.new(Row * 20, 50, 0), Vector3.new(10, 2, 10), true)
	Floor.CustomPhysicalProperties = PhysicalProperties.new(1, 0, Elasticity, 1, 1)
	local Ball = Block(Vector3.new(Row * 20, 62, 0))
	Ball.Shape = Enum.PartType.Ball
	Ball.CustomPhysicalProperties = PhysicalProperties.new(1, 0, Own, 1, Weight)
	Floor.CanCollide, Ball.CanCollide = true, true
	local Fastest = 0
	for _ = 1, 60 do
		Simulate(0.01)
		local Speed = Ball.AssemblyLinearVelocity.Y
		if Speed > 1 then
			return Speed / Fastest
		end
		Fastest = math.max(Fastest, -Speed)
	end
	return 0
end
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#Elasticity: "An Elasticity of 1 indicates that the part bounces with the same energy it had before a collision."
local Full = Drop(2, 1, 1, 1)
print("0 bounces:", Drop(1, 0, 0, 1) > 0, "1 bounces with the same energy:", math.abs(Full * Full - 1) < 0.1)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#ElasticityWeight: "The higher a part's ElasticityWeight, the more its Elasticity is used."
local Even, Dead = Drop(3, 1, 0, 1), Drop(4, 1, 0, 100)
print("a dead ball on a floor of 1 bounces less:", Even < Full, "and less again when it outweighs the floor:", Dead < Even)
