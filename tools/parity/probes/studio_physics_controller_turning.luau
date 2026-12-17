-- parity: physics=on
-- How fast a GroundController and an AirController turn their root to a new FacingDirection, and what TurnMaxTorque allows. The root is 2 x 2 x 1 with a mass of 4.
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
-- the fastest the root turns over some seconds
local function Most(Root, Seconds)
	local Time, Top = 0, 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
		Top = math.max(Top, Root.AssemblyAngularVelocity.Magnitude)
	end
	return Top
end
-- how much faster the root turns each second, over some seconds
local function Gain(Root, Seconds)
	local Speed = Root.AssemblyAngularVelocity.Magnitude
	local Time = Wait(Seconds)
	return (Root.AssemblyAngularVelocity.Magnitude - Speed) / Time
end
local function Lean(Root)
	return Num(math.deg(Root.CFrame.UpVector:Angle(Vector3.yAxis)), 0)
end

local Column = 0
Block(Vector3.new(0, 99, 0), Vector3.new(4000, 2, 4000))
for _, Case in { { 2, 1 }, { 4, 1 }, { 8, 1 }, { 16, 1 }, { 4, 2 }, { 8, 0.5 }, { 8, 0 } } do
	Column += 1
	local Root, Manager = Rig("GroundController", Vector3.new(Column * 50, 103, 0), { BaseTurnSpeed = Case[1] }, { TurnSpeedFactor = Case[2], GroundOffset = 2 })
	Wait(1)
	Manager.FacingDirection = Vector3.xAxis
	local Top = Most(Root, 3)
	print(`GroundController BaseTurnSpeed {Case[1]} TurnSpeedFactor {Case[2]}: turns at most {Num(Top, 1)} and ends looking along {Vec(Root.CFrame.LookVector, 1)}`)
	Root.Anchored = true
end
workspace.Gravity = 0
for _, Case in { { 2, 1 }, { 4, 1 }, { 8, 1 }, { 4, 2 }, { 8, 0.5 }, { 8, 0 } } do
	Column += 1
	local Root, Manager = Rig("AirController", Vector3.new(Column * 50, 300, 0), { BaseTurnSpeed = Case[1], MovingDirection = Vector3.new(0, 0, -0.01) }, { TurnSpeedFactor = Case[2] })
	Wait(0.3)
	Manager.FacingDirection = Vector3.xAxis
	local Top = Most(Root, 3)
	print(`AirController BaseTurnSpeed {Case[1]} TurnSpeedFactor {Case[2]}: turns at most {Num(Top, 1)} and ends looking along {Vec(Root.CFrame.LookVector, 1)}`)
	Root.Anchored = true
end
for _, Torque in { 10, 20 } do
	Column += 1
	local Root, Manager = Rig("AirController", Vector3.new(Column * 50, 300, 0), { BaseTurnSpeed = 100, MovingDirection = Vector3.new(0, 0, -0.01) }, { TurnMaxTorque = Torque })
	Wait(0.3)
	Manager.FacingDirection = Vector3.xAxis
	Wait(0.05)
	print(`AirController TurnMaxTorque {Torque}: turns faster by {Near(Gain(Root, 0.3), 3)} each second`)
	Wait(3)
	print(`and ends looking along {Vec(Root.CFrame.LookVector, 1)}`)
	Root.Anchored = true
end
do
	Column += 1
	local Root, Manager = Rig("AirController", Vector3.new(Column * 50, 300, 0), { MovingDirection = Vector3.new(0, 0, -0.01) }, { TurnMaxTorque = 0 })
	Wait(0.3)
	Manager.FacingDirection = Vector3.xAxis
	print(`AirController TurnMaxTorque 0: turns at most {Num(Most(Root, 1), 1)} and ends looking along {Vec(Root.CFrame.LookVector, 1)}`)
	Root.Anchored = true
end
print("done")
