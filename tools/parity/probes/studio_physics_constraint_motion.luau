-- parity: physics=on
-- Where a block ends for AlignOrientation axes written in either order, and how fast an AnimationConstraint that is not kinematic moves and turns a block of mass 8 along and about one axis, two and three, and with Attachment0 turned. No gravity.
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
workspace.Gravity = 0
local Wanted = CFrame.Angles(0.4, 0.8, -0.3)
for Row, Order in { { "PrimaryAxis", "SecondaryAxis" }, { "SecondaryAxis", "PrimaryAxis" } } do
	local Free = Block(Vector3.new(Row * 30, 200, 0), Vector3.one * 2, false)
	Free.CanCollide = false
	local Point = Instance.new("Attachment")
	Point.Parent = Free
	local Made = Instance.new("AlignOrientation")
	Made.Mode, Made.Attachment0, Made.MaxTorque, Made.Responsiveness = Enum.OrientationAlignmentMode.OneAttachment, Point, 1e6, 50
	for _, Name in Order do
		Made[Name] = if Name == "PrimaryAxis" then Wanted.XVector else Wanted.YVector
	end
	Made.Parent = Free
	Wait(3)
	local _, Angle = Free.CFrame.Rotation:ToObjectSpace(Wanted):ToAxisAngle()
	print(`{Order[1]} then {Order[2]}: the block ends {Num(math.deg(Angle), 1)} degrees from the frame of those axes, turning at {Num(Free.AssemblyAngularVelocity.Magnitude, 2)}`)
	Free.Anchored = true
end
local Row = 0
local function Pulled(Name, Turned, Work)
	Row += 1
	local Made, Free, Base, First = Join("AnimationConstraint", Vector3.new(Row * 30, 300, 0))
	First.CFrame = Turned
	Made.IsKinematic = false
	local Turns = Work(Made)
	Made.Parent = Free
	local function Speed()
		return if Turns then Free.AssemblyAngularVelocity.Magnitude else Free.AssemblyLinearVelocity.Magnitude
	end
	Wait(0.1)
	local Before = Speed()
	local Time = Wait(0.3)
	print(`AnimationConstraint, {Name}: {if Turns then "turns" else "moves"} faster by {Near((Speed() - Before) / Time, Turns or 0.5)} each second{if Turns == 5 then ", to the nearest 5" else ""}`)
	Free.Anchored = true
end
local Level, Tipped = CFrame.identity, CFrame.Angles(0, 0, math.rad(45))
local function Force(Limit, Goal)
	return function(Made)
		Made.MaxForce, Made.AngularStrength, Made.Transform = Limit, 0, CFrame.new(Goal)
	end
end
local function Torque(Limit, Goal, Step)
	return function(Made)
		Made.MaxTorque, Made.LinearStrength, Made.Transform = Limit, 0, Goal
		return Step or 1
	end
end
Pulled("MaxForce 80 towards 500 0 0", Level, Force(80, Vector3.new(500, 0, 0)))
Pulled("MaxForce 80 towards 300 400 0", Level, Force(80, Vector3.new(300, 400, 0)))
Pulled("MaxForce 80 towards 300 300 300", Level, Force(80, Vector3.new(300, 300, 300)))
Pulled("MaxForce 80 towards 500 50 0", Level, Force(80, Vector3.new(500, 50, 0)))
Pulled("MaxForce 80 towards the world's 500 0 0, Attachment0 turned 45 degrees about Z", Tipped, Force(80, Tipped:Inverse() * Vector3.new(500, 0, 0)))
Pulled("MaxForce 80 towards the world's 354 354 0, Attachment0 turned 45 degrees about Z", Tipped, Force(80, Tipped:Inverse() * Vector3.new(354, 354, 0)))
Pulled("MaxTorque 80 about Y", Level, Torque(80, CFrame.Angles(0, 3, 0)))
Pulled("MaxTorque 80 about 1 1 0", Level, Torque(80, CFrame.fromAxisAngle(Vector3.new(1, 1, 0).Unit, 3)))
Pulled("MaxTorque 80 about 1 1 1", Level, Torque(80, CFrame.fromAxisAngle(Vector3.new(1, 1, 1).Unit, 3), 5))
Pulled("MaxTorque 80 about the world's Y, Attachment0 turned 45 degrees about Z", Tipped, Torque(80, CFrame.fromAxisAngle(Tipped:Inverse() * Vector3.yAxis, 3), 5))
print("done")
