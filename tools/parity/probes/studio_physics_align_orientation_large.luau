-- parity: physics=on
-- parity-page: physics group="Studio: constraints"
-- Which bodies fall asleep while their spin still changes: large free cubes that a soft AlignOrientation shakes to and fro at its goal, and
-- small ones that a weak Torque turns ever faster (the number is studs/s² at the cube's corner): free, one of a pair that exchanges
-- reaction torque, on a smooth floor and on a hinge.
local Run = game:GetService("RunService")
local Gravity = workspace.Gravity
workspace.Gravity = 0
local ROOT3 = math.sqrt(3)
local Cases, Bases = {}, {}
local Along = 0
local function Cube(Size, Position)
	local Part = Instance.new("Part")
	Part.Size = Vector3.one * Size
	Part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Part.Position = Position
	Part.CanCollide = false
	Part.Parent = workspace
	if Run:IsServer() then
		Part:SetNetworkOwner(nil)
	end
	return Part
end
local function Place(Size)
	Along += Size + 20
	return Vector3.new(Along, 300, 0)
end
-- (a solid cube's inertia: mass times its side squared over six)
local function Inertia(Part)
	return Part.AssemblyMass * Part.Size.X ^ 2 / 6
end
local function Drive(Part, Response, Torque)
	local Made = Instance.new("AlignOrientation")
	Made.Attachment0 = Instance.new("Attachment", Part)
	Made.MaxTorque, Made.Responsiveness = Torque, Response
	return Made
end
local function Push(Part, Torque)
	local Made = Instance.new("Torque")
	Made.Attachment0 = Instance.new("Attachment", Part)
	Made.RelativeTo = Enum.ActuatorRelativeTo.World
	Made.Torque = Vector3.yAxis * Torque
	Made.Parent = Part
end

local Goal = CFrame.Angles(0.4, 0.8, -0.3)
for _, Pick in { { 10, 150 }, { 20, 100 }, { 20, 150 }, { 20, 200 }, { 40, 80 }, { 40, 120 }, { 40, 150 }, { 40, 200 }, { 100, 150 } } do
	local Size, Response = Pick[1], Pick[2]
	local Part = Cube(Size, Place(Size))
	local Made = Drive(Part, Response, math.huge)
	Made.Mode, Made.CFrame = Enum.OrientationAlignmentMode.OneAttachment, Goal
	Made.Parent = Part
	table.insert(Cases, { Name = `{Size} studs, Responsiveness {Response}`, Part = Part })
end
for _, Rim in { 0.2, 0.5, 1.2, 2 } do
	local At = Place(2)
	local Part, Other = Cube(2, At), Cube(2, At + Vector3.zAxis * 5)
	local Made = Drive(Part, 50, 1e6)
	Made.Attachment1, Made.ReactionTorqueEnabled = Instance.new("Attachment", Other), true
	Made.Parent = Part
	Push(Part, 2 * Inertia(Part) * Rim / ROOT3)
	table.insert(Cases, { Name = `pair pushed at {Rim}`, Part = Part, Other = Other })
	for _, Kind in { "free", "floor", "hinge" } do
		local Spot = Place(8)
		local Lone = Cube(2, Spot)
		Push(Lone, Inertia(Lone) * Rim / ROOT3)
		if Kind ~= "free" then
			local Base = Instance.new("Part")
			Base.Anchored, Base.CustomPhysicalProperties = true, PhysicalProperties.new(1, 0, 0, 100, 1)
			Base.Size, Base.Position, Base.Parent = Vector3.new(12, 2, 12), Spot - Vector3.yAxis * (if Kind == "floor" then 2 else 5), workspace
			table.insert(Bases, Base)
			if Kind == "floor" then
				Lone.CanCollide, Lone.CustomPhysicalProperties = true, Base.CustomPhysicalProperties
				local Weight = Instance.new("VectorForce")
				Weight.Attachment0 = Instance.new("Attachment", Lone)
				Weight.RelativeTo, Weight.ApplyAtCenterOfMass = Enum.ActuatorRelativeTo.World, true
				Weight.Force, Weight.Parent = Vector3.yAxis * -50 * Lone.AssemblyMass, Lone
			else
				local Hinge = Instance.new("HingeConstraint")
				Hinge.Attachment0, Hinge.Attachment1 = Instance.new("Attachment", Base), Instance.new("Attachment", Lone)
				Hinge.Attachment0.Position = Vector3.yAxis * 5
				Hinge.Attachment0.Axis, Hinge.Attachment1.Axis = Vector3.yAxis, Vector3.yAxis
				Hinge.Parent = Base
			end
		end
		table.insert(Cases, { Name = `{Kind} pushed at {Rim}`, Part = Lone })
	end
end

local Time = 0
repeat
	Time += Run.PostSimulation:Wait()
until Time >= 6
local function Still(Part)
	return Part.AssemblyAngularVelocity == Vector3.zero
end
for _, Case in Cases do
	print(Case.Name, "still", Still(Case.Part), if Case.Other then `other {Still(Case.Other)}` else "")
end
for _, Case in Cases do
	Case.Part:Destroy()
	if Case.Other then
		Case.Other:Destroy()
	end
end
for _, Base in Bases do
	Base:Destroy()
end
workspace.Gravity = Gravity
