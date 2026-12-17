-- parity: physics=on
-- What a winch does to its rope's Length and its load: how fast Length changes for each WinchSpeed, where both end, and a load that WinchForce can't hold.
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
local function Near(Value, Step)
	local Text = string.format("%g", math.round(Value / Step) * Step)
	return if tonumber(Text) == 0 then "0" else Text
end

for Row, Speed in { 2, 4, 8 } do
	local Made, Free, Base = Join("RopeConstraint", Vector3.new(Row * 20, 500, 0), Vector3.new(0, -20, 0))
	Made.Length = 20
	Made.Parent = Base
	Wait(1)
	Made.WinchTarget, Made.WinchSpeed, Made.WinchForce, Made.WinchEnabled = 4, Speed, 1e6, true
	Wait(0.6)
	local Length, Distance = Made.Length, Made.CurrentDistance
	local Time = Wait(2)
	print(`WinchSpeed {Speed}: Length changes by {Near((Made.Length - Length) / Time, 0.25)} a second and the load's distance by {Near((Made.CurrentDistance - Distance) / Time, 0.25)}`)
	Free.Anchored = true
end
do
	local Made, Free, Base = Join("RopeConstraint", Vector3.new(80, 500, 0), Vector3.new(0, -10, 0))
	Made.Length = 10
	Made.WinchTarget, Made.WinchSpeed, Made.WinchForce, Made.WinchEnabled = 18, 4, 1e6, true
	Made.Parent = Base
	Wait(4)
	print(`letting out to 18 for 4 seconds: the load is at {Num(Made.CurrentDistance, 1)}, ahead of Length {Made.Length < 15.5}`)
	Made.WinchEnabled = false
	Wait(1)
	print(`the winch off: the load is back at Length {math.abs(Made.CurrentDistance - Made.Length) < 0.1}`)
	Free.Anchored = true
end
do
	local Made, Free, Base = Join("RopeConstraint", Vector3.new(120, 500, 0), Vector3.new(0, -10, 0))
	Made.Length, Made.WinchTarget, Made.WinchSpeed, Made.WinchForce, Made.WinchEnabled = 10, 4, 4, 1000, true
	Made.Parent = Base
	Wait(2)
	print(`WinchForce 1000 under the load's weight of 1570: it falls past Length {Made.CurrentDistance > 50}`)
	Free.Anchored = true
end
do
	local Made, Free, Base = Join("RopeConstraint", Vector3.new(140, 500, 0), Vector3.new(0, -4, 0))
	Made.Length, Made.WinchTarget, Made.WinchSpeed, Made.WinchForce, Made.WinchEnabled = 10, 8, 4, 1e6, true
	Made.Parent = Base
	Wait(0.1)
	print(`a slack rope with a winch: its load falls freely {Free.AssemblyLinearVelocity.Y < -10}`)
	Wait(3)
	print(`and hangs from it: Length {Near(Made.Length, 0.5)}, distance {Near(Made.CurrentDistance, 0.5)}`)
	Free.Anchored = true
end
print("done")
