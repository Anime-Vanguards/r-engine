-- parity: physics=on
-- What ClassicFloor and ClassicLadder find, beside Floor and Ladder: depths, posts under the footprint, rungs, walls and trusses.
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
local function Spot()
	Column += 1
	return Vector3.new((Column % 100) * 20, 300, Column // 100 * 60)
end
for _, Mode in { Enum.SensorMode.ClassicFloor, Enum.SensorMode.Floor } do
	local Depths, Posts = {}, {}
	for Depth = 0.1, 8, 0.1 do
		local Place = Spot()
		local Floor = Block(Place - Vector3.new(0, Depth + 0.5, 0), Vector3.new(16, 1, 16))
		table.insert(Depths, { Depth, (Sensor(Place, Mode, 3)), Floor })
	end
	for X = -1.2, 1.21, 0.1 do
		for Z = -0.6, 0.61, 0.2 do
			local Place = Spot()
			local Post = Block(Place + Vector3.new(X, -2.5, Z), Vector3.new(0.04, 1, 0.04))
			table.insert(Posts, { X, (Sensor(Place, Mode, 4)), Post, Z })
		end
	end
	Wait(0.2)
	local First, Last
	for _, Entry in Depths do
		if Entry[2].SensedPart == Entry[3] then
			First, Last = First or Entry[1], Entry[1]
		end
	end
	print(`{Mode.Name}, SearchDistance 3: finds floors from {if First then Num(First, 1) else "none"} to {if Last then Num(Last, 1) else "none"} below the centre of a root 2 high`)
	local Rows = {}
	for _, Entry in Posts do
		local Key = Num(Entry[4], 1)
		Rows[Key] = (Rows[Key] or "") .. if Entry[2].SensedPart == Entry[3] then "x" else "."
	end
	for Z = -0.6, 0.61, 0.2 do
		print(`{Mode.Name}, posts from -1.2 to 1.2 along X at {Num(Z, 1)} along Z: {Rows[Num(Z, 1)]}`)
	end
end
for _, Mode in { Enum.SensorMode.ClassicLadder, Enum.SensorMode.Ladder } do
	local function Row(Name, From, To, Step, Build)
		local Made, Found = {}, {}
		for At = From, To + 1e-6, Step do
			local Place = Spot()
			Build(Place, At)
			table.insert(Made, { Place, (Sensor(Place, Mode, 4)) })
		end
		Wait(0.2)
		for _, Entry in Made do
			table.insert(Found, if Entry[2].SensedPart then Num(Entry[2].HitFrame.Position.Y - Entry[1].Y, 2) else "no")
		end
		print(`{Mode.Name}, {Name}, {From} to {To} by {Step}: {table.concat(Found, " ")}`)
	end
	local function Rung(Place, Bottom, Top)
		Block(Place + Vector3.new(0, (Bottom + Top) / 2, -1.5), Vector3.new(3, Top - Bottom, 0.3))
	end
	Row("rungs 0.3 thick apart by", 0.5, 4, 0.25, function(Place, At)
		for Height = -6, 6, At do
			Rung(Place, Height - 0.15, Height + 0.15)
		end
	end)
	Row("one rung 0.25 thick with its bottom at", -3, 1.5, 0.25, function(Place, At)
		Rung(Place, At, At + 0.25)
	end)
	Row("a truss with its top at", -3, 1, 0.25, function(Place, At)
		Truss(Place + Vector3.new(0, At - 10, -2.35), 20)
	end)
	Row("a truss with its bottom at", -3, 2, 0.25, function(Place, At)
		Truss(Place + Vector3.new(0, At + 10, -2.35), 20)
	end)
	Row("a wall with its top at", -2, 2, 0.5, function(Place, At)
		Rung(Place, -20, At)
	end)
end
print("done")
