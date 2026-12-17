-- parity: physics=on
-- How an AirController speeds its root up with MoveMaxForce, and what MaintainLinearMomentum keeps.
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

workspace.Gravity = 0
local Column = 0
for _, Force in { 100, 400, 1000 } do
	Column += 1
	local Root, Manager = Rig("AirController", Vector3.new(Column * 20, 300, 0), { BaseMoveSpeed = 1000 }, { MoveMaxForce = Force })
	Wait(0.2)
	Manager.MovingDirection = Vector3.xAxis
	Wait(0.04)
	local Speed = Root.AssemblyLinearVelocity.X
	local Time = Wait(0.2)
	print(`MoveMaxForce {Force} on a mass of 4: speeds up by {Near((Root.AssemblyLinearVelocity.X - Speed) / Time, 5)}`)
	Root.Anchored = true
end
for _, Keeps in { true, false } do
	Column += 1
	local Root, Manager = Rig("AirController", Vector3.new(Column * 20, 300, 0), nil, { MaintainLinearMomentum = Keeps, MaintainAngularMomentum = Keeps })
	Wait(0.2)
	Root.AssemblyLinearVelocity = Vector3.new(0, 7, -10)
	Wait(1)
	print(`MaintainLinearMomentum {Keeps}: {Vec(Root.AssemblyLinearVelocity, 1)}`)
	Root.Anchored = true
	Column += 1
	Root, Manager = Rig("AirController", Vector3.new(Column * 20, 300, 0), { MovingDirection = Vector3.xAxis, BaseMoveSpeed = 5 }, { MaintainLinearMomentum = Keeps })
	Root.AssemblyLinearVelocity = Vector3.new(10, 0, -10)
	Wait(1)
	print(`MaintainLinearMomentum {Keeps} with MovingDirection X at 5: {Vec(Root.AssemblyLinearVelocity, 1)}`)
	Root.Anchored = true
end
print("done")
