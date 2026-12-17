-- parity: physics=on
-- Which rungs a ladder sensor takes for a ladder, and where it hits them: rungs 0.3 thick at each spacing, 1.5 studs in front of a root, a wall, a truss and two rungs.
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
local function Vec(Value, Digits)
	return Num(Value.X, Digits) .. " " .. Num(Value.Y, Digits) .. " " .. Num(Value.Z, Digits)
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
local function Sensor(Place, Mode, Distance, Size)
	local Root = Block(Place, Size or Vector3.new(2, 2, 1))
	local Made = Instance.new("ControllerPartSensor")
	Made.SensorMode = Mode
	Made.SearchDistance = Distance
	Made.UpdateType = Enum.SensorUpdateType.OnRead
	Made.Parent = Root
	return Made, Root
end
for Index, Spacing in { 0.5, 0.75, 1, 1.25, 1.5, 2, 2.5, 3, 3.5, 4 } do
	local Place = Vector3.new(Index * 20, 500, 0)
	for Height = -6, 6, Spacing do
		Block(Place + Vector3.new(0, Height, -1.5), Vector3.new(3, 0.3, 0.3))
	end
	local Made = Sensor(Place, Enum.SensorMode.Ladder, 4)
	Wait(0.04)
	print(`rungs {Spacing} apart:`, if Made.SensedPart then `hit at {Vec(Made.HitFrame.Position - Place, 2)} normal {Vec(Made.HitNormal, 2)}` else "no ladder")
end
for Index, Class in { "Part", "TrussPart" } do
	local Place = Vector3.new(Index * 20, 600, 0)
	local Wall = Instance.new(Class)
	Wall.Size = Vector3.new(2, 12, 2)
	Wall.CFrame = CFrame.new(Place + Vector3.new(0, 0, -2.5))
	Wall.Anchored = true
	Wall.Parent = workspace
	local Made = Sensor(Place, Enum.SensorMode.Ladder, 4)
	Wait(0.04)
	print(`a {Class} 12 high:`, if Made.SensedPart then `hit at {Vec(Made.HitFrame.Position - Place, 2)} normal {Vec(Made.HitNormal, 2)}` else "no ladder")
end
print("done")
