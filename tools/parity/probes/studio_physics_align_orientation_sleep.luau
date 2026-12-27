-- parity: physics=on
-- parity-page: physics group="Studio: constraints"
-- After six seconds, is each cube exactly still? Measure the pair's remaining turn between attachments.
local Run = game:GetService("RunService")
local Gravity = workspace.Gravity
local Cases = {}
local function Cube(Size, Position, Collide, Anchored)
	local Part = Instance.new("Part")
	Part.Size = Vector3.one * Size
	Part.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Part.Position = Position
	Part.CanCollide, Part.Anchored = Collide, Anchored
	Part.Parent = workspace
	if Run:IsServer() and not Anchored then Part:SetNetworkOwner(nil) end
	return Part
end

local function Start(Kind, Size, Response)
	local Position = Vector3.new(30 * #Cases, 200, 0)
	local Floor = Kind == "floor"
	local Part = Cube(Size, Position, Floor, false)
	local Drive = Instance.new("AlignOrientation")
	Drive.Attachment0 = Instance.new("Attachment", Part)
	Drive.MaxTorque, Drive.Responsiveness = 1e6, Response
	local Goal = if Floor then CFrame.Angles(0, 0.8, 0) else CFrame.Angles(0.4, 0.8, -0.3)
	local Other
	if Kind == "pair" then
		Other = Cube(Size, Position + Vector3.zAxis * 5, false, false)
		Drive.Attachment1 = Instance.new("Attachment", Other)
		Drive.Attachment1.CFrame = Goal
		Drive.ReactionTorqueEnabled = true
	else
		if Floor then Other = Cube(10, Position - Vector3.yAxis * 6, true, true) end
		Drive.Mode = Enum.OrientationAlignmentMode.OneAttachment
		Drive.CFrame = Goal
	end
	Drive.Parent = Part
	table.insert(Cases, { `{Kind} {Size} R{Response}`, Part, Drive, Other })
end

local function Finish()
	local Time = 0
	repeat Time += Run.PostSimulation:Wait() until Time >= 6
	for _, Case in Cases do
		local Name, Part, Drive, Other = table.unpack(Case)
		local Goal = if Drive.Attachment1 then Drive.Attachment1.WorldCFrame.Rotation else Drive.CFrame
		-- Keep the sine as well as the cosine. Near zero the trace alone can round to 3.
		local Delta = Part.CFrame.Rotation:ToObjectSpace(Goal)
		local X, Y, Z = Delta.XVector, Delta.YVector, Delta.ZVector
		local Angle = math.atan2(Vector3.new(Y.Z - Z.Y, Z.X - X.Z, X.Y - Y.X).Magnitude, X.X + Y.Y + Z.Z - 1)
		print(Name, "stopped", Part.AssemblyAngularVelocity == Vector3.zero)
		print(Name, string.format("%.1f degrees", math.deg(Angle)))
		if Drive.Attachment1 then print("reaction stopped", Other.AssemblyAngularVelocity == Vector3.zero) end
		Part:Destroy()
		if Other then Other:Destroy() end
	end
	table.clear(Cases)
end

workspace.Gravity = 0
for _, Response in {100, 150, 200} do Start("free", 2, Response) end
for _, Response in {50, 200} do Start("free", 10, Response) end
Start("pair", 2, 50)
Finish()
workspace.Gravity = 196.2
for _, Response in {50, 200} do Start("floor", 2, Response) end
Finish()
workspace.Gravity = Gravity
