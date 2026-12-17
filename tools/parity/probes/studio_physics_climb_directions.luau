-- parity: physics=on
-- Which way a ClimbController moves its root for each MovingDirection, in front of a truss along -Z, facing it and turned from it.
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
local function Truss(Place, Height)
	local Made = Instance.new("TrussPart")
	Made.Size = Vector3.new(2, Height, 2)
	Made.CFrame = CFrame.new(Place)
	Made.Anchored = true
	Made.Parent = workspace
	return Made
end
local Column = 0
for _, Facing in { -Vector3.zAxis, Vector3.new(0.3, 0, -1).Unit } do
	for _, Moving in { Vector3.zero, -Vector3.zAxis, Vector3.zAxis, Vector3.xAxis, -Vector3.xAxis, Vector3.yAxis, -Vector3.yAxis, Vector3.new(0, 0.5, -0.5), Vector3.new(0.5, 0, -0.5), Vector3.new(0, 0, -0.5) } do
		Column += 1
		Truss(Vector3.new(Column * 20, 330, -3), 80)
		local Root, Manager, Moves = Rig("ClimbController", Vector3.new(Column * 20, 330, -0.5), { BaseMoveSpeed = 8, FacingDirection = Facing, MovingDirection = Moving })
		Wait(0.3)
		local Speed = Root.AssemblyLinearVelocity
		print(`facing {Vec(Facing, 1)}, MovingDirection {Vec(Moving, 1)}: {if Moves.Active then "climbs at " .. Vec(Speed, 1) else "leaves the truss at " .. Num(Speed.X, 1) .. " along X"}`)
		Root.Anchored = true
	end
end
for _, Change in { { MoveSpeedFactor = 0.5 }, { MoveMaxForce = 0 }, { MoveMaxForce = 500 }, { MoveMaxForce = 1000 }, { AccelerationTime = 5 } } do
	Column += 1
	Truss(Vector3.new(Column * 20, 330, -3), 80)
	local Root = Rig("ClimbController", Vector3.new(Column * 20, 330, -0.5), { BaseMoveSpeed = 8, MovingDirection = -Vector3.zAxis }, Change)
	Wait(0.3)
	local Name, Value = next(Change)
	print(`{Name} {Value}: {if Root.AssemblyLinearVelocity.Y < -5 then "falls" else "velocity " .. Vec(Root.AssemblyLinearVelocity, 1)}`)
	Root.Anchored = true
end
do
	Column += 1
	Truss(Vector3.new(Column * 20, 330, -3), 80)
	local Root = Rig("ClimbController", Vector3.new(Column * 20, 330, -0.5), { BaseMoveSpeed = 8, FacingDirection = Vector3.xAxis })
	Wait(1)
	print(`FacingDirection X on a truss along -Z: looks along {Vec(Root.CFrame.LookVector, 1)}`)
	Root.Anchored = true
end
print("done")
