-- parity: physics=on
-- BasePart.CanCollide and CanTouch on a falling block: it falls through with CanCollide false, still firing Touched,
-- and fires nothing with CanTouch false.
local function Block(Position, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size or Vector3.new(2, 2, 2)
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0, 0)
	Made.CFrame = if typeof(Position) == "CFrame" then Position else CFrame.new(Position)
	Made.Anchored = Anchored or false
	Made.CanCollide = false
	Made.Parent = workspace
	return Made
end
local function Simulate(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
for Row, Case in { { true, true }, { false, true }, { false, false } } do
	local Floor = Block(Vector3.new(Row * 20, 50, 0), Vector3.new(10, 2, 10), true)
	Floor.CanCollide = true
	local Falling = Block(Vector3.new(Row * 20, 56, 0))
	Falling.CanCollide, Falling.CanTouch = Case[1], Case[2]
	local Touched = false
	Floor.Touched:Connect(function(Other)
		Touched = Touched or Other == Falling
	end)
	Simulate(0.6)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanCollide: "When disabled, other parts can pass through the part uninterrupted."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanTouch: "This property determines if Touched and TouchEnded events fire on the part."
	print("CanCollide", Case[1], "CanTouch", Case[2], if Falling.Position.Y > 51 then "rests on it" else "falls through", "Touched:", Touched)
end
