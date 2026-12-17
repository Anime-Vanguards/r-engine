-- parity: physics=on
-- The heights a ladder sensor searches: one rung 0.1 thick, and two a stud apart, at each height from 7 below a root's centre to 6 above it, by LadderSearchHeight, LadderSearchOffset and the root's height.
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
for Row, Case in { { 6, 5, 2, 1 }, { 6, 5, 2, 2 }, { 8, 5, 2, 2 }, { 6, 3, 2, 2 }, { 6, 5, 5, 2 }, { 3, 2, 2, 2 }, { 6, 0, 2, 2 } } do
	local Sensors = {}
	for Step = 0, 130 do
		local Place = Vector3.new(Step * 10, 300, Row * 30)
		Block(Place + Vector3.new(0, -7 + Step * 0.1, -1.5), Vector3.new(3, 0.1, 0.3))
		if Case[4] == 2 then
			Block(Place + Vector3.new(0, -6 + Step * 0.1, -1.5), Vector3.new(3, 0.1, 0.3))
		end
		local Made = Sensor(Place, Enum.SensorMode.Ladder, 4, Vector3.new(2, Case[3], 1))
		Made.LadderSearchHeight, Made.LadderSearchOffset = Case[1], Case[2]
		Sensors[Step] = Made
	end
	Wait(0.1)
	local Heights, Seen, First, Last = {}, {}, nil, nil
	for Step = 0, 130 do
		local Made = Sensors[Step]
		if Made.SensedPart then
			First, Last = First or Step, Step
			local Height = Num(Made.HitFrame.Position.Y - 300, 3)
			if not Seen[Height] then
				Seen[Height] = true
				table.insert(Heights, Height)
			end
		end
	end
	print(`LadderSearchHeight {Case[1]}, LadderSearchOffset {Case[2]}, a root {Case[3]} high, {Case[4]} rungs: the lowest from {if First then Num(-7 + First * 0.1, 1) else "none"} to {if Last then Num(-7 + Last * 0.1, 1) else "none"}`)
	print(`  hit at {#Heights} heights: {table.concat(Heights, " ")}`)
end
print("done")
