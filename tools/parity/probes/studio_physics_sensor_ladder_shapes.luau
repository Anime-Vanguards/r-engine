-- parity: physics=on
-- How tall an opening and a rung may be on a ladder: two rungs a gap apart, one rung of each thickness, a ledge with nothing over it and a truss at each height, by LadderSearchOffset.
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
local function Find(Offset, Build)
	Column += 1
	local Place = Vector3.new(Column * 10, 300, 0)
	Build(Place)
	local Made = Sensor(Place, Enum.SensorMode.Ladder, 4)
	Made.LadderSearchOffset = Offset
	Wait(0.04)
	return if Made.SensedPart then Num(Made.HitFrame.Position.Y - 300, 2) else "no"
end
local function Rung(Place, Bottom, Top)
	Block(Place + Vector3.new(0, (Bottom + Top) / 2, -1.5), Vector3.new(3, Top - Bottom, 0.3))
end
for _, Offset in { 5, 3 } do
	local Gaps, Thick, Ledges, Trusses = {}, {}, {}, {}
	for Gap = 0.25, 4, 0.25 do
		table.insert(Gaps, Find(Offset, function(Place)
			Rung(Place, 0, 0.2)
			Rung(Place, -Gap - 0.2, -Gap)
		end))
	end
	print(`LadderSearchOffset {Offset}, a rung at 0 and one under it, openings of 0.25 to 4: {table.concat(Gaps, " ")}`)
	for Tall = 0.25, 4, 0.25 do
		table.insert(Thick, Find(Offset, function(Place)
			Rung(Place, -2, -2 + Tall)
		end))
	end
	print(`LadderSearchOffset {Offset}, one rung from -2 up, 0.25 to 4 tall: {table.concat(Thick, " ")}`)
	for Top = -4, 1, 0.5 do
		table.insert(Ledges, Find(Offset, function(Place)
			Rung(Place, -9, Top)
		end))
	end
	print(`LadderSearchOffset {Offset}, a ledge whose top is at -4 to 1: {table.concat(Ledges, " ")}`)
	for Top = -4, 2, 0.5 do
		table.insert(Trusses, Find(Offset, function(Place)
			local Made = Instance.new("TrussPart")
			Made.Size = Vector3.new(2, 4, 2)
			Made.CFrame = CFrame.new(Place + Vector3.new(0, Top - 2, -2.5))
			Made.Anchored = true
			Made.Parent = workspace
		end))
	end
	print(`LadderSearchOffset {Offset}, a truss 4 high whose top is at -4 to 2: {table.concat(Trusses, " ")}`)
end
print("done")
