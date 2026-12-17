-- parity: physics=on
-- SwimController: it moves towards the target velocity in any direction, and pitches and rolls its top to
-- FacingDirection, with the torques and speeds of its Pitch and Roll properties. No gravity.
local function Block(Position, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size or Vector3.new(2, 2, 2)
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
	Made.CFrame = if typeof(Position) == "CFrame" then Position else CFrame.new(Position)
	Made.Anchored = Anchored or false
	Made.CanCollide = false
	Made.Parent = workspace
	return Made
end
local function Simulate(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
local function Set(Object, Properties)
	for Name, Value in Properties or {} do
		Object[Name] = Value
	end
	return Object
end
-- a free root of mass 8 (2 studs a side, density 1) with a ControllerManager whose ActiveController is a new Kind
local function Rig(Kind, Position, Manager, Controller)
	local Root = Block(Position)
	local Made = Instance.new("ControllerManager")
	Made.RootPart = Root
	Made.FacingDirection = Vector3.new(0, 0, -1)
	local Moves = Set(Instance.new(Kind), Controller)
	Moves.Parent = Made
	Made.ActiveController = Moves
	Set(Made, Manager)
	Made.Parent = workspace
	return Root, Made, Moves
end

workspace.Gravity = 0
local Strong = { PitchMaxTorque = 100000, PitchSpeedFactor = 1, RollMaxTorque = 100000, RollSpeedFactor = 1 }
local Root = Rig("SwimController", Vector3.new(0, 300, 0), { BaseMoveSpeed = 10, MovingDirection = Vector3.new(0, 0.6, -0.8) }, Strong)
Simulate(1.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/SwimController: "it drives the ControllerManager.RootPart toward the manager's target velocity"
print("swims up and on", Near(Root.AssemblyLinearVelocity.Y, 6), Near(Root.AssemblyLinearVelocity.Z, -8))
local Dive = Vector3.new(0, -0.8, -0.6)
local function Swimmer(X, Turn, Facing, Change)
	local Made = table.clone(Strong)
	for Name, Value in Change or {} do
		Made[Name] = Value
	end
	local Root, Manager = Rig("SwimController", CFrame.new(X, 300, 0) * Turn, { BaseTurnSpeed = 5, FacingDirection = Facing }, Made)
	return Root, Manager
end
-- (it swims head first: a pitch brings its top to FacingDirection, and a roll turns it about its length)
local Level = CFrame.identity
local Pitches, NoPitch, SlowPitch = Swimmer(20, Level, Dive), Swimmer(40, Level, Dive, { PitchMaxTorque = 0 }), Swimmer(60, Level, Dive, { PitchSpeedFactor = 0.1 })
local Forward = Vector3.new(0, 0, -1)
local Rolls, RollsManager = Swimmer(80, Level, Forward)
local NoRoll, NoRollManager = Swimmer(100, Level, Forward, { RollMaxTorque = 0 })
local SlowRoll, SlowRollManager = Swimmer(120, Level, Forward, { RollSpeedFactor = 0.1 })
-- (the three that roll first lie down along FacingDirection, then are told to face their side)
Simulate(2)
RollsManager.FacingDirection, NoRollManager.FacingDirection, SlowRollManager.FacingDirection = Vector3.xAxis, Vector3.xAxis, Vector3.xAxis
Simulate(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/SwimController#PitchSpeedFactor: "Multiplied by ControllerManager.BaseTurnSpeed to determine the maximum angular velocity rotating on the local X axis."
-- docs: https://create.roblox.com/docs/reference/engine/classes/SwimController#RollSpeedFactor: "Multiplied by ControllerManager.BaseTurnSpeed to determine the maximum angular velocity rotating on the local Z axis."
print("a tenth of BaseTurnSpeed 5: pitch", Near(SlowPitch.AssemblyAngularVelocity.Magnitude, 0.5), "roll", Near(SlowRoll.AssemblyAngularVelocity.Magnitude, 0.5))
Simulate(1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/SwimController#PitchMaxTorque: "The maximum torque used to rotate on the local X axis to the desired pitch orientation."
print("pitches its top to FacingDirection:", Pitches.CFrame.UpVector:Dot(Dive) > 0.999, "PitchMaxTorque 0:", NoPitch.CFrame.UpVector:Dot(Dive) > 0.999)
-- docs: https://create.roblox.com/docs/reference/engine/classes/SwimController#RollMaxTorque: "The maximum torque applied to rotate on the local Z axis to the desired roll orientation."
print("rolls its top to FacingDirection:", Rolls.CFrame.UpVector.X > 0.999, "RollMaxTorque 0:", NoRoll.CFrame.UpVector.X > 0.999)
