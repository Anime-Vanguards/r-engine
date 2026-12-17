-- parity: physics=on
-- ControllerManager.ActiveController and ControllerBase.Active: the controller set is active, the one before it is not,
-- and a GroundController only over a floor its GroundSensor finds.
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

local function Sensor(Part, Properties)
	local Made = Instance.new("ControllerPartSensor")
	for Name, Value in Properties or {} do
		Made[Name] = Value
	end
	Made.Parent = Part
	return Made
end

local function Floor(Position, Size, Friction)
	local Made = Block(Position, Size, true)
	Made.CanCollide = true
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, Friction or 1, 0, 1, 1)
	return Made
end

local Root, Manager, Air = Rig("AirController", Vector3.new(0, 300, 0))
local Swim = Instance.new("SwimController")
Swim.Parent = Manager
Simulate(0.1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerBase#Active: "The manager activates the controller referenced by its ControllerManager.ActiveController property and sets that controller's Active to true"
print("Air", Air.Active, "Swim", Swim.Active)
Manager.ActiveController = Swim
Simulate(0.1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerBase#Active: "when the controller is no longer the active one, it is deactivated and Active returns to false."
print("Air", Air.Active, "Swim", Swim.Active)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#ActiveController: "This property can be set to nil to disable the physics controller."
Manager.ActiveController = nil
Simulate(0.1)
print("Air", Air.Active, "Swim", Swim.Active)
workspace.Gravity = 0
local Ground = Instance.new("GroundController")
Ground.Parent = Manager
Manager.ActiveController = Ground
Manager.GroundSensor = Sensor(Root, { SearchDistance = 8 })
Root.AssemblyLinearVelocity = Vector3.zero
Simulate(0.1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ControllerManager#ActiveController: "no Part being found to use as the floor for a GroundController, it will remain set and the ControllerManager will attempt to activate it in the next frame."
print("Ground without a floor", Ground.Active, "set:", Manager.ActiveController == Ground)
Floor(Root.Position - Vector3.new(0, 6, 0), Vector3.new(30, 2, 30))
Simulate(0.1)
print("Ground with one", Ground.Active)
