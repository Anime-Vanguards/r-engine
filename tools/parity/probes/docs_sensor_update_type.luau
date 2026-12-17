-- SensorBase.UpdateType on a ControllerPartSensor: OnRead outputs follow the parts, Manual ones hold what a script
-- writes; OnSensorOutputChanged fires for both.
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

local Slab = Floor(Vector3.new(0, 700, 0), Vector3.new(20, 2, 20))
local Part = Block(Vector3.new(0, 706, 0), nil, true)
local Senses = Sensor(Part, { SearchDistance = 10 })
local Fired = 0
Senses.OnSensorOutputChanged:Connect(function()
	Fired += 1
end)
local function Frame()
	game:GetService("RunService").Heartbeat:Wait()
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/SensorBase#UpdateType: "With Enum.SensorUpdateType.OnRead, internal sensor logic is run so that the output properties are always up to date."
print("OnRead:", Senses.UpdateType == Enum.SensorUpdateType.OnRead, Senses.SensedPart == Slab)
Frame()
-- docs: https://create.roblox.com/docs/reference/engine/classes/SensorBase#OnSensorOutputChanged: "so with the default update type this event fires as the outputs are recalculated on read"
print("fired:", Fired > 0)
Slab.CFrame *= CFrame.new(0, 2, 0)
print("follows the slab:", math.abs(Senses.HitFrame.Position.Y - 703) < 0.01)
Senses.UpdateType = Enum.SensorUpdateType.Manual
Slab:Destroy()
Frame()
Fired = 0
-- docs: https://create.roblox.com/docs/reference/engine/classes/SensorBase#UpdateType: "With Enum.SensorUpdateType.Manual, the output properties will never change."
print("Manual, the slab gone:", math.abs(Senses.HitFrame.Position.Y - 703) < 0.01, "fired:", Fired > 0)
-- docs: https://create.roblox.com/docs/reference/engine/classes/SensorBase#UpdateType: "Instead, you can write your own scripts to set the output properties as you like."
Senses.HitNormal, Senses.SensedPart = Vector3.xAxis, Part
Frame()
-- docs: https://create.roblox.com/docs/reference/engine/classes/SensorBase#OnSensorOutputChanged: "change only when you set the output properties yourself."
print("written:", Senses.HitNormal, Senses.SensedPart == Part, "fired:", Fired > 0)
Senses.UpdateType = Enum.SensorUpdateType.OnRead
print("OnRead again:", Senses.SensedPart)
