-- parity: physics=on
-- Where a floor sensor finds a post 0.2 wide, and that it says it hit it at its nearest edge; two heights, and a slope.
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
local Cases = {}
for _, Size in { Vector3.new(2, 2, 1), Vector3.new(4, 2, 2) } do
	for _, Z in { 0, 0.3, 0.55, 0.65, 1.05, 1.15 } do
		for _, X in { 0, 0.4, -0.8, 1.05, 1.15, 2.05, 2.15 } do
			local Place = Vector3.new(#Cases * 20, 300, 0)
			local Post = Block(Place + Vector3.new(X, -2.5, Z), Vector3.new(0.2, 1, 0.2))
			table.insert(Cases, { Size, X, Z, Place, Post, (Sensor(Place, Enum.SensorMode.Floor, 4, Size)) })
		end
	end
end
Wait(0.2)
local function Edge(At)
	return math.sign(At) * math.max(math.abs(At) - 0.1, 0)
end
for _, Case in Cases do
	local Made = Case[6]
	local At = Made.HitFrame.Position - Case[4] - Vector3.new(Edge(Case[2]), -2, Edge(Case[3]))
	print(`a root {Case[1]}, a post at {Case[2]} {Case[3]}:`, if Made.SensedPart == Case[5] then `hit at its near edge {At.Magnitude < 0.15}` else "missed")
end
for Index, Step in { 0.5, 0.2, -0.5 } do
	local Place = Vector3.new(Index * 40, 400, 0)
	local Left, Right = Block(Place + Vector3.new(-5, -2.5, 0), Vector3.new(10, 1, 10)), Block(Place + Vector3.new(5, -2.5 + Step, 0), Vector3.new(10, 1, 10))
	Left.Name, Right.Name = "Left", "Right"
	local Made = Sensor(Place, Enum.SensorMode.Floor, 4)
	Wait(0.1)
	print(`a floor {Step} higher on its right:`, Made.SensedPart, Vec(Made.HitFrame.Position - Place, 1), Vec(Made.HitNormal, 2))
end
do
	local Place = Vector3.new(200, 400, 0)
	Block(CFrame.new(Place - Vector3.new(0, 3, 0)) * CFrame.Angles(0, 0, math.rad(30)), Vector3.new(20, 1, 20))
	local Made = Sensor(Place, Enum.SensorMode.Floor, 4)
	Wait(0.1)
	print("a floor sloping 30 degrees:", Vec(Made.HitFrame.Position - Place, 1), Vec(Made.HitNormal, 2), Vec(Made.HitFrame.UpVector, 2))
end
print("done")
