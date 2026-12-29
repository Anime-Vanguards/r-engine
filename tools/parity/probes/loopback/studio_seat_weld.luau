-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- How high a Humanoid sits: the SeatWeld's C0 and C1 and the root against the seat, on the server and on a client. A body as an
-- empty HumanoidDescription makes it, R6 and R15, on Seats and VehicleSeats of several sizes. Then rigs of a few parts built here, one
-- thing changed at a time: HipHeight, the sizes, which part is the assembly's root, and for R15 each attachment between the root and
-- the left thigh. Then a seat and a root that change their size, and a C0 a script turns or moves, while the Humanoid sits. Last
-- attachments at infinity and at NaN.
-- members: Seat.Occupant, Humanoid.HipHeight, Humanoid.RigType, JointInstance.C0, JointInstance.C1
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local function Round(Number)
	local Near = math.round(Number * 1000) / 1000
	return if Near == 0 then 0 else Near
end
local function Spot(Point) return `{Round(Point.X)}, {Round(Point.Y)}, {Round(Point.Z)}` end
-- (its Z axis is the seat's Y axis, its Y axis the seat's front)
local UP = CFrame.new(0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -1, 0)
local function Turn(Frame) return if Frame.Rotation == UP then "Z up" else `turned {Spot(Frame.YVector)} / {Spot(Frame.ZVector)}` end
local function Read(Seat)
	local Weld = Seat:FindFirstChild("SeatWeld")
	if not Weld then return "no SeatWeld" end
	local Sits = Seat.CFrame:ToObjectSpace(Weld.Part1.CFrame)
	return `C0 {Spot(Weld.C0.Position)} {Turn(Weld.C0)}, C1 {Spot(Weld.C1.Position)} {Turn(Weld.C1)}, root at {Spot(Sits.Position)}`
end
local SIZES = { V(4, 1, 4), V(4, 2, 4), V(4, 0.4, 4), V(1, 5, 1), V(2, 1, 6) }
--- server
local Players = game:GetService("Players")
local Player = P.player()
local Lane = 0
local Kept = {}
local function Sit(Title, Model, Class, Size, After)
	Lane += 1
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	local Seat = Instance.new(Class)
	Seat.Name, Seat.Anchored, Seat.Size, Seat.CFrame = "Seat" .. Lane, true, Size, CFrame.new(Lane * 12, 50, 100) * CFrame.Angles(0, 0.5, 0)
	Seat.Parent = workspace
	Model:PivotTo(Seat.CFrame * CFrame.new(0, 12, 0))
	Model.Parent = workspace
	Seat:Sit(Humanoid)
	if After then
		After(Seat, Seat:FindFirstChild("SeatWeld"), Humanoid)
	end
	table.insert(Kept, { Title, Seat, Model })
end
local function Body(Rig) return Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType[Rig]) end
local function Piece(Model, Name, Size)
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.CanCollide, Part.Parent = Name, Size, false, Model
	return Part
end
local function Mark(Part, Name, Position)
	local Attachment = Instance.new("Attachment")
	Attachment.Name, Attachment.Position, Attachment.Parent = Name, Position, Part
end
local function Join(Part0, Part1, Offset)
	local Weld = Instance.new("Weld")
	Weld.Part0, Weld.Part1, Weld.C0, Weld.Parent = Part0, Part1, CFrame.new(Offset), Part0
end
local function Humanoid(Model, Rig)
	local New = Instance.new("Humanoid")
	New.RequiresNeck, New.AutomaticScalingEnabled, New.RigType, New.Parent = false, false, Rig, Model
	return New
end
local function R6()
	local Model = Instance.new("Model")
	local Root = Piece(Model, "HumanoidRootPart", V(2, 2, 1))
	Model.PrimaryPart = Root
	Join(Root, Piece(Model, "Torso", V(2, 2, 1)), V(0, 0, 0))
	Join(Root, Piece(Model, "Left Leg", V(1, 2, 1)), V(-0.5, -2, 0))
	Join(Root, Piece(Model, "Right Leg", V(1, 2, 1)), V(0.5, -2, 0))
	return Model, Humanoid(Model, Enum.HumanoidRigType.R6)
end
local function R15()
	local Model = Instance.new("Model")
	local Root, Torso = Piece(Model, "HumanoidRootPart", V(2, 2, 1)), Piece(Model, "LowerTorso", V(2, 0.4, 1))
	local Left, Right = Piece(Model, "LeftUpperLeg", V(1, 1.4, 0.8)), Piece(Model, "RightUpperLeg", V(1, 1.4, 0.8))
	Model.PrimaryPart = Root
	Mark(Root, "RootRigAttachment", V(0, -0.9, 0))
	Mark(Torso, "RootRigAttachment", V(0, -0.2, 0))
	Mark(Torso, "LeftHipRigAttachment", V(-0.5, -0.25, 0))
	Mark(Torso, "RightHipRigAttachment", V(0.5, -0.25, 0))
	Mark(Left, "LeftHipRigAttachment", V(0, 0.5, 0.05))
	Mark(Right, "RightHipRigAttachment", V(0, 0.5, 0.05))
	Join(Root, Torso, V(0, -0.7, 0))
	Join(Torso, Left, V(-0.5, -0.75, 0))
	Join(Torso, Right, V(0.5, -0.75, 0))
	return Model, Humanoid(Model, Enum.HumanoidRigType.R15)
end
local function Built(Title, Make, Edit, After)
	local Model, Of = Make()
	if Edit then
		Edit(Model, Of)
	end
	Sit(`built {if Make == R6 then "R6" else "R15"}, {Title}`, Model, "Seat", SIZES[1], After)
end

for _, Rig in { "R6", "R15" } do
	for _, Class in { "Seat", "VehicleSeat" } do
		for _, Size in SIZES do
			Sit(`{Rig} on a {Class} {Spot(Size)}`, Body(Rig), Class, Size)
		end
	end
end
Built("as it is", R6)
Built("HipHeight 1", R6, function(_, Of) Of.HipHeight = 1 end)
Built("a root 3 high", R6, function(Model) Model.HumanoidRootPart.Size = V(2, 3, 1) end)
Built("a root 1 high, so the Torso is the assembly's root", R6, function(Model) Model.HumanoidRootPart.Size = V(2, 1, 1) end)
Built("a root 1 high with RootPriority 9", R6, function(Model) Model.HumanoidRootPart.Size, Model.HumanoidRootPart.RootPriority = V(2, 1, 1), 9 end)
Built("a Right Leg 5 high with RootPriority 9", R6, function(Model) Model["Right Leg"].Size, Model["Right Leg"].RootPriority = V(1, 5, 1), 9 end)
Built("a root 4 deep", R6, function(Model) Model.HumanoidRootPart.Size = V(2, 2, 4) end)
Built("legs 3 high and 2 deep", R6, function(Model) Model["Left Leg"].Size, Model["Right Leg"].Size = V(1, 3, 2), V(1, 3, 2) end)
Built("no legs", R6, function(Model) Model["Left Leg"]:Destroy() Model["Right Leg"]:Destroy() end)
Built("RigType R15", R6, function(_, Of) Of.RigType = Enum.HumanoidRigType.R15 end)
Built("as it is", R15)
Built("HipHeight 3", R15, function(_, Of) Of.HipHeight = 3 end)
Built("RigType R6", R15, function(_, Of) Of.RigType = Enum.HumanoidRigType.R6 end)
Built("a root 3 high", R15, function(Model) Model.HumanoidRootPart.Size = V(2, 3, 1) end)
Built("a LowerTorso with RootPriority 9", R15, function(Model) Model.LowerTorso.RootPriority = 9 end)
Built("a left thigh 2 deep", R15, function(Model) Model.LeftUpperLeg.Size = V(1, 1.4, 2) end)
Built("a right thigh 2 deep", R15, function(Model) Model.RightUpperLeg.Size = V(1, 1.4, 2) end)
Built("a left thigh 3 high", R15, function(Model) Model.LeftUpperLeg.Size = V(1, 3, 0.8) end)
for _, Case in {
	{ "HumanoidRootPart", "RootRigAttachment" },
	{ "LowerTorso", "RootRigAttachment" },
	{ "LowerTorso", "LeftHipRigAttachment" },
	{ "LowerTorso", "RightHipRigAttachment" },
	{ "LeftUpperLeg", "LeftHipRigAttachment" },
	{ "RightUpperLeg", "RightHipRigAttachment" },
} do
	Built(`{Case[1]}'s {Case[2]} moved by 0.1, 0.2, 0.3`, R15, function(Model) Model[Case[1]][Case[2]].Position += V(0.1, 0.2, 0.3) end)
	Built(`{Case[1]}'s {Case[2]} turned`, R15, function(Model) Model[Case[1]][Case[2]].CFrame *= CFrame.Angles(1, 0, 0) end)
	Built(`{Case[1]} without {Case[2]}`, R15, function(Model) Model[Case[1]][Case[2]]:Destroy() end)
end
for _, Name in { "LowerTorso", "LeftUpperLeg", "RightUpperLeg" } do
	Built(`no {Name}`, R15, function(Model) Model[Name]:Destroy() end)
end
Built("a second LowerTorso, its hip 2 lower", R15, function(Model)
	local Second = Model.LowerTorso:Clone()
	Second:ClearAllChildren()
	Mark(Second, "RootRigAttachment", V(0, -0.2, 0))
	Mark(Second, "LeftHipRigAttachment", V(-0.5, -2.25, 0))
	Second.Parent = Model
	Join(Model.HumanoidRootPart, Second, V(0, -0.7, 0))
end)
Built("a Folder named RootRigAttachment before the root's own", R15, function(Model)
	local Folder = Instance.new("Folder")
	Folder.Name, Folder.Parent = "RootRigAttachment", Model.HumanoidRootPart
	Model.HumanoidRootPart.RootRigAttachment:Destroy()
	Mark(Model.HumanoidRootPart, "RootRigAttachment", V(0, -0.9, 0))
end)
Built("the seat 3 high once it sits", R6, nil, function(Seat) Seat.Size = V(4, 3, 4) end)
Built("the root 4 high once it sits", R6, nil, function(_, Weld) Weld.Part1.Size = V(2, 4, 1) end)
Built("C0 *= CFrame.new(0, 0, 1)", R6, nil, function(_, Weld) Weld.C0 *= CFrame.new(0, 0, 1) end)
Built("C0 *= CFrame.Angles(0, 0, 90 degrees)", R6, nil, function(_, Weld) Weld.C0 *= CFrame.Angles(0, 0, math.pi / 2) end)
Built("C0 = CFrame.new(0, 1, 0)", R6, nil, function(_, Weld) Weld.C0 = CFrame.new(0, 1, 0) end)
Built("a root's RootRigAttachment at math.huge", R15, function(Model) Model.HumanoidRootPart.RootRigAttachment.Position = V(0, math.huge, 0) end)
Built("a left thigh's LeftHipRigAttachment at NaN", R15, function(Model) Model.LeftUpperLeg.LeftHipRigAttachment.Position = V(0, 0.5, 0 / 0) end)
Hold(0.3)
for _, Item in Kept do
	print(`{Item[1]}: {Read(Item[2])}`)
end
P.meet("sits")
P.meet("read")
--- client
local Player = P.player()
P.meet("sits")
Hold(0.3)
for _, Lane in { 1, 2, 11, 12, 21, 23, 26, 31, 36, 62, 64, 67 } do
	local Seat = workspace:WaitForChild("Seat" .. Lane)
	print(`{Seat.Name}, {if Seat.Occupant then Seat.Occupant.RigType.Name else "free"}: {Read(Seat)}`)
end
P.meet("read")
