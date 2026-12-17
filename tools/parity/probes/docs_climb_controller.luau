-- parity: physics=on
-- ClimbController: it climbs what its ClimbSensor finds at BaseMoveSpeed times MoveSpeedFactor with at most
-- MoveMaxForce, whatever AccelerationTime says; without a ClimbSensor it does nothing.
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

local function Truss(Position, Height)
	local Made = Instance.new("TrussPart")
	Made.Size = Vector3.new(2, Height, 2)
	Made.CFrame = CFrame.new(Position)
	Made.Anchored = true
	Made.Parent = workspace
	return Made
end

-- a Rig of a ClimbController 2 studs in front of a truss of its own
local function Climber(X, Manager, Controller, Turned)
	Truss(Vector3.new(X, 320, -4), 60)
	local Root, Made, Moves = Rig("ClimbController", CFrame.new(X, 300, -1) * (Turned or CFrame.identity), Manager, Controller)
	Made.ClimbSensor = Sensor(Root, { SearchDistance = 6, SensorMode = Enum.SensorMode.Ladder })
	return Root, Made, Moves
end

-- (moving towards the truss is what climbs it)
local Up = { MovingDirection = Vector3.new(0, 0, -1), BaseMoveSpeed = 8 }
-- docs: https://create.roblox.com/docs/reference/engine/classes/ClimbController#MoveMaxForce: "The maximum force used by the climbing "motor" to move the ControllerManager.RootPart or keep it stationary."
local Root, Manager = Climber(0, Up, { MoveMaxForce = 100000 })
local Weak = Climber(20, Up, { MoveMaxForce = 0 })
-- docs: https://create.roblox.com/docs/reference/engine/classes/ClimbController#AccelerationTime: "This property currently has no runtime effect."
local Ramped = Climber(40, Up, { MoveMaxForce = 100000, AccelerationTime = 10 })
-- docs: https://create.roblox.com/docs/reference/engine/classes/ClimbController: "if the manager has no climb sensor detecting a surface, the controller has no effect."
local Blind, BlindManager = Climber(60, Up, { MoveMaxForce = 100000 })
BlindManager.ClimbSensor = nil
Simulate(0.5)
print("climbs at", Near(Root.AssemblyLinearVelocity.Y, 8), "AccelerationTime 10:", Near(Ramped.AssemblyLinearVelocity.Y, 8))
print("MoveMaxForce 0 falls:", Weak.AssemblyLinearVelocity.Y < -50, "without a ClimbSensor falls:", Blind.AssemblyLinearVelocity.Y < -50)
Manager.MovingDirection = Vector3.zero
Simulate(0.5)
local Height = Root.Position.Y
Simulate(0.5)
print("stationary:", math.abs(Root.Position.Y - Height) < 0.05)
