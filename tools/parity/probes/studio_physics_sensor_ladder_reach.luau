-- parity: physics=on
-- How far a Ladder sensor reaches for each SearchDistance and root size: trusses at 131 distances in front of it.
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
-- a truss 20 high in front of each sensor: how far from its root's centre the truss's near face may be for a Ladder sensor to find it
for _, Size in { Vector3.new(2, 2, 1), Vector3.new(2, 4, 1), Vector3.new(4, 2, 1), Vector3.new(2, 2, 3), Vector3.new(1, 1, 1) } do
	for _, Distance in { 0.5, 1, 2, 3 } do
		local Made = {}
		for Step = 0, 130 do
			local At = Step * 0.05 + 0.02
			Column += 1
			local Place = Vector3.new((Column % 100) * 10, 300, Column // 100 * 60)
			local Post = Truss(Place + Vector3.new(0, 0, -At - 1), 20)
			table.insert(Made, { At, (Sensor(Place, Enum.SensorMode.Ladder, Distance, Size)), Post })
		end
		Wait(0.2)
		local First, Last, Count = nil, nil, 0
		for _, Entry in Made do
			if Entry[2].SensedPart == Entry[3] then
				First, Last = First or Entry[1], Entry[1]
				Count += 1
			end
		end
		print(`a root {Size}, SearchDistance {Distance}: finds a truss whose face is from {if First then Num(First, 2) else "none"} to {if Last then Num(Last, 2) else "none"} from its centre, {Count} of 131 places`)
		for _, Entry in Made do
			Entry[2].Parent:Destroy()
			Entry[3]:Destroy()
		end
	end
end
print("done")
