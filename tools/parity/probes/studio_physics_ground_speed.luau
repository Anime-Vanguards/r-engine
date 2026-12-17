-- parity: physics=on
-- How a GroundController speeds up and slows down, as a share of Gravity, on floors of several frictions, and how it walks on a slope and stands on a moving floor.
local function Wait(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
local function Num(Value, Digits)
	local Text = string.format("%." .. (Digits or 2) .. "f", Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local function Vec(Value, Digits)
	return Num(Value.X, Digits) .. " " .. Num(Value.Y, Digits) .. " " .. Num(Value.Z, Digits)
end
local function Block(Place, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Made.CFrame = if typeof(Place) == "CFrame" then Place else CFrame.new(Place)
	Made.Anchored = Anchored ~= false
	Made.Parent = workspace
	return Made
end
-- a root of 2 x 2 x 1 (mass 4) moved by a manager with one controller and the sensor it needs
local function Rig(Class, Place, Manager, Controller, Size)
	local Model, Root = Instance.new("Model"), Block(Place, Size or Vector3.new(2, 2, 1), false)
	Root.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Root.Parent = Model
	Model.PrimaryPart = Root
	local Made, Moves, Finds = Instance.new("ControllerManager"), Instance.new(Class), Instance.new("ControllerPartSensor")
	Finds.SensorMode = if Class == "ClimbController" then Enum.SensorMode.Ladder else Enum.SensorMode.Floor
	Finds.SearchDistance = 10
	Finds.Parent = Root
	for Name, Value in Controller or {} do
		Moves[Name] = Value
	end
	Moves.Parent = Made
	Made.RootPart, Made.ActiveController = Root, Moves
	if Class == "ClimbController" then
		Made.ClimbSensor = Finds
	else
		Made.GroundSensor = Finds
	end
	Made.FacingDirection = -Vector3.zAxis
	for Name, Value in Manager or {} do
		Made[Name] = Value
	end
	Made.Parent = Model
	Model.Parent = workspace
	return Root, Made, Moves, Finds
end
local function Near(Value, Step)
	local Text = string.format("%g", math.round(Value / Step) * Step)
	return if tonumber(Text) == 0 then "0" else Text
end

local Row = 0
local function Walk(Friction, Controller, Change)
	Row += 1
	local Floor = Block(CFrame.new(0, 99, Row * 40), Vector3.new(2000, 2, 30))
	Floor.CustomPhysicalProperties = PhysicalProperties.new(1, Friction, 0)
	if Change then
		Change(Floor)
	end
	Controller.GroundOffset = 2
	local Root, Manager = Rig("GroundController", Floor.CFrame * CFrame.new(0, 4, 0).Position, { BaseMoveSpeed = 200 }, Controller)
	Wait(1)
	return Root, Manager
end
for _, Case in { { 0.4, {} }, { 1, {} }, { 0.3, { Friction = 1.2 } }, { 1, { Friction = 0.6, FrictionWeight = 3 } }, { 0, { Friction = 0 } } } do
	local Root, Manager = Walk(Case[1], Case[2])
	local Text = `a floor of Friction {Case[1]}, Friction {Case[2].Friction} FrictionWeight {Case[2].FrictionWeight}`
	Manager.MovingDirection = Vector3.xAxis
	Wait(0.04)
	local Speed = Root.AssemblyLinearVelocity.X
	local Time = Wait(0.2)
	local Gain = (Root.AssemblyLinearVelocity.X - Speed) / Time / workspace.Gravity
	Wait(2)
	Manager.MovingDirection = Vector3.zero
	Wait(0.02)
	Speed = Root.AssemblyLinearVelocity.X
	Time = Wait(0.05)
	print(`{Text}: speeds up by {Near(Gain, 0.05)} of Gravity, slows down by {Near((Speed - Root.AssemblyLinearVelocity.X) / Time / workspace.Gravity, 0.05)}`)
	Root.Anchored = true
end
for _, Factor in { 1, 0.5 } do
	local Root, Manager = Walk(0.3, { AccelerationTime = 1, DecelerationTime = 2, MoveSpeedFactor = Factor })
	Manager.BaseMoveSpeed = 60
	Manager.MovingDirection = Vector3.xAxis
	Wait(0.1)
	local Speed = Root.AssemblyLinearVelocity.X
	local Time = Wait(0.3)
	print(`BaseMoveSpeed 60 MoveSpeedFactor {Factor} AccelerationTime 1: speeds up by {Near((Root.AssemblyLinearVelocity.X - Speed) / Time, 5)}`)
	Wait(2)
	print(`walks at {Num(Root.AssemblyLinearVelocity.X, 1)}`)
	Manager.MovingDirection = Vector3.zero
	Wait(0.1)
	Speed = Root.AssemblyLinearVelocity.X
	Time = Wait(0.3)
	print(`DecelerationTime 2: slows down by {Near((Speed - Root.AssemblyLinearVelocity.X) / Time, 5)}`)
	Root.Anchored = true
end
for _, Degrees in { 20, -20 } do
	local Root, Manager = Walk(1, {}, function(Floor)
		Floor.CFrame *= CFrame.Angles(0, 0, math.rad(Degrees))
	end)
	Manager.BaseMoveSpeed = 10
	Manager.MovingDirection = Vector3.xAxis
	Wait(1)
	print(`on a slope of {Degrees} degrees at 10: {Vec(Root.AssemblyLinearVelocity, 1)}`)
	Root.Anchored = true
end
do
	local Root = Walk(1, {}, function(Floor)
		Floor.AssemblyLinearVelocity = Vector3.new(5, 0, 0)
	end)
	Wait(1)
	print(`standing on a floor that moves at 5: {Vec(Root.AssemblyLinearVelocity, 1)}`)
end
print("done")
