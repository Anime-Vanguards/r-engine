-- parity: physics=on
-- AirController: BalanceMaxTorque and BalanceSpeed bring a tilted root upright, BalanceRigidityEnabled does without
-- them, and UpDirection says which way is up. No gravity.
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
local Tilt = CFrame.Angles(0, 0, math.rad(80))
local function Upright(Root, Up)
	return Root.CFrame.UpVector:Dot(Up or Vector3.yAxis) > 0.999
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/AirController#BalanceMaxTorque: "The maximum torque the character can use to remain balanced upright."
local None = Rig("AirController", CFrame.new(0, 300, 0) * Tilt, nil, { BalanceMaxTorque = 0, BalanceSpeed = 10 })
local Full = Rig("AirController", CFrame.new(20, 300, 0) * Tilt, nil, { BalanceMaxTorque = 100000, BalanceSpeed = 10 })
-- docs: https://create.roblox.com/docs/reference/engine/classes/AirController#BalanceSpeed: "The maximum angular speed used to align the character upright."
local Slow = Rig("AirController", CFrame.new(40, 300, 0) * Tilt, nil, { BalanceMaxTorque = 100000, BalanceSpeed = 0.5 })
-- docs: https://create.roblox.com/docs/reference/engine/classes/AirController#BalanceMaxTorque: "has no effect when ControllerBase.BalanceRigidityEnabled is true."
local Rigid = Rig("AirController", CFrame.new(60, 300, 0) * Tilt, nil, { BalanceMaxTorque = 0, BalanceSpeed = 0, BalanceRigidityEnabled = true })
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#UpDirection: "while an AirController and SwimController align the character to it."
local Side = Rig("AirController", Vector3.new(80, 300, 0), { UpDirection = Vector3.xAxis }, { BalanceMaxTorque = 100000, BalanceSpeed = 10 })
Simulate(1)
print("BalanceSpeed 0.5 turns at", Near(Slow.AssemblyAngularVelocity.Magnitude, 0.5))
Simulate(1)
print("BalanceMaxTorque 0", Upright(None), "100000", Upright(Full), "rigid", Upright(Rigid), "UpDirection x", Upright(Side, Vector3.xAxis))
