-- parity: physics=on
-- Which way a rod's limit angles are measured: a block turning about its own attachment, and a rod turning about the fixed one, stay within them. No gravity.
local function Wait(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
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
-- an anchored block and a free one (2 studs a side, density 1: mass 8), joined at their centres
local function Join(Class, Place, Offset)
	local Base, Free = Block(Place, Vector3.one * 2), Block(Place + (Offset or Vector3.zero), Vector3.one * 2, false)
	Base.CanCollide, Free.CanCollide = false, false
	local First, Second = Instance.new("Attachment"), Instance.new("Attachment")
	First.Parent, Second.Parent = Base, Free
	local Made = Instance.new(Class)
	Made.Attachment0, Made.Attachment1 = First, Second
	return Made, Free, Base, First, Second
end
workspace.Gravity = 0
for Row, Case in { { 5, 180, 60 }, { 5, 180, 120 }, { -5, 180, 30 }, { -5, 180, 90 }, { -5, 180, 150 } } do
	local Made, Free, Base, First, Second = Join("RodConstraint", Vector3.new(0, 300 + Row * 30, 0), Vector3.new(Case[1], 0, 0))
	if Case[1] > 0 then
		Second.CFrame = CFrame.Angles(0, math.rad(180), 0)
	end
	Made.Length, Made.LimitsEnabled, Made.LimitAngle0, Made.LimitAngle1 = 5, true, Case[2], Case[3]
	Free.AssemblyAngularVelocity = Vector3.new(0, 0, 1)
	Made.Parent = Base
	local Widest = 0
	for _ = 1, 240 do
		Wait(0.015)
		local Back = First.WorldPosition - Second.WorldPosition
		Widest = math.max(Widest, math.deg(Back:Angle(Second.WorldAxis)))
	end
	print(`the rod goes to {Case[1]} X, LimitAngle1 {Case[3]}: attachment 1's axis and the way back to attachment 0 part by at most {Case[3] + 5} degrees {Widest < Case[3] + 5}, by {Case[3] - 5} at some time {Widest > Case[3] - 5}`)
	Free.Anchored = true
end
for Row, Case in { { 5, 30 }, { 5, 80 } } do
	local Made, Free, Base, First, Second = Join("RodConstraint", Vector3.new(60, 300 + Row * 30, 0), Vector3.new(Case[1], 0, 0))
	Made.Length, Made.LimitsEnabled, Made.LimitAngle0, Made.LimitAngle1 = 5, true, Case[2], 180
	Free.AssemblyLinearVelocity = Vector3.new(0, 5, 0)
	Made.Parent = Base
	local Widest = 0
	for _ = 1, 200 do
		Wait(0.015)
		Widest = math.max(Widest, math.deg((Second.WorldPosition - First.WorldPosition):Angle(First.WorldAxis)))
	end
	print(`LimitAngle0 {Case[2]}: attachment 0's axis and the way to attachment 1 part by at most {Case[2] + 5} degrees {Widest < Case[2] + 5}, by {Case[2] - 5} at some time {Widest > Case[2] - 5}`)
	Free.Anchored = true
end
print("done")
