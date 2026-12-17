-- parity: physics=on
-- Where a free block spinning into a BallSocketConstraint's or UniversalConstraint's 30 degree limit comes to rest, with Restitution 0, and that it is turned back with Restitution 1. No gravity; the block has mass 8.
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
local function Near(Value, Step)
	local Text = string.format("%g", math.round(Value / Step) * Step)
	return if tonumber(Text) == 0 then "0" else Text
end
workspace.Gravity = 0
local Row = 0
for _, Class in { "BallSocketConstraint", "UniversalConstraint" } do
	for _, Bounce in { 0, 1 } do
		for _, Speed in { 0.5, 2, 8 } do
			Row += 1
			local Made, Free = Join(Class, Vector3.new(Row * 30, 200, 0))
			Made.LimitsEnabled, Made.Restitution = true, Bounce
			local Axis = Vector3.zAxis
			if Class == "UniversalConstraint" then
				Made.MaxAngle = 30
				Free.CFrame *= CFrame.Angles(math.pi / 2, 0, 0)
				Axis = Vector3.yAxis
			else
				Made.UpperAngle = 30
			end
			Free.AssemblyAngularVelocity = Axis * Speed
			Made.Parent = Free
			local function Angle()
				return math.deg(Made.Attachment0.WorldAxis:Angle(Made.Attachment1.WorldAxis))
			end
			local Widest, Time, Back = 0, 0, false
			while Time < 2 do
				Time += game:GetService("RunService").PostSimulation:Wait()
				Widest = math.max(Widest, Angle())
				Back = Back or Free.AssemblyAngularVelocity:Dot(Axis) < -Speed / 2
			end
			print(`{Class}, Restitution {Bounce}, spinning at {Speed}: reaches 25 degrees {Widest > 25}, passes 40 {Widest > 40}, {if Bounce == 0 then "comes to rest at " .. Near(Angle(), 5) .. " to the nearest 5 degrees, turning at " .. Near(Free.AssemblyAngularVelocity.Magnitude, 0.1) else "is turned back at over half its speed " .. tostring(Back)}`)
			Free.Anchored = true
		end
	end
end
print("done")
