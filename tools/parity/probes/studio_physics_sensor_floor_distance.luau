-- parity: physics=on
-- From where a floor sensor's SearchDistance counts, for roots of three heights and a turned one, and what its outputs read with nothing in reach.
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
local Column = 0
for _, Root in { { Vector3.new(2, 2, 1), CFrame.identity }, { Vector3.new(2, 5, 1), CFrame.identity }, { Vector3.new(2, 1, 1), CFrame.identity }, { Vector3.new(2, 5, 1), CFrame.Angles(0, 0, math.rad(90)) }, { Vector3.new(2, 2, 1), CFrame.Angles(0, 0, math.rad(30)) } } do
	local Found = {}
	for Step = 1, 30 do
		local Depth = Step * 0.25 - 0.05
		Column += 1
		local Place = Vector3.new(Column * 30, 200, 0)
		local Floor = Block(Place - Vector3.new(0, Depth + 0.5, 0), Vector3.new(20, 1, 20))
		Found[Step] = { Depth, (Sensor(CFrame.new(Place) * Root[2], Enum.SensorMode.Floor, 3, Root[1])), Floor }
	end
	Wait(0.1)
	local First, Last
	for _, Entry in Found do
		if Entry[2].SensedPart == Entry[3] then
			First, Last = First or Entry[1], Entry[1]
		end
	end
	print(`a root {Root[1]} up {Vec(Root[2].UpVector, 2)}, SearchDistance 3: finds floors from {First} to {Last} below its centre`)
end
local Made = Sensor(Vector3.new(-50, 200, 0), Enum.SensorMode.Floor, 3)
Wait(0.1)
print("nothing in reach:", Made.SensedPart, Made.HitNormal, Made.HitFrame, Made.SensedMaterial)
print("done")
