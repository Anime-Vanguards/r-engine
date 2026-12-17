-- parity: physics=on
-- How high a GroundController holds its root over a floor whose top is at 100: started at, over and under GroundOffset, with roots of three heights, and one too heavy for StandForce.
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
Block(Vector3.new(0, 99, 0), Vector3.new(2000, 2, 400))
local Roots = {}
local function Hold(Text, Place, Controller, Size)
	local Root = Rig("GroundController", Place, nil, Controller, Size)
	table.insert(Roots, { Text, Root })
end
for Index, Case in { { 2, 3 }, { 2, 4 }, { 2, 2.5 }, { 2, 1.5 }, { 3, 5 }, { 3, 4 }, { 3, 3 }, { 1, 2 }, { 1, 3 }, { 0.5, 1.5 } } do
	Hold(`GroundOffset {Case[1]}, started {Case[2]} up`, Vector3.new(Index * 20, 100 + Case[2], 0), { GroundOffset = Case[1] })
end
Hold("GroundOffset 2, a root 4 high started 4 up", Vector3.new(0, 104, 40), { GroundOffset = 2 }, Vector3.new(2, 4, 1))
Hold("GroundOffset 2, a root 1 high started 2.5 up", Vector3.new(20, 102.5, 40), { GroundOffset = 2 }, Vector3.new(2, 1, 1))
Hold("GroundOffset 2, StandForce 500 under a weight of 785, started 3 up", Vector3.new(40, 103, 40), { GroundOffset = 2, StandForce = 500 })
Hold("GroundOffset 2, StandForce 1000 over a weight of 785, started 2 up", Vector3.new(60, 102, 40), { GroundOffset = 2, StandForce = 1000 })
Hold("GroundOffset 3, StandSpeed 1, started 2 up", Vector3.new(80, 102, 40), { GroundOffset = 3, StandSpeed = 1 })
Wait(0.5)
for _, Entry in Roots do
	print(`{Entry[1]}, half a second on: {Num(Entry[2].Position.Y - 100, 1)}`)
end
Wait(3)
for _, Entry in Roots do
	print(`{Entry[1]}: {Num(Entry[2].Position.Y - 100, 2)}`)
end
print("done")
