-- parity: physics=on
-- Where a SwimController turns its root for each FacingDirection, from upright and from lying along -Z, how it moves, and what PitchSpeedFactor allows. No gravity unless a line names it.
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

workspace.Gravity = 0
local Column = 0
local function Swimmer(Manager, Controller)
	Column += 1
	return Rig("SwimController", Vector3.new(Column * 50, 400, 0), Manager, Controller)
end
local function Pose(Root)
	return `looks along {Vec(Root.CFrame.LookVector, 1)} with its top along {Vec(Root.CFrame.UpVector, 1)}`
end
for _, Facing in { -Vector3.zAxis, Vector3.yAxis, Vector3.new(0, 0.6, -0.8), Vector3.new(0, -0.6, -0.8), Vector3.xAxis, Vector3.new(0.6, 0.8, 0), Vector3.zAxis } do
	local Root = Swimmer({ FacingDirection = Facing })
	Wait(3)
	print(`upright, FacingDirection {Vec(Facing, 1)}: {Pose(Root)}`)
	Root.Anchored = true
end
for _, Facing in { Vector3.xAxis, -Vector3.xAxis, Vector3.new(0, 0.8, -0.6), Vector3.yAxis, Vector3.new(0.6, 0, -0.8) } do
	local Root, Manager = Swimmer()
	Wait(2)
	Manager.FacingDirection = Facing
	Wait(4)
	print(`lying along -Z, FacingDirection {Vec(Facing, 1)}: {Pose(Root)}`)
	Root.Anchored = true
end
for _, Case in { { 8, 0.1 }, { 4, 0.25 }, { 8, 0 } } do
	local Root, Manager = Swimmer({ BaseTurnSpeed = Case[1] }, { PitchSpeedFactor = Case[2] })
	Wait(0.1)
	Root.CFrame = CFrame.new(Root.Position) * CFrame.Angles(math.rad(-90), 0, 0)
	Root.AssemblyAngularVelocity = Vector3.zero
	Manager.FacingDirection = Vector3.new(0, 0.8, -0.6)
	local Top = Most(Root, 0.5)
	Wait(6)
	print(`BaseTurnSpeed {Case[1]} PitchSpeedFactor {Case[2]}: turns at most {Num(Top, 1)}, then {Pose(Root)}`)
	Root.Anchored = true
end
for _, Gravity in { 0, 196.2 } do
	workspace.Gravity = Gravity
	for _, Moving in { Vector3.yAxis, -Vector3.zAxis, Vector3.new(0.5, 0.5, 0), Vector3.new(0, -1, 0), Vector3.new(0.3, 0, 0) } do
		local Root = Swimmer({ BaseMoveSpeed = 8, MovingDirection = Moving })
		Wait(1)
		print(`Gravity {Gravity}, MovingDirection {Vec(Moving, 1)}: velocity {Vec(Root.AssemblyLinearVelocity, 1)}`)
		Root.Anchored = true
	end
	local Root = Swimmer({ BaseMoveSpeed = 8 })
	Wait(1)
	print(`Gravity {Gravity}, no MovingDirection: {if Root.AssemblyLinearVelocity.Y < -50 then "falls" else "velocity " .. Vec(Root.AssemblyLinearVelocity, 1)}`)
	Root.Anchored = true
end
print("done")
