-- parity: physics=on
-- AirController: MovingDirection times BaseMoveSpeed times MoveSpeedFactor, reached with at most MoveMaxForce;
-- MaintainLinearMomentum keeps the speed without input. No gravity.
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
-- how fast Body speeds up over a second, in studs/second², and how fast it spins up, in radians/second²
local function Rate(Body)
	Simulate(0.1)
	local Linear, Angular = Body.AssemblyLinearVelocity, Body.AssemblyAngularVelocity
	local Time = Simulate(1)
	return (Body.AssemblyLinearVelocity - Linear) / Time, (Body.AssemblyAngularVelocity - Angular) / Time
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
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerBase#MoveSpeedFactor: "The value multiplied by the ControllerManager.BaseMoveSpeed to determine the final desired linear velocity while this controller is active."
local Root, Manager, Air = Rig("AirController", Vector3.new(0, 300, 0), { MovingDirection = Vector3.xAxis, BaseMoveSpeed = 20 }, { MoveSpeedFactor = 0.5, MoveMaxForce = 80000 })
Simulate(1)
print("speed", Near(Root.AssemblyLinearVelocity.X, 10))
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#MovingDirection: "with a magnitude between 0 and 1. This is multiplied by BaseMoveSpeed to determine a final target move velocity."
Manager.MovingDirection = Vector3.new(0, 0, 0.5)
Simulate(1)
print("half of it", Near(Root.AssemblyLinearVelocity.X, 0), Near(Root.AssemblyLinearVelocity.Z, 5))
-- docs: https://create.roblox.com/docs/reference/engine/classes/AirController#MoveMaxForce: "The maximum force that can be applied on the ControllerManager.RootPart for moving in the ControllerManager.MovingDirection."
local Slow = Rig("AirController", Vector3.new(50, 300, 0), { MovingDirection = Vector3.xAxis, BaseMoveSpeed = 100 }, { MoveMaxForce = 80 })
print("MoveMaxForce 80 on a mass of 8", Near(Rate(Slow).X, 10))
-- docs: https://create.roblox.com/docs/reference/engine/classes/AirController#MaintainLinearMomentum: "If false, the character will apply MoveMaxForce to bring the linear velocity towards 0 when there is no input."
Manager.MovingDirection = Vector3.zero
for _, Keeps in { true, false } do
	Air.MaintainLinearMomentum = Keeps
	Root.AssemblyLinearVelocity = Vector3.new(6, 0, 0)
	Simulate(1)
	print("MaintainLinearMomentum", Keeps, "moves on:", Root.AssemblyLinearVelocity.X > 5, "stopped:", Root.AssemblyLinearVelocity.Magnitude < 0.1)
end
