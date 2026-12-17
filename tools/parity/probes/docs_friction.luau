-- parity: physics=on
-- PhysicalProperties.Friction and FrictionWeight: a block sliding on a floor with no friction slides on, a rougher one
-- stops sooner, and the weights decide whose friction counts.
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
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
local function Slide(Row, Friction, Weight)
	local Floor = Block(Vector3.new(0, 50, Row * 20), Vector3.new(400, 2, 10), true)
	Floor.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0, 1, 1)
	local Slider = Block(Vector3.new(-150, 51.5, Row * 20), Vector3.new(4, 1, 4))
	Slider.CustomPhysicalProperties = PhysicalProperties.new(1, Friction, 0, Weight, 1)
	Floor.CanCollide, Slider.CanCollide = true, true
	Simulate(0.3)
	Slider.AssemblyLinearVelocity = Vector3.new(60, 0, 0)
	Simulate(0.5)
	return Slider.AssemblyLinearVelocity.X
end
local None, Some, More, Unweighted = Slide(1, 0, 1), Slide(2, 0.3, 1), Slide(3, 0.9, 1), Slide(4, 0.9, 0)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#Friction: "The greater the friction on a part, the quicker it will decelerate when it rubs against another part with friction."
print("no friction", Near(None, 60), "0.3 slows it:", Some < 55, "0.9 slows it more:", More < Some - 5)
-- docs: https://create.roblox.com/docs/reference/engine/datatypes/PhysicalProperties#FrictionWeight: "The higher a part's FrictionWeight, the more its Friction is used."
print("weight 0, the floor's 0 counts alone", Near(Unweighted, 60))
