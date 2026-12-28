-- A rig with body scales coming into the Workspace: the write that brings it (or its Humanoid) sizes it and puts C0 and C1 of each
-- joint held by its Part1 at the two rig attachments, so offsets a script wrote before are gone and those it writes after stay. A
-- joint held by its Part0, a rig without scales, one with AutomaticScalingEnabled off and an R6 one keep theirs, and so does a
-- rig moved within the Workspace, and one in a WorldModel, wherever that is. Parts that come in after the Humanoid stay as they are
-- parity: physics=on
-- members: Instance.Parent, Humanoid.AutomaticScalingEnabled, JointInstance.C0, JointInstance.C1
local Run = game:GetService("RunService")
local BEFORE, AFTER = CFrame.new(0.5, 0.25, 0), CFrame.new(0, 0.25, 0.5)
local Made = 0
-- a body of plain parts, its Motor6Ds in the child part (or the holder)
local function Rig(Height, Held)
	Made += 1
	local Model, Humanoid = Instance.new("Model"), Instance.new("Humanoid")
	local function Limb(Name, Size, Offset, Holder, Joint)
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.CanCollide = Name, Size, Vector3.new(Made * 15, 300, 0) + Offset, false
		Part.Parent = Model
		if not Holder then Part.Anchored = true return Part end
		local A0, A1, Motor = Instance.new("Attachment"), Instance.new("Attachment"), Instance.new("Motor6D")
		A0.Name, A1.Name, A1.Position = Joint .. "RigAttachment", Joint .. "RigAttachment", Vector3.new(0, Size.Y / 2, 0)
		A0.CFrame = Holder.CFrame:ToObjectSpace(Part.CFrame * A1.CFrame)
		Motor.Name, Motor.Part0, Motor.Part1, Motor.C0, Motor.C1 = Joint, Holder, Part, A0.CFrame, A1.CFrame
		A0.Parent, A1.Parent, Motor.Parent = Holder, Part, if Held == "by Part0" then Holder else Part
		return Part
	end
	local Root = Limb("HumanoidRootPart", Vector3.new(2, 2, 1), Vector3.zero)
	local Lower = Limb("LowerTorso", Vector3.new(2, 0.5, 1), Vector3.new(0, -0.75, 0), Root, "Root")
	local Upper = Limb("UpperTorso", Vector3.new(2, 1.5, 1), Vector3.new(0, 0.25, 0), Lower, "Waist")
	Limb("Head", Vector3.new(1.25, 1.25, 1.25), Vector3.new(0, 1.625, 0), Upper, "Neck")
	for Side, Sign in { Left = -1, Right = 1 } do
		local Thigh = Limb(Side .. "UpperLeg", Vector3.new(1, 1, 1), Vector3.new(Sign / 2, -1.5, 0), Lower, Side .. "Hip")
		local Shin = Limb(Side .. "LowerLeg", Vector3.new(1, 0.75, 1), Vector3.new(Sign / 2, -2.375, 0), Thigh, Side .. "Knee")
		Limb(Side .. "Foot", Vector3.new(1, 0.25, 1), Vector3.new(Sign / 2, -2.875, 0), Shin, Side .. "Ankle")
	end
	Humanoid.RigType, Humanoid.HipHeight = Enum.HumanoidRigType.R15, 2
	if Height then
		local Value = Instance.new("NumberValue")
		Value.Name, Value.Value, Value.Parent = "BodyHeightScale", Height, Humanoid
	end
	Model.Name, Model.PrimaryPart, Humanoid.Parent = "Rig", Root, Model
	return Model
end
local function Described(Type)
	local Model = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Type)
	Model.PrimaryPart.Anchored = true
	Model:PivotTo(CFrame.new(0, 300, 50))
	-- (its AnimationConstraints read C0 and C1 off their attachments: a Motor6D in the place of one)
	local Waist = Type == Enum.HumanoidRigType.R15 and Model.UpperTorso:FindFirstChild("Waist")
	if Waist and not Waist:IsA("Motor6D") then
		local Motor = Instance.new("Motor6D")
		Motor.Name, Motor.Part0, Motor.Part1 = "Waist", Model.LowerTorso, Model.UpperTorso
		Motor.C0, Motor.C1 = Model.LowerTorso.WaistRigAttachment.CFrame, Model.UpperTorso.WaistRigAttachment.CFrame
		Waist:Destroy()
		Motor.Parent = Model.UpperTorso
	end
	return Model
end
local function Joint(Model)
	local At = Model:FindFirstChild("UpperTorso") or Model.Torso
	return At:FindFirstChild("Waist") or At:FindFirstChild("Neck") or Model.LowerTorso.Waist
end
local function Near(A, B) return (A.Position - B.Position).Magnitude < 1e-4 end
local function Reads(Model, Own)
	local Motor, Text = Joint(Model), {}
	for Name, Part in { C0 = Motor.Part0, C1 = Motor.Part1 } do
		local At = Part:FindFirstChild(Motor.Name .. "RigAttachment")
		local Now = Motor[Name]
		Text[if Name == "C0" then 1 else 2] = if Near(Now, BEFORE) then "written before" elseif Near(Now, AFTER) then "written after" elseif Near(Now, Own[Name]) and not (At and Near(Now, At.CFrame)) then "its own" elseif At and Near(Now, At.CFrame) then "attachment" else "other"
	end
	return `{Text[1]}, {Text[2]}`
end
local function Frames(N) for _ = 1, N do Run.Heartbeat:Wait() end end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
for _, Case in {
	{ "height 1", function() return Rig(1) end },
	{ "height 1.5", function() return Rig(1.5) end },
	{ "no scales", function() return Rig() end },
	{ "joints held by Part0", function() return Rig(1.5, "by Part0") end },
	{ "scaling off", function() local M = Rig(1.5) M.Humanoid.AutomaticScalingEnabled = false return M end },
	{ "a description's R15", function() return Described(Enum.HumanoidRigType.R15) end },
	{ "a description's R6", function() return Described(Enum.HumanoidRigType.R6) end },
} do
	for _, When in { "before", "after" } do
		for _, What in { "the model", "its Humanoid" } do
			local Model = Case[2]()
			local Humanoid, Motor = Model.Humanoid, Joint(Model)
			local Own = { C0 = Motor.C0, C1 = Motor.C1 }
			if What == "its Humanoid" then Humanoid.Parent = nil Model.Parent = workspace Frames(2) end
			if When == "before" then Motor.C0, Motor.C1 = BEFORE, BEFORE end
			if What == "its Humanoid" then Humanoid.Parent = Model else Model.Parent = workspace end
			local Size, Now = Model.PrimaryPart.Size.Y, Reads(Model, Own)
			if When == "after" then Motor.C0, Motor.C1 = AFTER, AFTER end
			Frames(4)
			print(`{Case[1]}, {What} parented, C0 and C1 written {When} | at once: root {Size}, {Now} | later: root {Model.PrimaryPart.Size.Y}, {Reads(Model, Own)}`)
			Model:Destroy()
		end
	end
end
-- moved within the Workspace, and out of it and back
do
	local Model = Rig(1.5)
	Model.Parent = workspace
	local Motor = Joint(Model)
	local Own = { C0 = Motor.C0, C1 = Motor.C1 }
	Motor.C0, Motor.C1 = BEFORE, BEFORE
	Model.Parent = Folder
	print("into a Folder of the Workspace |", Reads(Model, Own))
	Frames(3)
	Model.Parent = game:GetService("ReplicatedStorage")
	print("out of the Workspace |", Reads(Model, Own))
	Model.Parent = workspace
	print("back in it |", Reads(Model, Own))
	Model:Destroy()
end
Folder:Destroy()
-- What one rig shows: a limb's height beside its joint
local function Shows(Model, Own)
	return `torso {string.format("%.3f", Model.UpperTorso.Size.Y)}, {Reads(Model, Own)}`
end
local function Placed(Model, Place, Parent)
	local Motor = Joint(Model)
	local Own = { C0 = Motor.C0, C1 = Motor.C1 }
	Motor.C0, Motor.C1 = BEFORE, BEFORE
	Place.Parent = Parent or workspace
	return Shows(Model, Own), Own
end
-- one scale value only
for _, Only in { "BodyHeightScale 1", "BodyHeightScale 2", "BodyWidthScale 1", "BodyDepthScale 1", "HeadScale 1", "BodyTypeScale 0", "BodyTypeScale 1", "BodyProportionScale 0", "BodyProportionScale 1", "BodyHeightScale 2 IntValue", "BodyWidthScale 2 IntValue", "Other 2" } do
	local Name, Value, Class = table.unpack(string.split(Only, " "))
	local Model = Rig()
	local Setting = Instance.new(Class or "NumberValue")
	Setting.Name, Setting.Value, Setting.Parent = Name, tonumber(Value), Model.Humanoid
	print(`only {Only} |`, (Placed(Model, Model)))
	Model:Destroy()
end
-- more than the rig comes in: a Folder with it, two rigs, and one that cannot be sized beside one that can
do
	local Holder, One, Two = Instance.new("Folder"), Rig(1.5), Rig(2)
	One.Parent, Two.Parent = Holder, Holder
	local Motor = Joint(Two)
	local Own = { C0 = Motor.C0, C1 = Motor.C1 }
	Motor.C0, Motor.C1 = BEFORE, BEFORE
	print("two rigs in a Folder, the first |", (Placed(One, Holder)))
	print("two rigs in a Folder, the second |", Shows(Two, Own))
	Holder:Destroy()
end
for _, First in { true, false } do
	local Holder, Good, Bad, Other = Instance.new("Folder"), Rig(1.5), Rig(1.5), Instance.new("Folder")
	Bad.RightFoot:Destroy()
	Instance.new("NumberValue", Bad.Humanoid).Name = "BodyWidthScale"
	Bad.Humanoid.BodyWidthScale.Value = 2
	Other.Name, Other.Parent = "RightFoot", Bad
	Bad.Parent = if First then Holder else nil
	Good.Parent = Holder
	Bad.Parent = Holder
	print(`beside a rig whose RightFoot is a Folder, {if First then "after" else "before"} it |`, (Placed(Good, Holder)))
	Holder:Destroy()
end
-- worlds of their own: a WorldModel's rigs are not sized, wherever the WorldModel is
do
	local World, Model = Instance.new("WorldModel"), Rig(1.5)
	Model.Parent = World
	local Now, Own = Placed(Model, World)
	print("in a WorldModel that comes into the Workspace |", Now)
	Frames(3)
	print("later |", Shows(Model, Own))
	Model.Parent = workspace
	print("out of it into the Workspace |", Shows(Model, Own))
	local Motor = Joint(Model)
	Motor.C0, Motor.C1 = BEFORE, BEFORE
	Model.Parent = World
	print("back into the WorldModel |", Shows(Model, Own))
	Model.Parent = workspace
	print("and out again |", Shows(Model, Own))
	Model:Destroy()
	Model = Rig(1.5)
	print("into a WorldModel in the Workspace |", (Placed(Model, Model, World)))
	World:Destroy()
end
-- a Humanoid from one placed model to another
do
	local From, To = Rig(1.5), Rig()
	To.Humanoid:Destroy()
	From.Parent, To.Parent = workspace, workspace
	local Motor, Other = Joint(To), Joint(From)
	local Own, OwnOther = { C0 = Motor.C0, C1 = Motor.C1 }, { C0 = Other.C0, C1 = Other.C1 }
	Motor.C0, Motor.C1, Other.C0, Other.C1 = BEFORE, BEFORE, BEFORE, BEFORE
	From.Humanoid.Parent = To
	print("a Humanoid from one placed model to another | the one it left:", Shows(From, OwnOther), "| the other:", Shows(To, Own))
	Frames(4)
	print("later | the one it left:", Shows(From, OwnOther), "| the other:", Shows(To, Own))
	From:Destroy()
	To:Destroy()
end
-- nothing sizes it a second time: a joint and a part written after it came, its root anchored and not
for _, Anchored in { true, false } do
	local Model = Rig(1.5)
	Model.PrimaryPart.Anchored = Anchored
	local Now, Own = Placed(Model, Model)
	local Motor = Joint(Model)
	Motor.C0, Motor.C1, Model.UpperTorso.Size = AFTER, AFTER, Vector3.new(2, 3.25, 1)
	local Seen = {}
	for _ = 1, 4 do Frames(1) table.insert(Seen, Shows(Model, Own)) end
	print(`written after it came, {if Anchored then "anchored" else "loose"} |`, Now, "| the next frames:", table.concat(Seen, "; "))
	Model:Destroy()
end
-- a description's rig is sized from its originals and its scales as it comes, whether that is in the step that made it or later: a
-- size a script gave it is gone, a scale it wrote counts
for _, Wait in { 0, 1 } do
	for _, Write in { "nothing", "the root's size", "the torso's size", "a height", "a height, then the root's size" } do
		local Model = Described(Enum.HumanoidRigType.R15)
		local Root, Height = Model.HumanoidRootPart, Model.Humanoid.BodyHeightScale
		local Motor = Joint(Model)
		local Own = { C0 = Motor.C0, C1 = Motor.C1 }
		for _, What in string.split(Write, ", then ") do
			if What == "the root's size" then Root.Size = Vector3.new(3, 3, 3) elseif What == "the torso's size" then Model.UpperTorso.Size = Vector3.new(3, 3, 3) elseif What == "a height" then Height.Value = 1.5 end
		end
		Motor.C0, Motor.C1 = BEFORE, BEFORE
		local function See() return string.format("root %.3f, %s, hip %.3f", Root.Size.Y, Shows(Model, Own), Model.Humanoid.HipHeight) end
		local Out = See()
		if Wait > 0 then Frames(Wait) end
		local Waited = See()
		Model.Parent = workspace
		local At = See()
		Frames(4)
		print(`a description's rig placed {Wait} frames on, {Write} | written: {Out}{if Waited ~= Out then " | waited: " .. Waited else ""} | placed: {At}{if See() ~= At then " | later: " .. See() else ""}`)
		Model:Destroy()
	end
end
-- put together inside the Workspace, its Humanoid in before its other parts: sized once, by what is there as the Humanoid comes
-- in, and not at all without a root; the parts that come after keep their sizes and joints
for _, Anchored in { true, false } do
	for _, First in { "its root", "nothing" } do
		local Rest, Model = Rig(1.5), Instance.new("Model")
		local Root, Humanoid, Motor = Rest.HumanoidRootPart, Rest.Humanoid, Joint(Rest)
		local Own = { C0 = Motor.C0, C1 = Motor.C1 }
		local function See() return string.format("root %.3f, lower %.3f, %s, hip %.3f", Root.Size.Y, Motor.Part0.Size.Y, `torso {string.format("%.3f", Motor.Part1.Size.Y)}, {Reads(Model, Own)}`, Humanoid.HipHeight) end
		local Parts = Rest:GetChildren()
		Motor.C0, Motor.C1 = BEFORE, BEFORE
		Root.Anchored, Humanoid.Parent, Model.Parent = Anchored, nil, workspace
		if First == "its root" then Root.Parent = Model end
		Humanoid.Parent = Model
		local Text = string.format("root %.3f, hip %.3f", Root.Size.Y, Humanoid.HipHeight)
		for _, Part in Parts do Part.Parent = Model end
		Text ..= " | whole: " .. See()
		Frames(4)
		print(`{if Anchored then "anchored" else "loose"}, {First} in before its Humanoid | at the Humanoid: {Text} | later: {See()}`)
		Model:Destroy()
	end
end
-- the whole size of a description's rig, not its height only
for _, Wait in { 0, 1 } do
	for _, Write in { "nothing", "the root's size", "the torso's size", "a type", "a type, then both sizes" } do
		local Model = Described(Enum.HumanoidRigType.R15)
		local Root, Torso = Model.HumanoidRootPart, Model.UpperTorso
		if string.find(Write, "type") then Model.Humanoid.BodyTypeScale.Value = 1 end
		if string.find(Write, "root") or string.find(Write, "both") then Root.Size = Vector3.new(3, 3, 3) end
		if string.find(Write, "torso") or string.find(Write, "both") then Torso.Size = Vector3.new(3, 3, 3) end
		local function See() return string.format("root %.3f %.3f %.3f, torso %.3f %.3f %.3f", Root.Size.X, Root.Size.Y, Root.Size.Z, Torso.Size.X, Torso.Size.Y, Torso.Size.Z) end
		local Out = See()
		if Wait > 0 then Frames(Wait) end
		local Waited = See()
		Model.Parent = workspace
		local At = See()
		Frames(4)
		print(`a description's rig placed {Wait} frames on, {Write} | written: {Out}{if Waited ~= Out then " | waited: " .. Waited else ""} | placed: {At}{if See() ~= At then " | later: " .. See() else ""}`)
		Model:Destroy()
	end
end
-- a root's own attachment, and parts a script resized, at the next resize of a placed rig
local function V(X) return string.format("%.3f %.3f %.3f", X.X, X.Y, X.Z) end
for _, Next in { "out and in", "a height of 2", "a width of 2" } do
	for _, What in { "added", "moved", "added, the root made 3, 3, 3" } do
		local Model, Own = Described(Enum.HumanoidRigType.R15), Instance.new("Attachment")
		local Root, Height = Model.HumanoidRootPart, Model.Humanoid.BodyHeightScale
		Height.Value = 1.5
		if What == "moved" then Own.Parent = Root end
		Model.Parent = workspace
		Own.Position, Own.Parent = Vector3.new(0.5, -3, 0.25), Root
		Model.UpperTorso.Size, Model.Head.Size = Vector3.new(4, 4, 4), Vector3.new(4, 4, 4)
		if string.find(What, "made") then Root.Size = Vector3.new(3, 3, 3) end
		if Next == "out and in" then
			Model.Parent = nil
			Model.Parent = workspace
		elseif Next == "a height of 2" then
			Height.Value = 2
		else
			Model.Humanoid.BodyWidthScale.Value = 2
		end
		print(`a placed rig, {Next}, the root's attachment {What} | {V(Own.Position)} | root {V(Root.Size)}, torso {V(Model.UpperTorso.Size)}, head {V(Model.Head.Size)}`)
		Model:Destroy()
	end
end
