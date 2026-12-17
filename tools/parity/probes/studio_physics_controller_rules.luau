-- parity: physics=on
-- Which controllers read Active, what a GroundController does without a GroundSensor and how far down it finds a floor, whether a ClimbController turns its root to a truss, when an AirController turns to FacingDirection, and a turned Ladder sensor's HitNormal.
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
local function Sensor(Place, Mode, Distance, Size)
	local Root = Block(Place, Size or Vector3.new(2, 2, 1))
	local Made = Instance.new("ControllerPartSensor")
	Made.SensorMode = Mode
	Made.SearchDistance = Distance
	Made.UpdateType = Enum.SensorUpdateType.OnRead
	Made.Parent = Root
	return Made, Root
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
local function Near(Value, Step)
	local Text = string.format("%g", math.round(Value / Step) * Step)
	return if tonumber(Text) == 0 then "0" else Text
end
Block(Vector3.new(0, 99, 0), Vector3.new(4000, 2, 4000))
local Column = 0
local function Spot(Height)
	Column += 1
	return Vector3.new(Column * 40, Height, 0)
end
local function Flags(Manager)
	local Out = {}
	for _, Class in { "GroundController", "AirController", "ClimbController", "SwimController" } do
		local Found = Manager:FindFirstChildOfClass(Class)
		if Found then
			table.insert(Out, `{Class} {Found.Active}`)
		end
	end
	return table.concat(Out, ", ")
end
local function Add(Manager, Class)
	local Made = Instance.new(Class)
	Made.Parent = Manager
	return Made
end

-- Active
do
	local Root, Manager, Ground = Rig("GroundController", Spot(103), nil, { GroundOffset = 2 })
	Add(Manager, "AirController")
	Add(Manager, "SwimController")
	Add(Manager, "ClimbController")
	Wait(0.3)
	print(`a GroundController active on a floor, the others never activated: {Flags(Manager)}`)
	Manager.ActiveController = nil
	Wait(0.3)
	print(`ActiveController nil: {Flags(Manager)}`)
	Root.Anchored = true
end
do
	workspace.Gravity = 0
	local Root, Manager, Air = Rig("AirController", Spot(300))
	local Swim = Add(Manager, "SwimController")
	Wait(0.3)
	print(`an AirController active: {Flags(Manager)}`)
	Manager.ActiveController = Swim
	Wait(0.3)
	print(`then a SwimController: {Flags(Manager)}`)
	Manager.ActiveController = nil
	Wait(0.3)
	print(`then nil: {Flags(Manager)}`)
	Manager.ActiveController = Swim
	Wait(0.3)
	print(`then the SwimController again: {Flags(Manager)}`)
	Manager.RootPart = nil
	Wait(0.3)
	print(`then no RootPart: {Flags(Manager)}`)
	Manager.RootPart = Root
	Air.Parent = nil
	Wait(0.3)
	print(`the AirController out of the manager: Active {Air.Active}`)
	Root.Anchored = true
	local Lone = Instance.new("ControllerManager")
	local Second = Add(Lone, "AirController")
	Lone.Parent = workspace
	Wait(0.3)
	print(`an AirController in a manager with no RootPart and no ActiveController: Active {Second.Active}`)
	Lone.ActiveController = Second
	Wait(0.3)
	print(`as its ActiveController: Active {Second.Active}`)
	workspace.Gravity = 196.2
end

-- a GroundController without a GroundSensor
for _, Case in { { "no sensor at all", 5 }, { "a ControllerPartSensor in its root that the manager doesn't name", 5 }, { "no sensor at all", 2 } } do
	local Root, Manager, Ground, Finds = Rig("GroundController", Spot(104), nil, { GroundOffset = Case[2] })
	Root.CanCollide = false
	Manager.GroundSensor = nil
	if Case[1] == "no sensor at all" then
		Finds:Destroy()
	end
	Wait(1)
	print(`a GroundController, GroundOffset {Case[2]}, {Case[1]}, its root 4 over a floor and passing through parts: Active {Ground.Active}, {if Root.Position.Y < 90 then "falls through the floor" else "its bottom " .. Num(Root.Position.Y - 101, 2) .. " over the floor"}`)
	Root.Anchored = true
end

-- a ClimbController and a root turned from its truss
for _, Degrees in { 0, 10, 20, 40 } do
	local Place = Spot(330)
	Truss(Place + Vector3.new(0, 0, -3), 80)
	local Root, Manager, Climb = Rig("ClimbController", CFrame.new(Place + Vector3.new(0, 0, -0.5)) * CFrame.Angles(0, math.rad(Degrees), 0), { BaseMoveSpeed = 8, MovingDirection = -Vector3.zAxis })
	Wait(1)
	local Look = Root.CFrame.LookVector
	local Speed = Root.AssemblyLinearVelocity
	print(`a ClimbController, its root turned {Degrees} degrees from the truss: Active {Climb.Active}, {if Climb.Active then "velocity " .. Vec(Speed, 1) else "falling, its level velocity " .. Num(Speed.X, 1) .. " " .. Num(Speed.Z, 1)}, turned {Num(math.deg(math.atan2(-Look.X, -Look.Z)), 0)} degrees after a second`)
	Root.Anchored = true
end
do
	local Place = Spot(330)
	Truss(Place + Vector3.new(0, 0, -3), 80)
	local Root, Manager, Climb = Rig("ClimbController", Place + Vector3.new(0, 0, -0.5), { BaseMoveSpeed = 8 })
	Wait(0.5)
	Root.AssemblyAngularVelocity = Vector3.new(0, 3, 0)
	Wait(0.5)
	print(`a ClimbController, its root set spinning at 3 about Y: Active {Climb.Active}, spins at {Num(Root.AssemblyAngularVelocity.Magnitude, 1)} half a second later`)
	Root.Anchored = true
end

-- an AirController and FacingDirection
workspace.Gravity = 0
for _, Moving in { Vector3.zero, Vector3.new(0, 0, -0.01), Vector3.new(0, 0.01, 0) } do
	local Root, Manager = Rig("AirController", Spot(300), { BaseTurnSpeed = 2, MovingDirection = Moving, FacingDirection = Vector3.xAxis })
	Wait(3)
	print(`an AirController, MovingDirection {Vec(Moving, 2)}, FacingDirection X from the start: looks along {Vec(Root.CFrame.LookVector, 1)} after 3 seconds`)
	Root.Anchored = true
end
for _, Keeps in { true, false } do
	local Root, Manager = Rig("AirController", Spot(300), { BaseTurnSpeed = 1, MovingDirection = Vector3.new(0, 0, -0.01), FacingDirection = Vector3.xAxis }, { MaintainAngularMomentum = Keeps })
	Wait(0.5)
	local Before = Num(Root.AssemblyAngularVelocity.Magnitude, 1)
	Manager.MovingDirection = Vector3.zero
	Wait(0.5)
	print(`an AirController turning at {Before}, MaintainAngularMomentum {Keeps}, MovingDirection then 0: turns at {Num(Root.AssemblyAngularVelocity.Magnitude, 1)} half a second later`)
	Root.Anchored = true
end
workspace.Gravity = 196.2

-- how far down a GroundController without a GroundSensor finds its floor (no gravity: nothing moves)
workspace.Gravity = 0
for _, Offset in { 2, 5 } do
	local Found = {}
	for _, Height in { 1, 3, 6, 10, 20, 40, 100 } do
		local Root, Manager, Ground, Finds = Rig("GroundController", Spot(101 + Height), nil, { GroundOffset = Offset })
		Root.CanCollide = false
		Manager.GroundSensor = nil
		Finds:Destroy()
		table.insert(Found, { Height, Ground, Root })
	end
	Wait(0.3)
	local Out = {}
	for _, Entry in Found do
		table.insert(Out, `{Entry[1]} {Entry[2].Active}`)
		Entry[3].Anchored = true
	end
	print(`a GroundController without a GroundSensor, GroundOffset {Offset}, no gravity: Active with its root's bottom this far over a floor: {table.concat(Out, ", ")}`)
end
workspace.Gravity = 196.2

-- what a Ladder sensor's HitNormal is on a root turned from its truss
for _, Degrees in { 0, 10, 30 } do
	local Place = Spot(330)
	Truss(Place + Vector3.new(0, 0, -3), 80)
	local Made, Root = Sensor(CFrame.new(Place) * CFrame.Angles(0, math.rad(Degrees), 0), Enum.SensorMode.Ladder, 10)
	Wait(0.1)
	print(`a Ladder sensor on a root turned {Degrees} degrees from a truss: found {Made.SensedPart ~= nil}, HitNormal {Vec(Made.HitNormal, 3)}{if Made.SensedPart then ", its hit " .. Vec(Made.HitFrame.Position - Place, 2) .. " from the root" else ""}`)
end
print("done")
