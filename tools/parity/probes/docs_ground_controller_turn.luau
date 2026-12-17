-- parity: physics=on
-- GroundController: it turns to FacingDirection at BaseTurnSpeed times TurnSpeedFactor, and BalanceMaxTorque and
-- BalanceSpeed keep its root upright.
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
local Strong = { GroundOffset = 5, TurnSpeedFactor = 0.5, BalanceMaxTorque = 100000, BalanceSpeed = 10 }
local Root, Manager = Walker(Vector3.new(0, 305, 0), { FacingDirection = Vector3.new(1, 0, 0.01), BaseTurnSpeed = 2 }, Strong)
Simulate(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/GroundController#TurnSpeedFactor: "The value multiplied by the ControllerManager.BaseTurnSpeed to determine the final target angular velocity while this controller is active."
print("turns at", Near(Root.AssemblyAngularVelocity.Y, -1))
Simulate(3)
print("faces it:", Root.CFrame.LookVector:Dot(Manager.FacingDirection) > 0.999)
local Tilt = CFrame.Angles(0, 0, math.rad(80))
local Full = Walker(CFrame.new(20, 305, 0) * Tilt, nil, Strong)
-- docs: https://create.roblox.com/docs/reference/engine/classes/GroundController#BalanceMaxTorque: "The maximum torque used to keep the ControllerManager.RootPart aligned upright."
local None = Walker(CFrame.new(-20, 305, 0) * Tilt, nil, { GroundOffset = 5, BalanceMaxTorque = 0 })
-- docs: https://create.roblox.com/docs/reference/engine/classes/GroundController#BalanceSpeed: "The maximum angular speed used to align the ControllerManager.RootPart upright."
local Slow = Walker(CFrame.new(0, 305, 20) * Tilt, nil, { GroundOffset = 5, BalanceMaxTorque = 100000, BalanceSpeed = 0.5 })
Simulate(1)
print("BalanceSpeed 0.5 turns at", Near(Slow.AssemblyAngularVelocity.Magnitude, 0.5))
Simulate(1)
print("BalanceMaxTorque 100000 upright:", Full.CFrame.UpVector.Y > 0.999, "0 upright:", None.CFrame.UpVector.Y > 0.9)
