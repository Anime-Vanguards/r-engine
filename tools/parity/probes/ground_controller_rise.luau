-- How far down a GroundController without a GroundSensor keeps a floor it stands on, where it finds one again from far away, and how
-- its root is raised to GroundOffset, with a sensor and without one: how fast, what its velocity reads on the way and where it stops
-- (world/physics/controllers.rs, world/part_sensor.rs). 1 is Active, 0 is not.
-- parity: physics=on
local RunService = game:GetService("RunService")
local function Block(Place, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Made.CFrame = if typeof(Place) == "CFrame" then Place else CFrame.new(Place)
	Made.Anchored = Anchored ~= false
	Made.Parent = workspace
	return Made
end
workspace.Gravity = 0
Block(Vector3.new(0, 99, 0), Vector3.new(2048, 2, 2048))
local function Rig(Place, Offset, Sensor, Tall)
	local Model, Root = Instance.new("Model"), Block(Place, Vector3.new(2, Tall or 2, 1), false)
	Root.Parent = Model
	Root.CanCollide = false
	Model.PrimaryPart = Root
	local Made, Moves = Instance.new("ControllerManager"), Instance.new("GroundController")
	Moves.GroundOffset = Offset
	Moves.Parent = Made
	Made.RootPart, Made.ActiveController = Root, Moves
	if Sensor then
		local Finds = Instance.new("ControllerPartSensor")
		Finds.SensorMode = Enum.SensorMode.Floor
		Finds.SearchDistance = 10
		Finds.Parent = Root
		Made.GroundSensor = Finds
	end
	Made.FacingDirection = -Vector3.zAxis
	Made.Parent = Model
	Model.Parent = workspace
	return Root, Moves
end
local function Wait(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += RunService.PostSimulation:Wait()
	end
end
local Count = 0
local function Place(Over)
	Count += 1
	return Vector3.new((Count % 90) * 11 - 500, 100 + Over, math.floor(Count / 90) * 20 - 500)
end
local function Lift(Entry, Centre)
	Entry.Root.CFrame = CFrame.new(Entry.At.X, 100 + Centre, Entry.At.Z)
end
-- found at its offset, then lifted so that its centre is Share x (offset + half its height) over the floor
for _, Tall in { 1, 2, 4 } do
	for _, Offset in { 0.5, 1, 3, 5 } do
		local Made = {}
		for Step = 0, 32 do
			local At = Place(Offset + Tall / 2)
			local Root, Moves = Rig(At, Offset, false, Tall)
			table.insert(Made, { Root = Root, Moves = Moves, At = At, Share = 1.38 + Step * 0.02 })
		end
		Wait(0.15)
		for _, Entry in Made do
			Lift(Entry, Entry.Share * (Offset + Tall / 2))
		end
		Wait(0.1)
		local Said, Again = {}, {}
		for _, Entry in Made do
			table.insert(Said, if Entry.Moves.Active then "1" else "0")
			Lift(Entry, 40)
		end
		Wait(0.1)
		for _, Entry in Made do
			Lift(Entry, Entry.Share * (Offset + Tall / 2))
		end
		Wait(0.1)
		for _, Entry in Made do
			table.insert(Again, if Entry.Moves.Active then "1" else "0")
			Entry.Root.Parent:Destroy()
		end
		print(`a root {Tall} tall, GroundOffset {Offset}, its centre at 1.38 to 2.02 x (the offset + half its height) in steps of 0.02: lifted off its floor {table.concat(Said)}, back from far away {table.concat(Again)}`)
	end
end
-- how the root is raised to its offset
for _, Gravity in { 0, 196.2 } do
	workspace.Gravity = Gravity
	local Made = {}
	for _, Case in { { 6, 0.5, false }, { 6, 0.5, true }, { 8, 1, false }, { 8, 1, true }, { 3, 3, true }, { 1, 0.2, true }, { 3, 4, true } } do
		local Root = Rig(Place(Case[2] + 1), Case[1], Case[3], 2)
		table.insert(Made, { Root = Root, Rises = Case[1] > 5, Name = `gravity {Gravity}, GroundOffset {Case[1]}, its bottom from {Case[2]}, {if Case[3] then "with" else "without"} a sensor` })
	end
	Wait(0.1)
	for _, Entry in Made do
		Entry.From = Entry.Root.Position.Y
	end
	local Time = 0
	while Time < 0.25 do
		Time += RunService.PostSimulation:Wait()
	end
	for _, Entry in Made do
		Entry.Rate = (Entry.Root.Position.Y - Entry.From) / Time
		Entry.Speed = math.abs(Entry.Root.AssemblyLinearVelocity.Y)
	end
	Wait(1)
	for _, Entry in Made do
		local Way = if Entry.Rises then string.format("raised by %.2f studs a second at a velocity of %.2f, ", Entry.Rate, Entry.Speed) else ""
		print(`{Entry.Name}: {Way}stops at {string.format("%.3f", Entry.Root.Position.Y - 101)}`)
		Entry.Root.Parent:Destroy()
	end
end
