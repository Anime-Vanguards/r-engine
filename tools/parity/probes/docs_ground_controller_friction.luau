-- parity: physics=on
-- GroundController.Friction and FrictionWeight: without friction the root cannot start, and the weight says how much
-- the floor's own counts.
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

Floor(Vector3.new(0, 299, 0), Vector3.new(400, 2, 80), 0)
local Walk = { BaseMoveSpeed = 20, MovingDirection = Vector3.xAxis }
local function Speed(Row, Friction, Weight)
	return Walker(Vector3.new(0, 305, Row * 10), Walk, { GroundOffset = 5, AccelerationTime = 0, Friction = Friction, FrictionWeight = Weight })
end
-- (on a floor of friction 0 and weight 1)
local None, Full, Light = Speed(0, 0, 1), Speed(1, 2, 100), Speed(2, 0.1, 1)
Simulate(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/GroundController#Friction: "Determines how much force is available for locomotion or to keep the character stationary on slopes."
print("Friction 0 moves:", None.AssemblyLinearVelocity.X > 0.1, "2 moves:", Full.AssemblyLinearVelocity.X > 19)
-- docs: https://create.roblox.com/docs/reference/engine/classes/GroundController#FrictionWeight: "Higher values mean more of a part's Friction will be used."
local Heavy = Speed(3, 0.1, 100)
Light:PivotTo(CFrame.new(0, 305, -20))
Light.AssemblyLinearVelocity = Vector3.zero
Simulate(0.4)
print("FrictionWeight 100 speeds up more than 1:", Heavy.AssemblyLinearVelocity.X > Light.AssemblyLinearVelocity.X * 1.5)
