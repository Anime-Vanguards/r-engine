-- parity: physics=on
-- Which thin posts under and around its root a Floor sensor finds: the outline of what it casts down, for five root sizes and depths.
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
local function Spot()
	Column += 1
	return Vector3.new((Column % 100) * 20, 300, Column // 100 * 60)
end
-- one thin post under each sensor: which places under and around its root a Floor sensor finds, a row for each place along Z
for _, Case in { { Vector3.new(2, 2, 1), 2 }, { Vector3.new(2, 2, 1), 3.5 }, { Vector3.new(4, 2, 2), 2 }, { Vector3.new(2, 2, 2), 2 }, { Vector3.new(1, 2, 3), 2 } } do
	local Size, Depth = Case[1], Case[2]
	local Posts = {}
	for Row = -18, 18 do
		for At = -24, 24 do
			local Place = Spot()
			local Post = Block(Place + Vector3.new(At / 10, -Depth - 0.5, Row / 10), Vector3.new(0.04, 1, 0.04))
			table.insert(Posts, { Row, (Sensor(Place, Enum.SensorMode.Floor, 4, Size)), Post })
		end
	end
	Wait(0.2)
	local Rows = {}
	for _, Entry in Posts do
		Rows[Entry[1]] = (Rows[Entry[1]] or "") .. if Entry[2].SensedPart == Entry[3] then "x" else "."
	end
	for Row = -18, 18 do
		print(`a root {Size}, posts {Depth} under its centre from -2.4 to 2.4 along X at {Num(Row / 10, 1)} along Z: {Rows[Row]}`)
	end
	for _, Entry in Posts do
		Entry[2].Parent:Destroy()
		Entry[3]:Destroy()
	end
end
print("done")
