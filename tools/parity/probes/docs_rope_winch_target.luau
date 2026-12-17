-- parity: physics=on
-- RopeConstraint.WinchEnabled, WinchTarget and WinchSpeed: the winch reels the rope a load hangs from in to its target
-- length, and leaves it alone when off.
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
local function Point(Part, Offset)
	local Made = Instance.new("Attachment")
	Made.CFrame = Offset or CFrame.identity
	Made.Parent = Part
	return Made
end
-- an anchored block and a free one (2 studs a side, density 1: mass 8) at the same place, joined by a constraint
local function Join(Class, Position, Properties, FreeAt)
	local Base, Free = Block(Position, nil, true), Block(FreeAt or Position)
	local Made = Instance.new(Class)
	Made.Attachment0, Made.Attachment1 = Point(Base), Point(Free)
	for Name, Value in Properties or {} do
		Made[Name] = Value
	end
	Made.Parent = Base
	return Made, Free, Base
end
local function Simulate(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
-- the documented number when Value is within a tenth, or 2 %, of it, else Value itself
local function Near(Value, Documented)
	return if math.abs(Value - Documented) <= math.max(0.1, math.abs(Documented) * 0.02) then P.num(Documented) else P.num(Value)
end
for Row, Enabled in { true, false } do
	-- (the load hangs from the rope, so the rope stays taut while it is reeled in)
	local Made, Free = Join("RopeConstraint", Vector3.new(0, 100, Row * 40), { Length = 12 }, Vector3.new(0, 88, Row * 40))
	Simulate(1)
	-- (a WinchResponsiveness of 200 lets it come to its target in the seconds this takes)
	Made.WinchTarget, Made.WinchSpeed, Made.WinchForce, Made.WinchResponsiveness, Made.WinchEnabled = 8, 4, 1e6, 200, Enabled
	Simulate(0.6)
	local Length = Made.Length
	local Time = Simulate(1)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint#WinchSpeed: "A positive desired velocity at which the winch motor changes the rope length."
	print("WinchEnabled", Enabled, "Length shortens by", Near(math.round((Length - Made.Length) / Time * 4) / 4, if Enabled then 4 else 0), "a second")
	Simulate(5)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint#WinchEnabled: "Enables the winch motor which has the effect or reeling in/out the length of the rope to WinchTarget."
	-- docs: https://create.roblox.com/docs/reference/engine/classes/RopeConstraint#WinchTarget: "The target length for the winch motor."
	print("WinchEnabled", Enabled, "ends at Length", Near(Made.Length, 8), "with its load", Near(Made.CurrentDistance, 8), "away")
end
