-- parity: physics=on
-- From how far under its centre a floor sensor on a leaning part finds floors, for parts of two sizes leaning about Z and about X.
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
	return Vector3.new((Column % 100) * 20, 300, Column // 100 * 30)
end
for _, Size in { Vector3.new(2, 2, 1), Vector3.new(2, 4, 1) } do
	for _, About in { "Z", "X" } do
		for _, Turn in { 30, 50, 60, 70, 80, 90 } do
			local Found, Depths = {}, {}
			for Step = 10, 130 do
				local Depth = Step * 0.05
				local Place = Spot()
				local Floor = Block(Place - Vector3.new(0, Depth + 0.5, 0), Vector3.new(16, 1, 16))
				local Lean = if About == "Z" then CFrame.Angles(0, 0, math.rad(Turn)) else CFrame.Angles(math.rad(Turn), 0, 0)
				table.insert(Found, { Depth, (Sensor(CFrame.new(Place) * Lean, Enum.SensorMode.Floor, 3, Size)), Floor })
			end
			Wait(0.1)
			for _, Entry in Found do
				if Entry[2].SensedPart == Entry[3] then
					table.insert(Depths, Num(Entry[1], 2))
				end
				Entry[2].Parent:Destroy()
				Entry[3]:Destroy()
			end
			print(`a part {Size} leaning {Turn} degrees about {About}, SearchDistance 3: finds floors from {Depths[1] or "none"} to {Depths[#Depths] or "none"} below its centre, {#Depths} of them`)
		end
	end
end
print("done")
