-- parity: physics=on
-- A NoCollisionConstraint lets a falling block through the one part it names, and not through another; Enabled false
-- keeps the collision.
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
local function Solid(Position, Size, Anchored)
	local Made = Block(Position, Size, Anchored)
	Made.CanCollide = true
	return Made
end
for Row, Enabled in { true, false } do
	local X = Row * 60
	local Upper = Solid(Vector3.new(X, 110, 0), Vector3.new(12, 1, 12), true)
	local Lower = Solid(Vector3.new(X, 100, 0), Vector3.new(12, 1, 12), true)
	local Falling = Solid(Vector3.new(X, 113, 0))
	local Made = Instance.new("NoCollisionConstraint")
	Made.Part0, Made.Part1 = Falling, Upper
	Made.Enabled = Enabled
	Made.Parent = Falling
	Simulate(2)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/NoCollisionConstraint: "prevents collisions between two specific parts, but those parts may still register collisions with the rest of the world."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/NoCollisionConstraint#Enabled: "This property determines whether the two linked parts, Part0 and Part1, will collide with each other."
	print("Enabled", Enabled, "rests on", if Falling.Position.Y > 110 then "the upper slab" elseif Falling.Position.Y > 100 then "the lower slab" else "nothing")
end
