-- parity: physics=on
-- ClimbController: BalanceMaxTorque at up to BalanceSpeed turns a leaning root upright, along its sensor's HitNormal.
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

-- (the roots lean 20 degrees to their side, facing their truss)
local Turned = CFrame.Angles(0, 0, math.rad(20))
-- docs: https://create.roblox.com/docs/reference/engine/classes/ClimbController#BalanceMaxTorque: "The maximum torque used to keep the ControllerManager.RootPart aligned upright and aligned to the ControllerManager.ClimbSensor.HitNormal."
local Full, FullManager = Climber(0, nil, { MoveMaxForce = 100000, BalanceMaxTorque = 100000, BalanceSpeed = 10 }, Turned)
local None = Climber(20, nil, { MoveMaxForce = 100000, BalanceMaxTorque = 0, BalanceSpeed = 10 }, Turned)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ClimbController#BalanceSpeed: "The maximum angular speed used to align the ControllerManager.RootPart upright and aligned to the ControllerManager.ClimbSensor.HitNormal."
local Slow = Climber(40, nil, { MoveMaxForce = 100000, BalanceMaxTorque = 100000, BalanceSpeed = 0.25 }, Turned)
Simulate(0.7)
print("BalanceSpeed 0.25 turns at", Near(Slow.AssemblyAngularVelocity.Magnitude, 0.25))
Simulate(0.3)
print("upright:", Full.CFrame.UpVector.Y > 0.999, "along its sensor's HitNormal:", Full.CFrame.LookVector:Dot(-FullManager.ClimbSensor.HitNormal) > 0.999)
print("BalanceMaxTorque 0 upright:", None.CFrame.UpVector.Y > 0.99)
