-- parity: physics=on
-- How far a Ladder sensor's part may be turned from a truss, and from a wall of rungs, and still find it, and what HitNormal reads then.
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
local function Truss(Place, Height)
	local Made = Instance.new("TrussPart")
	Made.Size = Vector3.new(2, Height, 2)
	Made.CFrame = CFrame.new(Place)
	Made.Anchored = true
	Made.Parent = workspace
	return Made
end
local Column = 0
local function Spot(Height)
	Column += 1
	return Vector3.new(Column * 40, Height, 0)
end

local function Rungs(Place)
	for Row = -8, 8 do
		Block(Place + Vector3.new(0, Row, -2.5), Vector3.new(6, 0.4, 1))
	end
end
for _, Kind in { "a truss", "rungs" } do
	local Out = {}
	for Degrees = 0, 24, 2 do
		local Place = Spot(330)
		if Kind == "rungs" then
			Rungs(Place)
		else
			Truss(Place + Vector3.new(0, 0, -3), 80)
		end
		local Made = Sensor(CFrame.new(Place) * CFrame.Angles(0, math.rad(Degrees), 0), Enum.SensorMode.Ladder, 10)
		table.insert(Out, { Degrees, Made })
	end
	Wait(0.1)
	for _, Entry in Out do
		local Made = Entry[2]
		print(`a Ladder sensor on a part turned {Entry[1]} degrees from {Kind}: found {Made.SensedPart ~= nil}, HitNormal {Vec(Made.HitNormal, 3)}`)
	end
end
-- a wider and a nearer truss: is it the angle, or where the middle ray meets the truss?
for _, Case in { { 6, -5 }, { 2, -2 }, { 2, -6 } } do
	local Out = {}
	for Degrees = 8, 24, 2 do
		local Place = Spot(330)
		local Made = Instance.new("TrussPart")
		Made.Size = Vector3.new(Case[1], 80, 2)
		Made.CFrame = CFrame.new(Place + Vector3.new(0, 0, Case[2]))
		Made.Anchored = true
		Made.Parent = workspace
		local Senses = Sensor(CFrame.new(Place) * CFrame.Angles(0, math.rad(Degrees), 0), Enum.SensorMode.Ladder, 10)
		table.insert(Out, { Degrees, Senses })
	end
	Wait(0.1)
	local Found = {}
	for _, Entry in Out do
		table.insert(Found, `{Entry[1]} {Entry[2].SensedPart ~= nil}`)
	end
	print(`a truss {Case[1]} wide, its middle {-Case[2]} ahead: found by a part turned this many degrees: {table.concat(Found, ", ")}`)
end
print("done")
