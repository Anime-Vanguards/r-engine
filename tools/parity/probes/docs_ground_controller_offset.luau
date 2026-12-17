-- parity: physics=on
-- GroundController.GroundOffset: a root under it is raised to it, one above it only falls, and no GroundSensor means no
-- force.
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
local function Set(Object, Properties)
	for Name, Value in Properties or {} do
		Object[Name] = Value
	end
	return Object
end
-- a free root of mass 8 (2 studs a side, density 1) with a ControllerManager whose ActiveController is a new Kind
local function Rig(Kind, Position, Manager, Controller)
	local Root = Block(Position)
	local Made = Instance.new("ControllerManager")
	Made.RootPart = Root
	Made.FacingDirection = Vector3.new(0, 0, -1)
	local Moves = Set(Instance.new(Kind), Controller)
	Moves.Parent = Made
	Made.ActiveController = Moves
	Set(Made, Manager)
	Made.Parent = workspace
	return Root, Made, Moves
end

local function Sensor(Part, Properties)
	local Made = Instance.new("ControllerPartSensor")
	for Name, Value in Properties or {} do
		Made[Name] = Value
	end
	Made.Parent = Part
	return Made
end

local function Floor(Position, Size, Friction)
	local Made = Block(Position, Size, true)
	Made.CanCollide = true
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, Friction or 1, 0, 1, 1)
	return Made
end

-- a Rig of a GroundController whose GroundSensor looks 12 studs down from its root
local function Walker(Position, Manager, Controller)
	local Root, Made, Moves = Rig("GroundController", Position, Manager, Controller)
	Made.GroundSensor = Sensor(Root, { SearchDistance = 12 })
	return Root, Made, Moves
end

Floor(Vector3.new(0, 299, 0), Vector3.new(80, 2, 80))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GroundController#GroundOffset: "If the root part is below this offset from the ground, a force is applied to raise up to this height. If it's above, nothing happens."
local Low = Walker(Vector3.new(0, 302, 0), nil, { GroundOffset = 5 })
local High = Walker(Vector3.new(20, 310, 0), nil, { GroundOffset = 5 })
Simulate(0.15)
print("above it, falls:", High.AssemblyLinearVelocity.Y < -15)
Simulate(2)
print("from below", Near(Low.Position.Y - 300, 5), "from above", Near(High.Position.Y - 300, 5))
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#GroundSensor: "A reference to the sensor data used while a GroundController is active."
local Blind = Rig("GroundController", Vector3.new(0, 305, 20), nil, { GroundOffset = 5 })
Simulate(0.5)
print("without a GroundSensor, falls:", Blind.Position.Y < 300)
