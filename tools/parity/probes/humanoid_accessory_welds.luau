-- How an Accessory in a character in the Workspace is joined to it (services.luau, "Characters" in docs/engine.md): with
-- Humanoid:AddAccessory or a Parent write, which part and attachment it meets, the joint made (a Weld AccessoryWeld, a
-- RigidConstraint AccessoryRigidConstraint, the HeadWeld without a matching attachment: class, name, parent, parts, attachments,
-- offsets), where the Handle ends up relative to the part it is joined to, its size and properties, a character entering the
-- Workspace with accessories in it, an accessory leaving, and how an R15 body's scales size the Handle. Every rig is anchored.
-- parity: physics=on
local Players = game:GetService("Players")
local function V(X)
	return P.f32s(X.X, X.Y, X.Z)
end
local function CF(C)
	return P.f32s(C:GetComponents())
end
local function Name(X)
	return if X then X:GetFullName() else "nil"
end
local function Part(Parent, PartName, Size, At)
	local X = Instance.new("Part")
	X.Name = PartName
	X.Size = Size
	X.CFrame = At
	X.Anchored = true
	X.Parent = Parent
	return X
end
local function Attach(Parent, AttachmentName, At)
	local X = Instance.new("Attachment")
	X.Name = AttachmentName
	X.CFrame = At
	X.Parent = Parent
	return X
end
-- A character in the Workspace: a Head (2, 1.6, 1) at (0, 10, 0) with a HatAttachment turned about Y and a HairAttachment, a Torso
-- (2, 2, 1) with a WaistBackAttachment, a HumanoidRootPart, and a Humanoid
local function Rig(RigName, Options)
	Options = Options or {}
	local Model = Instance.new("Model")
	Model.Name = RigName
	if not Options.NoRoot then
		Part(Model, "HumanoidRootPart", Vector3.new(2, 2, 1), CFrame.new(0, 8, 0))
	end
	Attach(Part(Model, "Torso", Vector3.new(2, 2, 1), CFrame.new(0, 8, 0)), "WaistBackAttachment", CFrame.new(0, -1, 0.5))
	if not Options.NoHead then
		local Head = Part(Model, "Head", Vector3.new(2, 1.6, 1), CFrame.new(0, 10, 0))
		Attach(Head, "HatAttachment", CFrame.new(0, 0.8, 0) * CFrame.Angles(0, math.rad(90), 0))
		Attach(Head, "HairAttachment", CFrame.new(0.25, 0.8, 0))
	end
	if not Options.NoHumanoid then
		local Humanoid = Instance.new("Humanoid")
		if Options.R15 then
			Humanoid.RigType = Enum.HumanoidRigType.R15
		end
		Humanoid.Parent = Model
	end
	if not Options.Unplaced then
		Model.Parent = workspace
	end
	return Model, Model:FindFirstChildOfClass("Humanoid")
end
local function Hat(HatName, Attachments, Class)
	local Accessory = Instance.new(Class or "Accessory")
	Accessory.Name = HatName
	local Handle = Part(Accessory, "Handle", Vector3.new(1, 0.5, 1.5), CFrame.new(5, 5, 5))
	Handle.Anchored = false
	for Index, AttachmentName in Attachments do
		Attach(Handle, AttachmentName, CFrame.new(0, -0.25 * Index, 0.125) * CFrame.Angles(math.rad(30), 0, 0))
	end
	return Accessory, Handle
end
local Before = {}
local function Mark(Model)
	for _, X in Model:GetDescendants() do
		Before[X] = true
	end
end
-- The joints and constraints made in the model since it was marked, the Handle's place relative to each joint's other part
local function Describe(Label, Model, Accessory)
	print(Label .. " parent " .. Name(Accessory.Parent))
	local Handle = Accessory:FindFirstChild("Handle")
	for _, X in (if Model then Model else Accessory):GetDescendants() do
		if Before[X] then
			continue
		end
		if X:IsA("JointInstance") then
			print(Label .. " joint " .. X.ClassName .. " " .. X.Name .. " in " .. Name(X.Parent) .. " p0 " .. Name(X.Part0) .. " p1 " .. Name(X.Part1) .. " enabled " .. tostring(X.Enabled))
			print(Label .. " c0 " .. CF(X.C0) .. " c1 " .. CF(X.C1))
			local Other = if X.Part0 == Handle then X.Part1 else X.Part0
			if Other and Handle then
				print(Label .. " handle at " .. CF(Other.CFrame:ToObjectSpace(Handle.CFrame)))
			end
		elseif X:IsA("RigidConstraint") then
			print(Label .. " rigid " .. X.Name .. " in " .. Name(X.Parent) .. " a0 " .. Name(X.Attachment0) .. " a1 " .. Name(X.Attachment1) .. " enabled " .. tostring(X.Enabled))
			if X.Attachment0 and X.Attachment1 then
				print(Label .. " handle at " .. CF(X.Attachment1.WorldCFrame:ToObjectSpace(X.Attachment0.WorldCFrame)))
			end
		elseif X:IsA("Constraint") or X:IsA("WeldConstraint") or X:IsA("ValueBase") then
			print(Label .. " has " .. X.ClassName .. " " .. X.Name .. " in " .. Name(X.Parent) .. (if X:IsA("Vector3Value") then " " .. V(X.Value) else ""))
		end
	end
	if Handle and Handle:IsA("BasePart") then
		print(Label .. " handle size " .. V(Handle.Size) .. " anchored " .. tostring(Handle.Anchored) .. " collide " .. tostring(Handle.CanCollide)
			.. " query " .. tostring(Handle.CanQuery) .. " touch " .. tostring(Handle.CanTouch) .. " massless " .. tostring(Handle.Massless))
		for _, A in Handle:GetChildren() do
			if A:IsA("Attachment") then
				print(Label .. " handle " .. A.Name .. " " .. CF(A.CFrame))
			end
		end
	end
end
local function Case(Label, Humanoid, Accessory, How, Model)
	Model = Model or (Humanoid and Humanoid.Parent)
	if Model then
		Mark(Model)
	end
	local Result
	if How == "parent" then
		Result = P.try(function()
			Accessory.Parent = Model
		end)
	else
		Result = P.try(Humanoid.AddAccessory, Humanoid, Accessory)
	end
	print(Label .. " call " .. Result)
	Describe(Label .. " now", Model, Accessory)
	task.wait()
	Describe(Label .. " later", Model, Accessory)
end

P.sync()
print("server " .. tostring(game:GetService("RunService"):IsServer()))
do
	local Model, Humanoid = Rig("Basic")
	Case("basic", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Parented")
	Case("parented", Humanoid, (Hat("Hat", { "HatAttachment" })), "parent")
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("NoMatch")
	local Accessory = Hat("Hat", { "NeckAttachment" })
	Accessory.AttachmentPoint = CFrame.new(0, -0.25, 0.5) * CFrame.Angles(0, 0, math.rad(45))
	Case("nomatch", Humanoid, Accessory)
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("NoAttachment")
	Case("no-attachment", Humanoid, (Hat("Hat", {})))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("NoHead", { NoHead = true })
	Case("no-head", Humanoid, (Hat("Hat", { "WaistBackAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("NoHeadNoMatch", { NoHead = true })
	Case("no-head-nomatch", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("NoRoot", { NoRoot = true })
	Case("no-root", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Model:Destroy()
end
do
	local Model = Rig("NoHumanoid", { NoHumanoid = true })
	Case("no-humanoid", nil, (Hat("Hat", { "HatAttachment" })), "parent", Model)
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("R15Type", { R15 = true })
	Case("r15-type", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Both")
	Case("both", Humanoid, (Hat("Hat", { "HairAttachment", "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Both2")
	Case("both-swapped", Humanoid, (Hat("Hat", { "HatAttachment", "HairAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("FirstNoMatch")
	Case("first-nomatch", Humanoid, (Hat("Hat", { "NeckAttachment", "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("TwoHats")
	Case("two-first", Humanoid, (Hat("First", { "HatAttachment" })))
	Case("two-second", Humanoid, (Hat("Second", { "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Nested", { NoHead = true })
	local Body = Instance.new("Model")
	Body.Name = "Body"
	Body.Parent = Model
	Attach(Part(Body, "Deep", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0)), "HatAttachment", CFrame.new(0, 0.5, 0))
	Case("nested", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("RootMatch")
	Attach(Model.HumanoidRootPart, "RootAttachment", CFrame.new(0, 0.5, 0))
	Case("root-match", Humanoid, (Hat("Hat", { "RootAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Twice")
	local Accessory = Hat("Hat", { "HatAttachment" })
	Case("twice-first", Humanoid, Accessory)
	Case("twice-second", Humanoid, Accessory)
	Case("twice-parent", Humanoid, Accessory, "parent")
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Moved1")
	local Other, OtherHumanoid = Rig("Moved2")
	local Accessory = Hat("Hat", { "HatAttachment" })
	Case("move-first", Humanoid, Accessory)
	Case("move-add", OtherHumanoid, Accessory)
	Case("move-parent", OtherHumanoid, Accessory, "parent")
	Accessory.Parent = nil
	task.wait()
	Describe("move-left", Other, Accessory)
	Model:Destroy()
	Other:Destroy()
end
do
	local Model, Humanoid = Rig("FromFolder")
	local Folder = Instance.new("Folder")
	Folder.Parent = workspace
	local Accessory = Hat("Hat", { "HatAttachment" })
	Accessory.Parent = Folder
	Case("from-folder", Humanoid, Accessory)
	Folder.Parent = game:GetService("ReplicatedStorage")
	local Second = Hat("Second", { "HatAttachment" })
	Second.Parent = Folder
	Case("from-storage", Humanoid, Second)
	Model:Destroy()
	Folder:Destroy()
end
do
	local Model, Humanoid = Rig("Entering", { Unplaced = true })
	local Accessory = Hat("Hat", { "HatAttachment" })
	Humanoid:AddAccessory(Accessory)
	Mark(Model)
	Model.Parent = workspace
	Describe("entering now", Model, Accessory)
	task.wait()
	Describe("entering later", Model, Accessory)
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Anchored")
	local Accessory, Handle = Hat("Hat", { "HatAttachment" })
	Handle.Anchored = true
	Handle.Massless = true
	Handle.CanTouch = false
	Case("anchored", Humanoid, Accessory)
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Accoutrement")
	Case("accoutrement", Humanoid, (Hat("Hat", { "HatAttachment" }, "Accoutrement")))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("FolderHandle")
	local Accessory = Instance.new("Accessory")
	local Handle = Instance.new("Model")
	Handle.Name = "Handle"
	Handle.Parent = Accessory
	Case("folder-handle", Humanoid, Accessory)
	Model:Destroy()
end
do
	local Folder = Instance.new("Folder")
	Folder.Name = "InFolder"
	Attach(Part(Folder, "Head", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0)), "HatAttachment", CFrame.new(0, 0.5, 0))
	local Humanoid = Instance.new("Humanoid")
	Humanoid.Parent = Folder
	Folder.Parent = workspace
	Case("in-folder", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Case("in-folder-parent", Humanoid, (Hat("Hat", { "HatAttachment" })), "parent")
	Folder:Destroy()
end
local SCALED = { HeadScale = 1.5, HeightScale = 1.2, WidthScale = 0.8, DepthScale = 0.9, BodyTypeScale = 0.5, ProportionScale = 0.25 }
for _, Kind in { "R15", "R6", "R15-scaled" } do
	local Description = Instance.new("HumanoidDescription")
	if Kind == "R15-scaled" then
		for Key, Value in SCALED do
			Description[Key] = Value
		end
	end
	local Model = Players:CreateHumanoidModelFromDescriptionAsync(Description, if Kind == "R6" then Enum.HumanoidRigType.R6 else Enum.HumanoidRigType.R15)
	Model.Name = "Rig" .. Kind
	for _, X in Model:GetChildren() do
		if X:IsA("BasePart") then
			X.Anchored = true
		end
	end
	Model:PivotTo(CFrame.new(0, 20, 0))
	Model.Parent = workspace
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	Case(Kind .. "-hat", Humanoid, (Hat("Cap", { "HatAttachment" })))
	Case(Kind .. "-waist", Humanoid, (Hat("Belt", { "WaistBackAttachment" })))
	Case(Kind .. "-hand", Humanoid, (Hat("Glove", { "RightGripAttachment" })))
	Case(Kind .. "-nomatch", Humanoid, (Hat("Odd", { "NoSuchAttachment" })))
	if Kind ~= "R6" then
		local Height = Humanoid:FindFirstChild("BodyHeightScale")
		Height.Value = 1.5
		task.wait()
		local Cap = Model:FindFirstChild("Cap")
		Before = {}
		Describe(Kind .. "-rescaled", nil, Cap)
	end
	Model:Destroy()
end
