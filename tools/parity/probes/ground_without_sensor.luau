-- parity: physics=on
-- Where a GroundController whose manager names no GroundSensor finds a floor by itself (world/physics/controllers.rs): how far down by its root's height and GroundOffset, how wide it looks, which way under a turned root or another
-- UpDirection, and what counts as a floor. No gravity. 1 is Active, 0 is not.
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
Block(Vector3.new(0, 99, 0), Vector3.new(2048, 2, 2048))
local function Try(Label, Cases)
	local Made = {}
	for At, Case in Cases do
		local Size = Case.Size or Vector3.new(2, 2, 1)
		local Root, Manager, Ground, Finds = Rig("GroundController", Case.At, Case.Manager, { GroundOffset = Case.Offset or 3 }, Size)
		if Case.Turn then
			Root.CFrame = CFrame.new(Case.At) * Case.Turn
		end
		Root.CanCollide = false
		Manager.GroundSensor = nil
		if Case.Keep then
			Finds.SearchDistance = Case.Keep
		else
			Finds:Destroy()
		end
		Made[At] = { Name = Case.Name, Ground = Ground, Root = Root, From = Root.Position }
	end
	Wait(0.1)
	local Said = {}
	for At, Entry in Made do
		Said[At] = `{Entry.Name}={if Entry.Ground.Active then 1 else 0}`
		Entry.Root.Anchored = true
		Entry.Root.Parent.Parent = nil
	end
	print(Label, table.concat(Said, " "))
end
local Cases
-- how far under the root: its bottom from 1.4 x GroundOffset + 0.2 x its height, less and more
for _, Tall in { 1, 2, 4, 6 } do
	for _, Offset in { 0, 1, 3 } do
		Cases = {}
		for _, More in { -0.3, -0.2, -0.1, -0.05, -0.02, 0.02, 0.05, 0.1, 0.2, 0.3 } do
			table.insert(Cases, { Name = Num(More), Offset = Offset, Size = Vector3.new(2, Tall, 1), At = Vector3.new(#Cases * 20 - 100, 100 + Tall / 2 + 1.4 * Offset + 0.2 * Tall + More, Tall * 40) })
		end
		Try(`a root {Tall} tall, GroundOffset {Offset}, its bottom off 1.4 x that + 0.2 x its height by`, Cases)
	end
end
-- a post 0.2 wide under a root 2 x 2 x 1, this far from its middle, its top 3 under the root's bottom
for _, Axis in { "X", "Z" } do
	Cases = {}
	for _, Off in { 0, 0.05, 0.15, 0.25, 0.45, 0.55, 0.75, 0.95, 1.05, 1.15 } do
		local Place = Vector3.new(#Cases * 20 - 100, 500, if Axis == "X" then 0 else 40)
		Block(Place + (if Axis == "X" then Vector3.new(Off, 0, 0) else Vector3.new(0, 0, Off)), Vector3.new(0.2, 2, 0.2))
		table.insert(Cases, { Name = Num(Off), At = Place + Vector3.new(0, 5, 0) })
	end
	Try(`a post off along {Axis}`, Cases)
end
-- a turned root: its centre this far over a floor, GroundOffset 3 (1.4 x 4 = 5.6)
for _, Turn in { 30, 60, 90 } do
	Cases = {}
	for _, High in { 2, 3, 4, 5, 5.5, 5.7, 6, 7, 8, 11 } do
		table.insert(Cases, { Name = Num(High), At = Vector3.new(#Cases * 20 - 100, 100 + High, 400 + Turn), Turn = CFrame.Angles(0, 0, math.rad(Turn)) })
	end
	Try(`a root turned {Turn} about Z, its centre this high`, Cases)
end
Cases = {}
for _, High in { 2, 3, 4, 5, 5.5, 5.7, 6, 7, 8 } do
	table.insert(Cases, { Name = Num(High), At = Vector3.new(#Cases * 20 - 100, 100 + High, 600), Manager = { UpDirection = Vector3.new(0.6, 0.8, 0) } })
end
Try("UpDirection 0.6 0.8 0, its centre this high", Cases)
-- what counts as a floor, 3 under the root's bottom
Cases = {}
for _, Kind in { "plain", "CanCollide", "CanQuery", "CanTouch", "clear", "loose" } do
	local Place = Vector3.new(#Cases * 20 - 100, 600, 0)
	local Under = Block(Place, Vector3.new(8, 2, 8))
	if Kind == "clear" then
		Under.Transparency = 1
	elseif Kind == "loose" then
		Under.Anchored = false
	elseif Kind ~= "plain" then
		if Kind == "CanQuery" then
			Under.CanCollide = false
		end
		Under[Kind] = false
	end
	table.insert(Cases, { Name = Kind, At = Place + Vector3.new(0, 5, 0) })
end
Try("a floor", Cases)
-- a sensor in the root that the manager does not name
Cases = {}
for _, High in { 1, 3, 4, 5, 6, 8 } do
	table.insert(Cases, { Name = Num(High), At = Vector3.new(#Cases * 20 - 100, 101 + High, 700), Keep = 10 })
end
Try("a sensor of SearchDistance 10 the manager does not name, the root's bottom this high", Cases)
print("done")
