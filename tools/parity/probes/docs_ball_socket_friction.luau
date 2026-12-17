-- parity: physics=on
-- BallSocketConstraint.MaxFrictionTorque resists turning: a spinning block turns on at 0 and is stopped by a torque. No
-- gravity.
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
workspace.Gravity = 0
for Row, Torque in { 0, 100 } do
	local _, Free = Join("BallSocketConstraint", Vector3.new(0, 80 + Row * 20, 0), { MaxFrictionTorque = Torque })
	Free.AssemblyAngularVelocity = Vector3.new(0, 4, 0)
	Simulate(2)
	-- docs: https://create.roblox.com/docs/reference/engine/classes/BallSocketConstraint#MaxFrictionTorque: "specifies the stiffness of the BallSocketConstraint (how much it resists rotation around its Attachments)."
	print("MaxFrictionTorque", Torque, if Free.AssemblyAngularVelocity.Magnitude > 2 then "still turns" else "stopped")
end
