-- parity: physics=on
-- parity-page: physics group="Studio: constraints"
-- With a small turn left, which way does a soft AlignOrientation start turning?
-- A turned block separates the world's X axis from the attachment's.
local Run = game:GetService("RunService")
local Gravity = workspace.Gravity
workspace.Gravity = 0
local Parts = {}
local function Turn(Name, Axis, Angle, Start, Spin, Two)
	local Part = Instance.new("Part")
	Part.Size = Vector3.one * 2
	Part.CanCollide = false
	Part.CFrame = CFrame.new(0, 200 + #Parts * 5, 0) * (Start or CFrame.identity)
	Part.Parent = workspace
	if Run:IsServer() then Part:SetNetworkOwner(nil) end
	local Drive = Instance.new("AlignOrientation")
	Drive.Mode = Enum.OrientationAlignmentMode.OneAttachment
	Drive.Attachment0 = Instance.new("Attachment", Part)
	Drive.CFrame = CFrame.fromAxisAngle(Axis, Angle) * Part.CFrame.Rotation
	Drive.MaxTorque, Drive.Responsiveness = 1e6, 5
	local Base
	if Two then
		Base = Instance.new("Part")
		Base.Anchored, Base.CanCollide = true, false
		Base.CFrame = CFrame.new(Part.Position) * Drive.CFrame
		Base.Parent = workspace
		Drive.Mode = Enum.OrientationAlignmentMode.TwoAttachment
		Drive.Attachment1 = Instance.new("Attachment", Base)
	end
	if Spin then Part.AssemblyAngularVelocity = Spin end
	Drive.Parent = Part
	table.insert(Parts, {Name, Part, Base})
	return Part, Drive
end

Turn("under 0.01 degrees", Vector3.yAxis, 0.0001745)
Turn("under 0.01 degrees with Y spin", Vector3.yAxis, 0.0001, nil, Vector3.yAxis * 0.02)
Turn("over 0.01 degrees", Vector3.yAxis, 0.0001746)
Turn("negative X goal", Vector3.xAxis, -0.0008)
local Turned = Turn("Y on a turned block", Vector3.yAxis, 0.0008, CFrame.Angles(0, 0, math.pi / 2))
local AboutZ = Turn("below 0.001 radians", Vector3.zAxis, 0.00099)
Turn("0.000999 radians", Vector3.zAxis, 0.000999)
Turn("0.00101 radians", Vector3.zAxis, 0.00101)
Turn("above 0.001 radians", Vector3.zAxis, 0.0011)
Turn("0.002 radians about Y", Vector3.yAxis, 0.002)
Turn("two attachments", Vector3.yAxis, -0.0006, nil, nil, true)
Turn("initial Z spin", Vector3.yAxis, 0.3, nil, Vector3.zAxis * 0.2)
Turn("small with Z spin", Vector3.yAxis, 0.0006, nil, Vector3.zAxis * 0.02)
local Small, Fast = Turn("fast response", Vector3.yAxis, 0.002)
Fast.Responsiveness = 50
local Slow = Turn("slow response", Vector3.yAxis, 0.9)
local Time = 0
repeat Time += Run.PostSimulation:Wait() until Time >= 0.04
for _, Case in Parts do
	local Part = Case[2]
	local Spin = Part.AssemblyAngularVelocity
	local Axis = if Spin.Magnitude < 1e-6 then "still"
		elseif Spin.Unit.X > 0.999 then "+X"
		elseif Spin.Unit.X < -0.999 then "-X"
		elseif Spin.Unit.Y > 0.999 then "+Y"
		elseif Spin.Unit.Z > 0.999 then "+Z"
		else "other"
	print(Case[1], Axis)
end

-- The spin is close to world X, with a small component across the requested axis.
local YGoal, ZGoal = Turned.AssemblyAngularVelocity, AboutZ.AssemblyAngularVelocity
print("Y goal, spin Z/X", if YGoal.X > 0 then string.format("%.6f", YGoal.Z / YGoal.X) else "no X turn")
print("Z goal, spin Y/X", if ZGoal.X > 0 then string.format("%.6f", ZGoal.Y / ZGoal.X) else "no X turn")

-- The rounded speed can read zero before the block has actually stopped.
repeat Time += Run.PostSimulation:Wait() until Time >= 2
print("small turn stopped off axis", Small.AssemblyAngularVelocity == Vector3.zero and math.abs(Small.CFrame.YVector.Z) > 0.0001)
print("slow turn still moving", Slow.AssemblyAngularVelocity.Magnitude > 0.01)
for _, Case in Parts do
	Case[2]:Destroy()
	if Case[3] then Case[3]:Destroy() end
end
workspace.Gravity = Gravity
