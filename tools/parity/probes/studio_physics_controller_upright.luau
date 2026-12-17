-- parity: physics=on
-- How a GroundController and an AirController bring a root that leans 60 degrees upright: what BalanceSpeed, BalanceMaxTorque and BalanceRigidityEnabled allow. The root is 2 x 2 x 1 with a mass of 4; no gravity.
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
Block(Vector3.new(0, 99, 0), Vector3.new(4000, 2, 4000))
local Column = 0
local function Leaning(Class, Controller)
	Column += 1
	return (Rig(Class, CFrame.new(Column * 50, if Class == "GroundController" then 104 else 150, 0) * CFrame.Angles(0, 0, math.rad(60)), nil, Controller))
end
for _, Speed in { 1, 2, 5 } do
	local Root = Leaning("AirController", { BalanceSpeed = Speed })
	local Top = Most(Root, 4)
	print(`AirController BalanceSpeed {Speed}: turns at most {Num(Top, 1)}, leans {Lean(Root)} degrees after 4 seconds`)
	Root.Anchored = true
end
for _, Torque in { 12, 20 } do
	local Root = Leaning("AirController", { BalanceMaxTorque = Torque })
	Wait(0.05)
	print(`AirController BalanceMaxTorque {Torque}: turns faster by {Near(Gain(Root, 0.3), 1.5)} each second`)
	Root.Anchored = true
end
for _, Class in { "GroundController", "AirController" } do
	local Root = Leaning(Class, {})
	Wait(1)
	print(`{Class}: leans {Lean(Root)} degrees after a second`)
	Root.Anchored = true
	Root = Leaning(Class, { BalanceMaxTorque = 0 })
	Wait(1)
	print(`{Class} BalanceMaxTorque 0: leans {Lean(Root)} degrees after a second`)
	Root.Anchored = true
	Root = Leaning(Class, { BalanceSpeed = 0 })
	Wait(1)
	print(`{Class} BalanceSpeed 0: leans {Lean(Root)} degrees after a second`)
	Root.Anchored = true
	Root = Leaning(Class, { BalanceRigidityEnabled = true, BalanceMaxTorque = 0, BalanceSpeed = 0 })
	Wait(0.5)
	print(`{Class} BalanceRigidityEnabled, BalanceMaxTorque 0 and BalanceSpeed 0: leans {Lean(Root)} degrees after half a second`)
	Root.Anchored = true
end
print("done")
