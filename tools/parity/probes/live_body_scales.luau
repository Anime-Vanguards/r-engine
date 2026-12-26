-- What a write of an R15 Humanoid's scale values does to its body, before the write returns, for rigs the side makes itself: the
-- parts and attachments it moves, the originals it keeps, joint offsets, HipHeight and accessories; which writes resize it (a
-- value's change, a value put in or taken out, AutomaticScalingEnabled on, coming into the Workspace) and which don't: none before its rig's first time in the Workspace, all after it wherever the rig is
-- members: Humanoid.AutomaticScalingEnabled, Humanoid.HipHeight, Humanoid.RigType, BasePart.Size, Attachment.CFrame, JointInstance.C0, NumberValue.Value
local Run = game:GetService("RunService")
local V = Vector3.new
local function Frames(N) for _ = 1, N do Run.Heartbeat:Wait() end end
local function N(X) return (string.format("%.3f", X + 0):gsub("%.?0+$", ""):gsub("^%-0$", "0")) end
local function T(X) return `{N(X.X)} {N(X.Y)} {N(X.Z)}` end
local Made = 0
local function Attach(Name, At, Parent)
	local A = Instance.new("Attachment")
	A.Name, A.CFrame, A.Parent = Name, if typeof(At) == "CFrame" then At else CFrame.new(At), Parent
	return A
end
local function Box(Name, Size, Parent)
	local P = Instance.new("Part")
	P.Name, P.Size, P.CanCollide, P.Anchored, P.Parent = Name, Size, false, true, Parent
	return P
end
local function Scale(Humanoid, Name, Value, Class)
	local X = Instance.new(Class or "NumberValue")
	X.Name, X.Value, X.Parent = Name, Value, Humanoid
	return X
end
-- a body of plain parts, its Motor6Ds in the child parts; `Shin`: the right lower leg's height
local function Rig(Scales, Shin)
	Made += 1
	local Model, Humanoid = Instance.new("Model"), Instance.new("Humanoid")
	local function Limb(Name, Size, Offset, Holder, Joint)
		local Part = Box(Name, Size, Model)
		Part.Position = V(Made * 20, 300, 0) + Offset
		if not Holder then return Part end
		Part.Anchored = false
		local A1 = Attach(Joint .. "RigAttachment", V(0, Size.Y / 2, 0), Part)
		local A0, Motor = Attach(Joint .. "RigAttachment", Holder.CFrame:ToObjectSpace(Part.CFrame * A1.CFrame), Holder), Instance.new("Motor6D")
		Motor.Name, Motor.Part0, Motor.Part1, Motor.C0, Motor.C1, Motor.Parent = Joint, Holder, Part, A0.CFrame, A1.CFrame, Part
		return Part
	end
	local Root = Limb("HumanoidRootPart", V(2, 2, 1), Vector3.zero)
	local Lower = Limb("LowerTorso", V(2, 0.5, 1), V(0, -0.75, 0), Root, "Root")
	local Upper = Limb("UpperTorso", V(2, 1.5, 1), V(0, 0.25, 0), Lower, "Waist")
	Limb("Head", V(1.25, 1.25, 1.25), V(0, 1.625, 0), Upper, "Neck")
	for Side, Sign in { Left = -1, Right = 1 } do
		local Long = if Side == "Right" and Shin then Shin else 0.75
		Limb(Side .. "UpperArm", V(1, 1, 1), V(Sign * 1.5, 0.5, 0), Upper, Side .. "Shoulder")
		local Thigh = Limb(Side .. "UpperLeg", V(1, 1, 1), V(Sign / 2, -1.5, 0), Lower, Side .. "Hip")
		local Calf = Limb(Side .. "LowerLeg", V(1, Long, 1), V(Sign / 2, -2 - Long / 2, 0), Thigh, Side .. "Knee")
		Limb(Side .. "Foot", V(1, 0.25, 1), V(Sign / 2, -2.125 - Long, 0), Calf, Side .. "Ankle")
	end
	Humanoid.RigType, Humanoid.HipHeight = Enum.HumanoidRigType.R15, 2
	for Name, Value in Scales or {} do Scale(Humanoid, Name, Value) end
	Model.Name, Model.PrimaryPart, Humanoid.Parent = "Rig", Root, Model
	return Model, Humanoid
end
local function See(Label, Model)
	local Root, Upper = Model:FindFirstChild("HumanoidRootPart"), Model.UpperTorso
	local Neck = Model.Head:FindFirstChild("NeckRigAttachment")
	print(`{Label} | root {if Root then T(Root.Size) .. " at " .. N(Root.RootRigAttachment.Position.Y) else "none"} | head {T(Model.Head.Size)}{if Neck then " neck " .. N(Neck.Position.Y) else ""} | torso {T(Upper.Size)} shoulder {T(Upper.RightShoulderRigAttachment.Position)}`
		.. ` | arm {T(Model.RightUpperArm.Size)} | legs {N(Model.LeftLowerLeg.Size.Y)} {N(Model.RightLowerLeg.Size.Y)} | knee {N(Model.RightLowerLeg.RightKneeRigAttachment.Position.Y)} joint {T(Model.RightLowerLeg.RightKnee.C0.Position)} | hip {N(Model.Humanoid.HipHeight)}`)
end
-- each value on its own, put into a rig in the Workspace that has none
for _, Case in { { "BodyHeightScale", 1.5 }, { "BodyWidthScale", 1.5 }, { "BodyDepthScale", 1.5 }, { "HeadScale", 1.5 }, { "BodyTypeScale", 1 }, { "BodyProportionScale", 1 } } do
	local Model, Humanoid = Rig()
	Model.Parent = workspace
	Frames(2)
	Scale(Humanoid, Case[1], 1)
	See(`{Case[1]} put in at 1`, Model)
	Humanoid[Case[1]].Value = Case[2]
	See(`{Case[1]} {Case[2]}`, Model)
	Humanoid[Case[1]]:Destroy()
	See(`{Case[1]} taken out`, Model)
	Model:Destroy()
end
-- together, and past their ends
do
	local Model, Humanoid = Rig({ BodyHeightScale = 1, BodyWidthScale = 1, BodyDepthScale = 1, HeadScale = 1, BodyTypeScale = 0, BodyProportionScale = 0 })
	Model.Parent = workspace
	for _, Write in {
		{ "BodyTypeScale", 0.5 }, { "BodyProportionScale", 0.5 }, { "BodyHeightScale", 1.25 }, { "BodyWidthScale", 0.75 }, { "HeadScale", 1.5 }, { "BodyTypeScale", 2 }, { "BodyProportionScale", -1 },
		{ "BodyTypeScale", -1 }, { "HeadScale", 1 }, { "BodyWidthScale", 1 }, { "BodyHeightScale", 0 }, { "BodyHeightScale", -1 }, { "BodyHeightScale", 0 / 0 }, { "BodyHeightScale", 1 },
	} do
		Humanoid[Write[1]].Value = Write[2]
		See(`{Write[1]} = {Write[2]}`, Model)
	end
	Model:Destroy()
end
-- the first resize of a body that keeps no originals takes its attachments as scaled already; legs of two lengths are evened out
for _, Shin in { false, 1.25 } do
	local Model, Humanoid = Rig({ BodyHeightScale = 1.5, BodyWidthScale = 1.5 }, Shin)
	Model.Parent = workspace
	See(`in at 1.5{if Shin then ", a longer leg" else ""}`, Model)
	Humanoid.BodyHeightScale.Value = 1
	See(`then 1{if Shin then ", a longer leg" else ""}`, Model)
	Model:Destroy()
end
-- which writes resize: a mark on the torso's size shows whether one did
do
	local Model, Humanoid = Rig({ BodyHeightScale = 1.5 })
	Model.Parent = workspace
	local Height = Humanoid.BodyHeightScale
	local function Try(Label, Write)
		Model.UpperTorso.Size = V(3, 3, 3)
		Write()
		local Now = T(Model.UpperTorso.Size)
		Frames(2)
		print(`{Label} | {if Now == "3 3 3" then "nothing" else Now}{if T(Model.UpperTorso.Size) ~= Now then ", later " .. T(Model.UpperTorso.Size) else ""}`)
	end
	Try("the same value", function() Height.Value = 1.5 end)
	Try("another value", function() Height.Value = 1.25 end)
	Try("a scale renamed", function() Height.Name = "Other" end)
	Try("named back", function() Height.Name = "BodyHeightScale" end)
	Try("a scale out", function() Height.Parent = nil end)
	Try("in again", function() Height.Parent = Humanoid end)
	Try("an IntValue", function() Scale(Humanoid, "BodyWidthScale", 2, "IntValue") end)
	Try("RigType R6", function() Humanoid.RigType = Enum.HumanoidRigType.R6 end)
	Try("a value as R6", function() Height.Value = 2 end)
	Try("RigType R15", function() Humanoid.RigType = Enum.HumanoidRigType.R15 end)
	Try("scaling off", function() Humanoid.AutomaticScalingEnabled = false end)
	Try("a value while off", function() Height.Value = 1.5 end)
	Try("scaling on", function() Humanoid.AutomaticScalingEnabled = true end)
	Try("out of the game and into ReplicatedStorage", function() Model.Parent = nil Model.Parent = game:GetService("ReplicatedStorage") end)
	Try("a value there", function() Height.Value = 2 end)
	Try("into the Workspace", function() Model.Parent = workspace end)
	Try("the Humanoid out", function() Humanoid.Parent = nil end)
	Try("a value while out", function() Height.Value = 1 end)
	Try("the Humanoid in", function() Humanoid.Parent = Model end)
	Model:Destroy()
	Model, Humanoid = Rig({ BodyHeightScale = 1 })
	Height = Humanoid.BodyHeightScale
	Try("a value of a rig that was never in the Workspace", function() Height.Value = 1.5 end)
	Try("such a rig into ReplicatedStorage", function() Model.Parent = game:GetService("ReplicatedStorage") end)
	Try("a value of it there", function() Height.Value = 2 end)
	Try("it into the Workspace", function() Model.Parent = workspace end)
	Model:Destroy()
end
-- the parts and attachments a resize takes: the model's own parts, and every attachment below them in its part's space
do
	local Model, Humanoid = Rig({ BodyHeightScale = 1, BodyWidthScale = 1, HeadScale = 1 })
	local Folder, Inner = Instance.new("Folder"), Instance.new("Model")
	Folder.Parent, Inner.Parent = Model, Model
	local Loose, InFolder, InModel, InLimb = Box("Loose", V(1, 1, 1), Model), Box("A", V(1, 1, 1), Folder), Box("B", V(1, 1, 1), Inner), Box("C", V(1, 1, 1), Model.UpperTorso)
	local OnLoose, Deep = Attach("P", V(1, 1, 1), Loose), Attach("P", V(1, 1, 1), InLimb)
	local Outer = Attach("P", CFrame.new(1, 1, 1) * CFrame.Angles(0, 0, math.pi / 2), Model.UpperTorso)
	local Nested, OnRoot = Attach("P", V(0.5, 0.25, 0), Outer), Attach("P", V(1, 1, 1), Model.HumanoidRootPart)
	local function Print(Label)
		print(`{Label} | parts: the model's {T(Loose.Size)}, a Folder's {T(InFolder.Size)}, a Model's {T(InModel.Size)}, a limb's {T(InLimb.Size)} | attachments: {T(OnLoose.Position)}, on the root {T(OnRoot.Position)}, on the limb's part {T(Deep.Position)}, turned {T(Outer.Position)}, in it {T(Nested.Position)}`)
	end
	Model.Parent = workspace
	Print("as made")
	Humanoid.BodyHeightScale.Value = 1.5
	Print("height 1.5")
	Humanoid.BodyWidthScale.Value = 2
	Print("width 2")
	-- (one made now is taken as scaled already; a moved one goes back; an original written is used)
	local Late = Attach("Late", V(1, 1.5, 1), Model.UpperTorso)
	Outer.Position, OnRoot.Position, Loose.OriginalSize.Value = V(5, 5, 5), V(5, 5, 5), V(2, 2, 2)
	Humanoid.BodyHeightScale.Value = 1
	Print("height 1")
	print(`made at width 2, height 1.5: {T(Late.Position)}, kept as {T(Late.OriginalPosition.Value)}`)
	Model:Destroy()
end
-- the original an attachment that keeps none gets, by the values beside a height of 1.5: before the first resize and after it
for _, Beside in { "none", "BodyWidthScale", "BodyDepthScale", "HeadScale", "BodyTypeScale", "BodyProportionScale", "BodyProportionScale as an IntValue" } do
	local Name = string.match(Beside, "^%a+")
	local Model, Humanoid = Rig({ BodyHeightScale = 1.5 })
	if Beside ~= "none" then Scale(Humanoid, Name, if Name == "BodyTypeScale" or Name == "BodyProportionScale" then 0 else 1, if string.find(Beside, "IntValue") then "IntValue" else nil) end
	local Early = Attach("Early", V(0, 0.75, 0), Model.UpperTorso)
	Model.Parent = workspace
	local Late = Attach("Late", V(0, 0.75, 0), Model.UpperTorso)
	Humanoid.BodyHeightScale.Value = 3
	print(`an attachment at 0.75, beside {Beside} | made before {N(Early.Position.Y)}, kept as {N(Early.OriginalPosition.Value.Y)} | after {N(Late.Position.Y)}, kept as {N(Late.OriginalPosition.Value.Y)}`)
	Model:Destroy()
end
-- without a root part
do
	local Model, Humanoid = Rig({ BodyHeightScale = 1 })
	Model.HumanoidRootPart.Name = "Middle"
	Model.Parent = workspace
	Humanoid.BodyHeightScale.Value = 1.5
	See("no root part, height 1.5", Model)
	print("the part that was it", T(Model.Middle.Size))
	Model:Destroy()
end
-- under a WorldModel in the Workspace: a world of its own, whose bodies no scale value sizes
do
	local Model, Humanoid = Rig({ BodyHeightScale = 1 })
	local World = Instance.new("WorldModel")
	World.Parent = workspace
	Model.Parent = World
	Humanoid.BodyHeightScale.Value = 1.5
	See("in a WorldModel, height 1.5", Model)
	Model.Parent = workspace
	See("then in the Workspace", Model)
	World:Destroy()
	Model:Destroy()
end
-- accessories: the Handle and its attachment go with the part it is joined to
do
	local Model, Humanoid = Rig({ BodyHeightScale = 1, BodyWidthScale = 1, HeadScale = 1, BodyTypeScale = 0 })
	local Handles = {}
	for _, On in { { "Head", "HatAttachment" }, { "UpperTorso", "BodyBackAttachment" } } do
		local Hat = Instance.new("Accessory")
		local Handle = Box("Handle", V(1, 1, 1), Hat)
		Handle.Anchored = false
		Attach(On[2], V(0.25, -0.5, 0.25), Handle)
		Attach(On[2], V(0, 0.5, 0), Model[On[1]])
		Hat.Parent = Model
		table.insert(Handles, Handle)
	end
	Model.Parent = workspace
	for _, Write in { { "BodyHeightScale", 1 }, { "BodyHeightScale", 1.5 }, { "HeadScale", 2 }, { "BodyTypeScale", 1 }, { "BodyWidthScale", 0.5 }, { "BodyHeightScale", 1 } } do
		Humanoid[Write[1]].Value = Write[2]
		print(`accessories, {Write[1]} {Write[2]} | head's {T(Handles[1].Size)} at {T(Handles[1].HatAttachment.Position)} | back's {T(Handles[2].Size)} at {T(Handles[2].BodyBackAttachment.Position)}`)
	end
	Model:Destroy()
end
-- a description's body
do
	local Model = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	Model.HumanoidRootPart.Anchored = true
	Model:PivotTo(CFrame.new(0, 300, 50))
	Model.Parent = workspace
	local function Print(Label)
		local Friction = Model.Head:FindFirstChildWhichIsA("BallSocketConstraint", true) or Model.UpperTorso:FindFirstChildWhichIsA("BallSocketConstraint", true)
		print(`{Label} | root {T(Model.HumanoidRootPart.Size)} at {N(Model.HumanoidRootPart.RootRigAttachment.Position.Y)} | head {T(Model.Head.Size)} | torso {T(Model.UpperTorso.Size)} | leg {T(Model.RightLowerLeg.Size)} | hip {N(Model.Humanoid.HipHeight)} | friction {if Friction then N(Friction.MaxFrictionTorque) else "none"}`)
	end
	Print("a description's body")
	for _, Write in { { "BodyHeightScale", 1.25 }, { "BodyWidthScale", 0.75 }, { "BodyTypeScale", 0 }, { "BodyProportionScale", 0 }, { "HeadScale", 1.5 }, { "BodyHeightScale", 1 } } do
		Model.Humanoid[Write[1]].Value = Write[2]
		Print(`{Write[1]} {Write[2]}`)
	end
	Model:Destroy()
end
