-- Where a live R15 body's scales end: Humanoids whose parent is no character, a body that Model:ScaleTo sized out of the Workspace, the
-- least heights a body stands on, the friction of its sockets, scales past every size, and a rig that leaves the Workspace's world.
-- What the ordinary scales do is live_body_scales
-- members: Humanoid.AutomaticScalingEnabled, Humanoid.HipHeight, BasePart.Size, Model:ScaleTo, NumberValue.Value, BallSocketConstraint.MaxFrictionTorque
local V = Vector3.new
local function N(X, Digits)
	if X ~= X then return "nan" end
	return (string.format(`%.{Digits or 3}f`, X + 0):gsub("%.?0+$", ""):gsub("^%-0$", "0"))
end
local function T(X) return `{N(X.X)} {N(X.Y)} {N(X.Z)}` end
local Made = 0
local function Attach(Name, At, Parent)
	local A = Instance.new("Attachment")
	A.Name, A.Position, A.Parent = Name, At, Parent
	return A
end
local function Box(Name, Size, Parent)
	local P = Instance.new("Part")
	P.Name, P.Size, P.CanCollide, P.Anchored, P.Parent = Name, Size, false, true, Parent
	return P
end
local function Scale(Humanoid, Name, Value)
	local X = Instance.new("NumberValue")
	X.Name, X.Value, X.Parent = Name, Value, Humanoid
	return X
end
local function Person(Scales)
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType, Humanoid.HipHeight, Humanoid.EvaluateStateMachine = Enum.HumanoidRigType.R15, 2, false
	for Name, Value in Scales do Scale(Humanoid, Name, Value) end
	return Humanoid
end
-- a body of plain parts in Model, its Motor6Ds in the child parts
local function Fill(Model, Tall, Sole)
	Made += 1
	local function Limb(Name, Size, Offset, Holder, Joint)
		local Part = Box(Name, Size, Model)
		Part.Position = V(Made * 20, 300, 0) + Offset
		if not Holder then return Part end
		Part.Anchored = false
		local A1 = Attach(Joint .. "RigAttachment", V(0, Size.Y / 2, 0), Part)
		local A0, Motor = Attach(Joint .. "RigAttachment", Holder.CFrame:PointToObjectSpace(Part.CFrame * A1.Position), Holder), Instance.new("Motor6D")
		Motor.Name, Motor.Part0, Motor.Part1, Motor.C0, Motor.C1, Motor.Parent = Joint, Holder, Part, A0.CFrame, A1.CFrame, Part
		return Part
	end
	local Root = Limb("HumanoidRootPart", V(2, Tall or 2, 1), Vector3.zero)
	local Lower = Limb("LowerTorso", V(2, 0.5, 1), V(0, -0.75, 0), Root, "Root")
	local Upper = Limb("UpperTorso", V(2, 1.5, 1), V(0, 0.25, 0), Lower, "Waist")
	Limb("Head", V(1.25, 1.25, 1.25), V(0, 1.625, 0), Upper, "Neck")
	for Side, Sign in { Left = -1, Right = 1 } do
		local Thigh = Limb(Side .. "UpperLeg", V(1, 1, 1), V(Sign / 2, -1.5, 0), Lower, Side .. "Hip")
		local Calf = Limb(Side .. "LowerLeg", V(1, 0.75, 1), V(Sign / 2, -2.375, 0), Thigh, Side .. "Knee")
		Limb(Side .. "Foot", V(1, Sole or 0.25, 1), V(Sign / 2, -2.75 - (Sole or 0.25) / 2, 0), Calf, Side .. "Ankle")
	end
	return Root
end
local function Rig(Scales, Tall, Sole)
	local Model = Instance.new("Model")
	Model.PrimaryPart = Fill(Model, Tall, Sole)
	local Humanoid = Person(Scales)
	Humanoid.Parent = Model
	return Model, Humanoid
end
local function Kept(Part)
	local Original = Part:FindFirstChild("OriginalSize")
	return if Original then `kept {T(Original.Value)}` else "none kept"
end
local function See(Label, Model, Humanoid)
	local Hat = Model:FindFirstChildOfClass("Accessory")
	print(`{Label} | root {T(Model.HumanoidRootPart.Size)} at {N(Model.HumanoidRootPart.RootRigAttachment.Position.Y)} | head {T(Model.Head.Size)} | torso {T(Model.UpperTorso.Size)}, {Kept(Model.UpperTorso)}, neck {T(Model.UpperTorso.NeckRigAttachment.Position)}, joint {T(Model.Head.Neck.C0.Position)} | hip {N(Humanoid.HipHeight)}`
		.. (if Hat then ` | hat {T(Hat.Handle.Size)} at {T(Hat.Handle.HatAttachment.Position)}` else ""))
end

-- what holds the Humanoid: a part of no limb's name, an UpperTorso with an attachment and a part one level down
for _, How in { "a Model", "a Model and a root part", "a Folder", "a Folder and a root part", "a Folder and a whole body", "a Tool", "an Accessory", "a Part", "a Configuration", "the Workspace", "the Workspace and a root part", "a Humanoid" } do
	local Class = string.match(How, "^an? (%a+)")
	local Holder = if Class then Instance.new(Class) else workspace
	local Mine = {}
	if string.find(How, "whole") then Fill(Holder) end
	for _, Name in { "Loose", "UpperTorso", if string.find(How, "root") then "HumanoidRootPart" else nil } do
		table.insert(Mine, Holder:FindFirstChild(Name) or Box(Name, V(2, 1, 1), Holder))
	end
	local Inner = Box("Inner", V(1, 1, 1), Mine[1])
	local Point = Attach("Point", V(0, 0.5, 0), Mine[2])
	local Humanoid = Person({ BodyHeightScale = 1.5 })
	local function Print(Label)
		local Out = {}
		for _, Part in Mine do table.insert(Out, `{Part.Name} {T(Part.Size)}, {Kept(Part)}`) end
		print(`{How}, {Label} | {table.concat(Out, " | ")} | point {T(Point.Position)} | inner {T(Inner.Size)} | hip {N(Humanoid.HipHeight)}`)
	end
	Humanoid.Parent = Holder
	if Class then Holder.Parent = workspace end
	Print("in")
	Humanoid.BodyHeightScale.Value = 2
	Print("height 2")
	Humanoid:Destroy()
	for _, Part in Mine do Part:Destroy() end
	if Class then Holder:Destroy() end
end

-- Model:ScaleTo out of the Workspace, by the scale values the Humanoid holds, for a body that was in it and one that never was
for _, Names in { { "BodyHeightScale" }, { "BodyWidthScale" }, { "HeadScale" }, { "BodyTypeScale" }, { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale" } } do
	for _, Value in { 1, 1.5 } do
		if Names[1] == "BodyTypeScale" and Value ~= 1 then continue end
		for _, Before in { "sized before", "never sized" } do
			local Scales = {}
			for _, Name in Names do Scales[Name] = if Name == "BodyTypeScale" then 0 else Value end
			local Model, Humanoid = Rig(Scales)
			local Label = `{table.concat(Names, " ")} {Value}, {Before}`
			if Before == "sized before" then
				Model.Parent = workspace
				Model.Parent = nil
			end
			Model:ScaleTo(2)
			local Now = Humanoid[Names[1]].Value
			See(`{Label}, ScaleTo 2`, Model, Humanoid)
			Model.Parent = workspace
			See(`{Label}, value {N(Now)}, in the Workspace`, Model, Humanoid)
			Model:ScaleTo(3)
			See(`{Label}, ScaleTo 3 there`, Model, Humanoid)
			Scale(Humanoid, "BodyProportionScale", 0)
			See(`{Label}, another scale put in`, Model, Humanoid)
			Model:Destroy()
		end
	end
end

-- the heights a body stands on: the root 2 and 0.4 studs high, the soles 0.25 and 1
for _, Case in { { 2, 0.25 }, { 0.4, 0.25 }, { 2, 1 } } do
	local Model, Humanoid = Rig({ BodyHeightScale = 1 }, Case[1], Case[2])
	Model.Parent = workspace
	for _, Height in { 0.01, 0.02, 0.0249, 0.0251, 0.03, 0.0499, 0.0501, 0.1, 0.124, 0.126, 0.199, 0.201, 0.5 } do
		Humanoid.BodyHeightScale.Value = Height
		print(`root {Case[1]}, sole {Case[2]}, height {Height} | root {N(Model.HumanoidRootPart.Size.Y, 5)} at {N(Model.HumanoidRootPart.RootRigAttachment.Position.Y, 5)} | sole {N(Model.RightFoot.Size.Y, 5)} | hip {N(Humanoid.HipHeight, 5)}`)
	end
	Model:Destroy()
end

-- the root's pivot stays where it is for less than 0.0032 studs
do
	local Model, Humanoid = Rig({ BodyHeightScale = 1 })
	Model.Parent = workspace
	local Out = {}
	for _, Height in { 1.0063, 1.00633, 1, 0.9937, 0.99367, 1.0063 } do
		Humanoid.BodyHeightScale.Value = Height
		table.insert(Out, `{Height}: {N(Model.HumanoidRootPart.RootRigAttachment.Position.Y, 5)}, joint {N(Model.LowerTorso.Root.C0.Position.Y, 5)}, hip {N(Humanoid.HipHeight, 5)}, neck {N(Model.UpperTorso.NeckRigAttachment.Position.Y, 5)}`)
	end
	print(`small steps | {table.concat(Out, " | ")}`)
	Model:Destroy()
end

-- friction: the socket of a limb held by an AnimationConstraint, as a description's are, gets a torque that goes with the limb's mass at
-- each resize, whatever it had; one beside a Motor6D and one of another name in a part of no limb keep theirs
local LIMBS = { { "Head", "Neck" }, { "UpperTorso", "Waist" }, { "RightUpperArm", "RightShoulder" }, { "RightLowerArm", "RightElbow" }, { "RightHand", "RightWrist" }, { "RightUpperLeg", "RightHip" }, { "RightLowerLeg", "RightKnee" }, { "RightFoot", "RightAnkle" } }
for _, Case in { "AnimationConstraints", "AnimationConstraints and a torso of density 5", "Motor6Ds" } do
	local Model, Humanoid
	if Case == "Motor6Ds" then
		Model, Humanoid = Rig({ BodyHeightScale = 1 })
	else
		Model = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
		Humanoid = Model:FindFirstChildOfClass("Humanoid")
		Humanoid.EvaluateStateMachine, Model.HumanoidRootPart.Anchored = false, true
		Model:PivotTo(CFrame.new(0, 300, 50))
	end
	local Balls = {}
	for _, Limb in LIMBS do
		local Part = Model:FindFirstChild(Limb[1])
		if not Part then continue end
		local Ball = Part:FindFirstChild(Limb[2] .. "BallSocket") or Instance.new("BallSocketConstraint")
		Ball.Name, Ball.MaxFrictionTorque, Ball.Parent = Limb[2] .. "BallSocket", 100, Part
		table.insert(Balls, Ball)
	end
	local Loose = Instance.new("BallSocketConstraint")
	Loose.MaxFrictionTorque, Loose.Parent = 100, Box("Loose", V(1, 1, 1), Model)
	table.insert(Balls, Loose)
	if string.find(Case, "density") then Model.UpperTorso.CustomPhysicalProperties = PhysicalProperties.new(5, 0.3, 0.5) end
	local function Print(Label)
		local Out = {}
		for _, Ball in Balls do table.insert(Out, `{Ball.Parent.Name} {N(Ball.MaxFrictionTorque)}`) end
		print(`friction, {Case}, {Label} | {table.concat(Out, ", ")}`)
	end
	Model.Parent = workspace
	Print("in")
	for _, Height in { 2, 0.1, 8, 1 } do
		Humanoid.BodyHeightScale.Value = Height
		Print(`height {Height}`)
	end
	Model:Destroy()
end

-- scales past every size, with an accessory on the head
local PAST = { { "BodyHeightScale", math.huge, -math.huge, 1e300, 1e39, 1e30, 5000 }, { "HeadScale", math.huge, -math.huge, 1e300, 5000 }, { "BodyTypeScale", math.huge, -math.huge }, { "BodyProportionScale", math.huge, -math.huge } }
for _, Case in PAST do
	local Name = Case[1]
	for Index = 2, #Case do
		local Value = Case[Index]
		local Model, Humanoid = Rig({ BodyHeightScale = 1, BodyWidthScale = 1, HeadScale = 1, BodyTypeScale = 0.5, BodyProportionScale = 0 })
		local Hat = Instance.new("Accessory")
		local Handle = Box("Handle", V(1, 1, 1), Hat)
		Handle.Anchored = false
		Attach("HatAttachment", V(0, -0.5, 0), Handle)
		Attach("HatAttachment", V(0, 0.5, 0), Model.Head)
		Hat.Parent = Model
		Model.Parent = workspace
		Humanoid[Name].Value = Value
		See(`{Name} {Value}`, Model, Humanoid)
		Humanoid.BodyWidthScale.Value = 1.5
		See(`{Name} {Value}, width 1.5`, Model, Humanoid)
		Humanoid[Name].Value = 0.5
		See(`{Name} {Value}, then 0.5`, Model, Humanoid)
		Model:Destroy()
	end
end

-- a rig that was in the Workspace and goes under a WorldModel, and clones of one
do
	local Model, Humanoid = Rig({ BodyHeightScale = 1 })
	Model.Parent = workspace
	local World = Instance.new("WorldModel")
	World.Parent = workspace
	Model.Parent = World
	Humanoid.BodyHeightScale.Value = 1.5
	See("was in the Workspace, in a WorldModel, height 1.5", Model, Humanoid)
	Model.UpperTorso.Size = V(3, 3, 3)
	Model.Parent = nil
	Model.Parent = World
	See("taken out and back under the WorldModel", Model, Humanoid)
	Model.Parent = workspace
	local Copy = Model:Clone()
	Copy.Humanoid.BodyHeightScale.Value = 2
	See("a clone out of the game, height 2", Copy, Copy.Humanoid)
	Copy.Parent = World
	Copy.Humanoid.BodyHeightScale.Value = 2.5
	See("the clone in a WorldModel, height 2.5", Copy, Copy.Humanoid)
	Copy.Parent = workspace
	See("the clone in the Workspace", Copy, Copy.Humanoid)
	Copy:Destroy()
	World:Destroy()
	Model:Destroy()
end

-- a scale out of its range: what the value itself reads and tells, written in the Workspace, written out of it before the rig comes in, and
-- as a ScaleTo in the Workspace leaves it
do
	local function Num(X) return if X ~= X then "nan" else string.format("%.4g", X) end
	for _, Name in { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale", "BodyTypeScale", "BodyProportionScale" } do
		for _, Value in { 0.007, 0, -1, 2, 0 / 0, -math.huge } do
			local Out = {}
			for _, How in { "there", "before" } do
				local Model, Humanoid = Rig({ [Name] = 0.5 })
				local Held, Told = Humanoid[Name], {}
				Held.Changed:Connect(function(X) table.insert(Told, Num(X)) end)
				if How == "there" then Model.Parent = workspace end
				Held.Value = Value
				local Read = Num(Held.Value)
				if How == "before" then Model.Parent = workspace end
				local In = Num(Held.Value)
				task.wait()
				task.wait()
				table.insert(Out, `{How}: {Read}, in {In}, later {Num(Held.Value)}, told {table.concat(Told, " ")}, torso {T(Model.UpperTorso.Size)}, head {T(Model.Head.Size)}`)
				Model:Destroy()
			end
			print(`{Name} {Num(Value)} | {table.concat(Out, " | ")}`)
		end
	end
	for _, How in { "there", "before" } do
		local Model, Humanoid = Rig({ BodyHeightScale = 0.7, BodyWidthScale = 0.7, HeadScale = 0.7 })
		local Told = {}
		Humanoid.BodyHeightScale.Changed:Connect(function(X) table.insert(Told, Num(X)) end)
		Model.Parent = workspace
		if How == "before" then Model.Parent = nil end
		Model:ScaleTo(0.01)
		See(`{How}, ScaleTo 0.01, height {Num(Humanoid.BodyHeightScale.Value)}`, Model, Humanoid)
		Model.Parent = workspace
		task.wait()
		task.wait()
		See(`{How}, later, height {Num(Humanoid.BodyHeightScale.Value)}`, Model, Humanoid)
		Model:ScaleTo(1)
		task.wait()
		task.wait()
		See(`{How}, back at 1, height {Num(Humanoid.BodyHeightScale.Value)}, told {table.concat(Told, " ")}`, Model, Humanoid)
		Model:Destroy()
	end
end
