-- parity: physics=on
-- How far out a floor sensor finds a post for roots of several widths, and between which depths it finds a floor for roots of several heights.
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
local function Spot()
	Column += 1
	return Vector3.new((Column % 100) * 20, 300, Column // 100 * 30)
end
for _, Width in { 0.5, 1, 2, 3, 4, 8 } do
	for _, Axis in { Vector3.xAxis, Vector3.zAxis } do
		local Size, Found = Vector3.new(2, 2, 2) + Axis * (Width - 2), {}
		for Out = 0.02, 5, 0.05 do
			local Place = Spot()
			local Post = Block(Place + Axis * (Out + 0.5) - Vector3.new(0, 2.5, 0), Vector3.one)
			table.insert(Found, { Out, (Sensor(Place, Enum.SensorMode.Floor, 4, Size)), Post })
		end
		Wait(0.2)
		local Last = "none"
		for _, Entry in Found do
			if Entry[2].SensedPart == Entry[3] then
				Last = Num(Entry[1], 2)
			end
		end
		print(`a root {Width} wide along {Vec(Axis, 0)}: a post is found with its near edge out to {Last}`)
	end
end
for _, Height in { 1, 2, 3, 5 } do
	local Found, First, Last = {}, "none", "none"
	for Depth = 0.32, 6, 0.05 do
		local Place = Spot()
		local Floor = Block(Place - Vector3.new(0, Depth + 0.5, 0), Vector3.new(16, 1, 16))
		table.insert(Found, { Depth, (Sensor(Place, Enum.SensorMode.Floor, 3, Vector3.new(2, Height, 1))), Floor })
	end
	Wait(0.2)
	for _, Entry in Found do
		if Entry[2].SensedPart == Entry[3] then
			First, Last = if First == "none" then Num(Entry[1], 2) else First, Num(Entry[1], 2)
		end
	end
	print(`a root {Height} high, SearchDistance 3, finds floors from {First} to {Last} below its centre`)
end
print("done")
