-- parity: physics=on
-- What a ControllerManager does after a FacingDirection or an UpDirection of zero is written to it: what it reads then, whether its root goes on turning to the one before, and what MaintainAngularMomentum changes.
local After = game:GetService("RunService").PostSimulation
local function Num(Value, Digits)
	local Text = string.format("%." .. (Digits or 1) .. "f", Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local function Vec(Value)
	return Num(Value.X) .. " " .. Num(Value.Y) .. " " .. Num(Value.Z)
end
-- the axis a direction is along, within 8 degrees
local function Axis(Way)
	for _, Name in { "xAxis", "yAxis", "zAxis" } do
		local Along = Way:Dot((Vector3 :: any)[Name])
		if math.abs(Along) > 0.99 then
			return (if Along < 0 then "-" else "") .. string.sub(string.upper(Name), 1, 1)
		end
	end
	return "between"
end
local function Block(Place, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Made.CFrame = CFrame.new(Place)
	Made.Anchored = Anchored
	Made.Parent = workspace
	return Made
end
workspace.Gravity = 0
Block(Vector3.new(0, 99, 0), Vector3.new(400, 2, 400), true)
local Rigs = {}
-- a root of 2 x 2 x 2 (mass 8) that looks along -Z, moved by a manager with one controller; Then is called half a second on
local function Rig(Label, Class, Manager, Controller, Then)
	local Height = if Class == "GroundController" then 103 else 120
	local Root = Block(Vector3.new(#Rigs % 8 * 20 - 70, Height, #Rigs // 8 * 20 - 70), Vector3.new(2, 2, 2), false)
	local Made, Moves, Finds = Instance.new("ControllerManager"), Instance.new(Class), Instance.new("ControllerPartSensor")
	Finds.SensorMode = Enum.SensorMode.Floor
	Finds.SearchDistance = 10
	Finds.Parent = Root
	if Class == "GroundController" then
		Moves.GroundOffset = 1
	end
	for Name, Value in Controller or {} do
		Moves[Name] = Value
	end
	Moves.Parent = Made
	Made.RootPart, Made.ActiveController = Root, Moves
	if Class == "GroundController" then
		Made.GroundSensor = Finds
	end
	Made.BaseTurnSpeed = 1
	Made.FacingDirection = -Vector3.zAxis
	for Name, Value in Manager or {} do
		Made[Name] = Value
	end
	Made.Parent = workspace
	table.insert(Rigs, { Label = Label, Root = Root, Manager = Made, Then = Then, Out = {} })
end
local Up = Vector3.new(0, 0.01, 0)
local function Spin(Rig, Speed)
	Rig.Root.AssemblyAngularVelocity = Vector3.new(0, Speed, 0)
end
for _, Keeps in { true, false } do
	local Air = { MaintainAngularMomentum = Keeps }
	local Name = `Air {if Keeps then "keeping" else "not keeping"}`
	for _, Moving in { Vector3.zero, Up } do
		local Moves = if Moving == Up then "moving" else "MovingDirection 0"
		for _, Facing in { "X", "X then 0", "0 from the start" } do
			Rig(`{Name}, {Moves}, FacingDirection {Facing}, spun at 3`, "AirController", {
				MovingDirection = Moving,
				FacingDirection = if Facing == "0 from the start" then Vector3.zero else Vector3.xAxis,
			}, Air, function(Rig)
				Rig.Manager.MovingDirection = Moving
				if Facing == "X then 0" then
					Rig.Manager.FacingDirection = Vector3.zero
				end
				Spin(Rig, 3)
			end)
		end
	end
	Rig(`{Name}, turning to X, then FacingDirection 0`, "AirController", { MovingDirection = Up, FacingDirection = Vector3.xAxis }, Air, function(Rig)
		Rig.Manager.FacingDirection = Vector3.zero
	end)
	Rig(`{Name}, turning to X, then FacingDirection and MovingDirection 0`, "AirController", { MovingDirection = Up, FacingDirection = Vector3.xAxis }, Air, function(Rig)
		Rig.Manager.FacingDirection, Rig.Manager.MovingDirection = Vector3.zero, Vector3.zero
	end)
	Rig(`{Name}, turning to X, then MovingDirection 0`, "AirController", { MovingDirection = Up, FacingDirection = Vector3.xAxis }, Air, function(Rig)
		Rig.Manager.MovingDirection = Vector3.zero
	end)
	Rig(`{Name}, turning to X, then FacingDirection 0 and X again`, "AirController", { MovingDirection = Up, FacingDirection = Vector3.xAxis }, Air, function(Rig)
		Rig.Manager.FacingDirection = Vector3.zero
		Rig.Manager.FacingDirection = Vector3.xAxis
	end)
	Rig(`{Name}, turning to X, then FacingDirection not-a-number`, "AirController", { MovingDirection = Up, FacingDirection = Vector3.xAxis }, Air, function(Rig)
		Rig.Manager.FacingDirection = Vector3.new(0 / 0, 0, 0)
	end)
end
for _, Class in { "GroundController", "SwimController" } do
	Rig(`{Class}, turning to X, then FacingDirection 0`, Class, { FacingDirection = Vector3.xAxis }, nil, function(Rig)
		Rig.Manager.FacingDirection = Vector3.zero
	end)
	Rig(`{Class}, FacingDirection 0 from the start, spun at 3`, Class, { FacingDirection = Vector3.zero }, nil, function(Rig)
		Spin(Rig, 3)
	end)
end
Rig("Air, UpDirection X, then 0", "AirController", { MovingDirection = Up, UpDirection = Vector3.xAxis }, { BalanceSpeed = 1 }, function(Rig)
	Rig.Manager.UpDirection = Vector3.zero
end)
local Time = 0
local function Wait(Until)
	while Time < Until do
		Time += After:Wait()
	end
end
Wait(0.5)
for _, Rig in Rigs do
	Rig.Then(Rig)
end
for _, At in { 0.25, 0.5, 2, 3 } do
	Wait(0.5 + At)
	for _, Rig in Rigs do
		table.insert(Rig.Out, `{Num(Rig.Root.AssemblyAngularVelocity.Y, 0)} looking {Axis(Rig.Root.CFrame.LookVector)}, its top {Axis(Rig.Root.CFrame.UpVector)}`)
	end
end
for _, Rig in Rigs do
	print(`{Rig.Label}: reads {Vec(Rig.Manager.FacingDirection)}, {Vec(Rig.Manager.UpDirection)}; spins at {table.concat(Rig.Out, "; ")}`)
end
