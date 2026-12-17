-- parity: physics=on
-- AirController: it turns to FacingDirection at BaseTurnSpeed times TurnSpeedFactor with at most TurnMaxTorque, and
-- MaintainAngularMomentum keeps a spin without input. No gravity; the root drifts up at a hundredth of a stud a second,
-- as one at rest is not turned.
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
local Root, Manager, Air = Rig("AirController", Vector3.new(0, 300, 0), { FacingDirection = Vector3.new(1, 0, 0.01), BaseTurnSpeed = 2, BaseMoveSpeed = 1, MovingDirection = Vector3.new(0, 0.01, 0) }, { TurnSpeedFactor = 0.5, TurnMaxTorque = 100000, BalanceMaxTorque = 100000, BalanceSpeed = 100 })
Simulate(0.5)
-- docs: https://create.roblox.com/docs/reference/engine/classes/AirController#TurnSpeedFactor: "The value multiplied by the ControllerManager.BaseTurnSpeed to determine the final target angular velocity while this controller is active."
print("turns at", Near(Root.AssemblyAngularVelocity.Magnitude, 1))
Simulate(3)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#FacingDirection: "Aligns the LookVector of the ControllerManager.RootPart to this."
print("faces it:", Root.CFrame.LookVector:Dot(Manager.FacingDirection) > 0.999, "still:", Root.AssemblyAngularVelocity.Magnitude < 0.05)
-- docs: https://create.roblox.com/docs/reference/engine/classes/AirController#TurnMaxTorque: "The maximum torque that can be applied on the ControllerManager.RootPart for turning towards the ControllerManager.FacingDirection."
Air.TurnMaxTorque = 0
Manager.FacingDirection = Vector3.zAxis
Simulate(1)
print("TurnMaxTorque 0 turns:", Root.CFrame.LookVector:Dot(Vector3.xAxis) < 0.99)
-- docs: https://create.roblox.com/docs/reference/engine/classes/AirController#MaintainAngularMomentum: "Determines whether angular momentum is preserved when input has stopped."
Manager.FacingDirection, Manager.MovingDirection = Vector3.zero, Vector3.zero
Air.TurnMaxTorque = 100000
for _, Keeps in { true, false } do
	Air.MaintainAngularMomentum = Keeps
	Root.AssemblyAngularVelocity = Vector3.new(0, 3, 0)
	Simulate(1)
	print("MaintainAngularMomentum", Keeps, "spins on:", Root.AssemblyAngularVelocity.Y > 2, "stopped:", Root.AssemblyAngularVelocity.Magnitude < 0.1)
end
