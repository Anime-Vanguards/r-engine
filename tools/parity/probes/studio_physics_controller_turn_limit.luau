-- parity: physics=on
-- How fast an AirController turns its root once something is written to it or to its manager while it is active, what brings its limit back, and which way it turns a root that looks almost straight away.
local After = game:GetService("RunService").PostSimulation
workspace.Gravity = 0
local Up = Vector3.new(0, 0.01, 0)
local Rigs = {}
-- a root of 2 x 2 x 2 (mass 8) turned by From degrees that is told to look along -Z at 1 radian a second; Steps are called at 0.5, 1, 1.5 ... seconds
local function Rig(Label, Controller, Steps, Class, From)
	local Root = Instance.new("Part")
	Root.Size = Vector3.new(2, 2, 2)
	Root.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
	Root.CFrame = CFrame.new(#Rigs % 10 * 20, if Class == "GroundController" then 103 else 120, #Rigs // 10 * 20) * CFrame.Angles(0, math.rad(From or 0), 0)
	Root.CanCollide = false
	Root.Parent = workspace
	local Made, Air = Instance.new("ControllerManager"), Instance.new(Class or "AirController")
	if Class == "GroundController" then
		local Finds = Instance.new("ControllerPartSensor")
		Finds.SensorMode, Finds.SearchDistance, Finds.Parent = Enum.SensorMode.Floor, 10, Root
		Made.GroundSensor, (Air :: any).GroundOffset = Finds, 1
	else
		(Air :: any).TurnMaxTorque, (Air :: any).MaintainAngularMomentum = 100000, false
	end
	for Name, Value in Controller do
		Air[Name] = Value
	end
	Air.Parent = Made
	Made.RootPart, Made.ActiveController = Root, Air
	Made.BaseTurnSpeed, Made.MovingDirection, Made.FacingDirection = 1, Up, -Vector3.zAxis
	Made.Parent = workspace
	table.insert(Rigs, { Label = Label, Root = Root, Manager = Made, Air = Air, Steps = Steps, Out = {} })
end
local Floor = Instance.new("Part")
Floor.Size, Floor.CFrame, Floor.Anchored, Floor.Parent = Vector3.new(500, 2, 500), CFrame.new(90, 99, 70), true, workspace

local function Side(Rig) Rig.Manager.FacingDirection = -Vector3.xAxis end
local function Front(Rig) Rig.Manager.FacingDirection = -Vector3.zAxis end
local function Air(Name, Value)
	return function(Rig) Rig.Air[Name] = Value end
end
local function Manager(Name, Value)
	return function(Rig) Rig.Manager[Name] = Value end
end
local function All(...)
	local Steps = { ... }
	return function(Rig)
		for _, Step in Steps do Step(Rig) end
	end
end
Rig("nothing written", {}, { [2] = Side, [6] = Front })
for _, Write in {
	{ "TurnMaxTorque", 100000 }, { "TurnMaxTorque", 200000 }, { "TurnSpeedFactor", 1 }, { "TurnSpeedFactor", 0.5 }, { "TurnSpeedFactor", 2 }, { "TurnSpeedFactor", 0 },
	{ "BalanceMaxTorque", 5000 }, { "BalanceSpeed", 50 }, { "BalanceRigidityEnabled", true }, { "MoveMaxForce", 500 }, { "MoveSpeedFactor", 2 },
	{ "MaintainLinearMomentum", false }, { "MaintainAngularMomentum", true },
} do
	Rig(`{Write[1]} {Write[2]}`, {}, { Air(Write[1], Write[2]), Side, [6] = Front })
end
for _, Write in { { "BaseTurnSpeed", 0 }, { "BaseTurnSpeed", 2 }, { "BaseTurnSpeed", 3 }, { "BaseMoveSpeed", 5 } } do
	Rig(`the manager's {Write[1]} {Write[2]}`, {}, { Manager(Write[1], Write[2]), Side, [6] = Front })
end
Rig("TurnMaxTorque 0 and back at once", {}, { All(Air("TurnMaxTorque", 0), Air("TurnMaxTorque", 100000)), Side })
Rig("TurnMaxTorque 0, told to turn, back", {}, { All(Air("TurnMaxTorque", 0), Side), Air("TurnMaxTorque", 100000), [6] = Front })
Rig("TurnMaxTorque 1, told to turn, back", {}, { All(Air("TurnMaxTorque", 1), Side), Air("TurnMaxTorque", 100000), [6] = Front })
Rig("TurnMaxTorque 0 from the start, told to turn, back", { TurnMaxTorque = 0 }, { Side, Air("TurnMaxTorque", 100000), [6] = Front })
-- (what brings the limit back)
local Taken = Air("TurnMaxTorque", 200000)
local function Then(Label, Step, Second)
	Rig(`TurnMaxTorque, then {Label}`, {}, { Taken, Step, Second or Side, [7] = Front })
end
Then("BaseTurnSpeed 2", Manager("BaseTurnSpeed", 2))
Then("no controller and back at once", function(Rig) Rig.Manager.ActiveController = nil Rig.Manager.ActiveController = Rig.Air end)
Then("no controller, back", Manager("ActiveController", nil), function(Rig) Rig.Manager.ActiveController = Rig.Air Side(Rig) end)
Then("no RootPart, back", Manager("RootPart", nil), function(Rig) Rig.Manager.RootPart = Rig.Root Side(Rig) end)
Then("anchored, loose", function(Rig) Rig.Root.Anchored = true end, function(Rig) Rig.Root.Anchored = false Side(Rig) end)
Then("the manager out, in", Manager("Parent", nil), function(Rig) Rig.Manager.Parent = workspace Side(Rig) end)
Then("no MovingDirection while it keeps its momentum, moving", function(Rig) Rig.Air.MaintainAngularMomentum = true Rig.Manager.MovingDirection = Vector3.zero end, function(Rig) Rig.Manager.MovingDirection = Up Side(Rig) end)
-- (written while it isn't active)
for _, Write in { { "TurnMaxTorque", 200000 }, { "TurnSpeedFactor", 2 } } do
	Rig(`no controller, {Write[1]} {Write[2]}, back`, {}, { Manager("ActiveController", nil), Air(Write[1], Write[2]), function(Rig) Rig.Manager.ActiveController = Rig.Air Side(Rig) end })
end
Rig("no controller, the manager's BaseTurnSpeed 2, back", {}, { Manager("ActiveController", nil), Manager("BaseTurnSpeed", 2), function(Rig) Rig.Manager.ActiveController = Rig.Air Side(Rig) end })
Rig("on the ground, nothing written", {}, { [2] = Side, [6] = Front }, "GroundController")
Rig("on the ground, TurnSpeedFactor 2", {}, { Air("TurnSpeedFactor", 2), Side, [6] = Front }, "GroundController")
Rig("on the ground, the manager's BaseTurnSpeed 3", {}, { Manager("BaseTurnSpeed", 3), Side, [6] = Front }, "GroundController")
-- (which way round, from the start)
for _, From in { 120, 150, 160, 165, 170, 175, 179 } do
	Rig(`from {From}`, {}, {}, nil, From)
	Rig(`from {-From}`, {}, {}, nil, -From)
end
-- (another UpDirection)
Rig("UpDirection 0.01 1 0", {}, { Manager("UpDirection", Vector3.new(0.01, 1, 0)), Side, [6] = Front })
Rig("UpDirection 0 2 0", {}, { Manager("UpDirection", Vector3.new(0, 2, 0)), Side, [6] = Front })

-- its fastest turn between 0.03 and 0.3 seconds after each step
local Time = 0
for Half = 0, 7 do
	while Time < Half * 0.5 do
		Time += After:Wait()
	end
	for _, Rig in Rigs do
		if Rig.Steps[Half] then
			Rig.Steps[Half](Rig)
		end
		Rig.Fastest = 0
	end
	while Time < Half * 0.5 + 0.3 do
		Time += After:Wait()
		if Time > Half * 0.5 + 0.03 then
			for _, Rig in Rigs do
				local Speed = Rig.Root.AssemblyAngularVelocity.Y
				if math.abs(Speed) > math.abs(Rig.Fastest) then
					Rig.Fastest = Speed
				end
			end
		end
	end
	for _, Rig in Rigs do
		if Rig.Steps[Half] or next(Rig.Steps) == nil and Half == 0 then
			local Speed = math.round(Rig.Fastest)
			table.insert(Rig.Out, if math.abs(Speed) > 5 then "without a limit" elseif Speed == 0 then "0" else tostring(Speed))
		end
	end
end
for _, Rig in Rigs do
	print(`{Rig.Label}: {table.concat(Rig.Out, ", ")}`)
end
