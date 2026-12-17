-- parity: physics=on
-- What a ladder sensor finds for roots of several heights: trusses, rungs, walls with openings, distances.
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
local function Truss(Place, Height)
	local Made = Instance.new("TrussPart")
	Made.Size = Vector3.new(2, Height, 2)
	Made.CFrame = CFrame.new(Place)
	Made.Anchored = true
	Made.Parent = workspace
	return Made
end
local Column = 0
local function Find(Size, Distance, Build)
	Column += 1
	local Place = Vector3.new((Column % 100) * 10, 300, Column // 100 * 60)
	Build(Place)
	local Made = Sensor(Place, Enum.SensorMode.Ladder, Distance, Size)
	Wait(0.02)
	return if Made.SensedPart then Num(Made.HitFrame.Position.Y - 300, 3) else "no"
end
local function Rung(Place, Bottom, Top)
	Block(Place + Vector3.new(0, (Bottom + Top) / 2, -1.5), Vector3.new(3, Top - Bottom, 0.3))
end
local function Row(Name, From, To, Step, Size, Distance, Build)
	local Found = {}
	for At = From, To + 1e-6, Step do
		table.insert(Found, Find(Size, Distance, function(Place)
			Build(Place, At)
		end))
	end
	print(`{Name}, {From} to {To} by {Step}: {table.concat(Found, " ")}`)
end
for _, Height in { 1, 2, 3, 5, 8 } do
	local Size = Vector3.new(2, Height, 1)
	Row(`root {Height} high, a truss with its top at`, -Height * 1.5, 0, Height / 20, Size, 4, function(Place, At)
		Truss(Place + Vector3.new(0, At - 20, -2.35), 40)
	end)
	Row(`root {Height} high, a truss with its bottom at`, -Height, Height, Height / 10, Size, 4, function(Place, At)
		Truss(Place + Vector3.new(0, At + 20, -2.35), 40)
	end)
	Row(`root {Height} high, one rung 0.12 of it thick with its bottom at`, -Height * 1.5, Height, Height / 20, Size, 4, function(Place, At)
		Rung(Place, At, At + Height * 0.12)
	end)
	Row(`root {Height} high, a wall up to its bottom and one over an opening of`, 0, Height * 1.5, Height / 20, Size, 4, function(Place, At)
		Rung(Place, -30, -Height / 2)
		Rung(Place, -Height / 2 + At, 30)
	end)
	print(`root {Height} high, a wall:`, (Find(Size, 4, function(Place)
		Rung(Place, -30, 30)
	end)))
end
Row("root 2 high, a rung 0.3 thick at 0 and one under it, an opening of", 0.05, 3, 0.05, nil, 4, function(Place, At)
	Rung(Place, 0, 0.3)
	Rung(Place, -At - 0.3, -At)
end)
Row("root 2 high, a wall from -1 to", -0.9, 6, 0.3, nil, 4, function(Place, At)
	Rung(Place, -1, At)
end)
Row("SearchDistance 2, a truss whose face is at", 1, 4, 0.1, nil, 2, function(Place, At)
	Truss(Place + Vector3.new(0, 0, -At - 1), 20)
end)
Row("a truss beside the middle by", 0, 3, 0.1, nil, 4, function(Place, At)
	Truss(Place + Vector3.new(At, 0, -2.35), 20)
end)
Row("a truss turned by degrees", 0, 90, 10, nil, 4, function(Place, At)
	local Made = Truss(Place, 20)
	Made.CFrame = CFrame.new(Place) * CFrame.Angles(0, math.rad(At), 0) * CFrame.new(0, 0, -2.35)
end)
print("done")
