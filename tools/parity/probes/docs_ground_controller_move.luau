-- parity: physics=on
-- GroundController: MovingDirection times BaseMoveSpeed, reached linearly over AccelerationTime and lost over
-- DecelerationTime.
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

Floor(Vector3.new(0, 299, 0), Vector3.new(400, 2, 80), 2)
local Root, Manager = Walker(Vector3.new(0, 305, 0), { BaseMoveSpeed = 20 }, { GroundOffset = 5, AccelerationTime = 1, DecelerationTime = 0.5, Friction = 2, FrictionWeight = 100 })
Simulate(1)
Manager.MovingDirection = Vector3.xAxis
local Time = Simulate(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/GroundController#AccelerationTime: "Estimated time (in seconds) taken to reach the desired speed after walking input begins. The character will accelerate linearly at the computed rate"
print("halfway through AccelerationTime", math.abs(Root.AssemblyLinearVelocity.X - 20 * Time) < 1)
Simulate(1)
print("full speed", Near(Root.AssemblyLinearVelocity.X, 20))
Manager.MovingDirection = Vector3.zero
Time = Simulate(0.25)
-- docs: https://create.roblox.com/docs/reference/engine/classes/GroundController#DecelerationTime: "Estimated time (in seconds) taken to reach a complete stop from full speed after walking input ends."
print("halfway through DecelerationTime", math.abs(Root.AssemblyLinearVelocity.X - (20 - 40 * Time)) < 1)
Simulate(0.5)
print("stopped", Near(Root.AssemblyLinearVelocity.X, 0))
