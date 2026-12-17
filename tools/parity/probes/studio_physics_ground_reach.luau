-- parity: physics=on
-- How far under its root a GroundController without a GroundSensor finds a floor, for five GroundOffsets, and for roots of two sizes. No gravity; nothing moves.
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
workspace.Gravity = 0
Block(Vector3.new(0, 99, 0), Vector3.new(8000, 2, 8000))
local Column = 0
local function Spot(Height)
	Column += 1
	return Vector3.new((Column % 100) * 30 - 1500, Height, (Column // 100) * 30 - 300)
end
for _, Size in { Vector3.new(2, 2, 1), Vector3.new(2, 4, 1) } do
	for _, Offset in { 0.5, 1, 2, 3, 5, 8 } do
		local Found = {}
		for Step = 1, 40 do
			local Height = Offset + (Step - 4) * 0.25
			if Height > 0 then
				local Root, Manager, Ground, Finds = Rig("GroundController", Spot(100 + Size.Y / 2 + Height), nil, { GroundOffset = Offset }, Size)
				Root.CanCollide = false
				Manager.GroundSensor = nil
				Finds:Destroy()
				table.insert(Found, { Height, Ground, Root })
			end
		end
		Wait(0.3)
		local First, Last
		for _, Entry in Found do
			if Entry[2].Active then
				First, Last = First or Entry[1], Entry[1]
			end
			Entry[3].Anchored = true
		end
		print(`a GroundController without a GroundSensor, GroundOffset {Offset}, a root {Size.X} x {Size.Y} x {Size.Z}, no gravity: Active with its root's bottom from {if First then Num(First, 2) else "nowhere"} to {if Last then Num(Last, 2) else "nowhere"} over a floor, of {Num(Found[1][1], 2)} to {Num(Found[#Found][1], 2)} in steps of 0.25`)
	end
end
print("done")
