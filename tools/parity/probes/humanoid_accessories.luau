-- Humanoid:AddAccessory and an Accessory parented into a character (services.luau, "Characters" in docs/engine.md): where the
-- accessory goes, which character attachment its Handle's attachment meets, the weld that joins them (its class, name, parent,
-- parts and offsets), the Handle's properties, what happens without a match, a Handle, a Head or a HumanoidRootPart, and what a
-- loose Humanoid or another kind of instance does. Each case prints right after the call and again after a frame.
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
-- A character: Humanoid, Head (2, 1, 1) at (0, 10, 0) with a HatAttachment turned about Y, a HumanoidRootPart below it
local function Rig(RigName, Options)
	Options = Options or {}
	local Model = Instance.new("Model")
	Model.Name = RigName
	if not Options.NoRoot then
		Part(Model, "HumanoidRootPart", Vector3.new(2, 2, 1), CFrame.new(0, 8, 0))
	end
	if not Options.NoHead then
		local Head = Part(Model, "Head", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0))
		Attach(Head, "HatAttachment", CFrame.new(0, 0.5, 0) * CFrame.Angles(0, math.rad(90), 0))
		Attach(Head, "HairAttachment", CFrame.new(0.25, 0.5, 0))
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.Parent = Model
	return Model, Humanoid
end
-- An accessory: Handle (1, 1, 1) at (5, 5, 5) holding the named attachments
local function Hat(HatName, Attachments, Class)
	local Accessory = Instance.new(Class or "Accessory")
	Accessory.Name = HatName
	local Handle = Part(Accessory, "Handle", Vector3.new(1, 1, 1), CFrame.new(5, 5, 5))
	Handle.Anchored = false
	for Index, AttachmentName in Attachments do
		Attach(Handle, AttachmentName, CFrame.new(0, -0.25 * Index, 0.125) * CFrame.Angles(math.rad(30), 0, 0))
	end
	return Accessory, Handle
end
local function Describe(Label, Accessory)
	print(Label .. " parent " .. Name(Accessory.Parent))
	for _, X in Accessory:GetDescendants() do
		if X:IsA("JointInstance") then
			print(Label .. " joint " .. X.ClassName .. " " .. X.Name .. " in " .. Name(X.Parent) .. " p0 " .. Name(X.Part0) .. " p1 " .. Name(X.Part1) .. " enabled " .. tostring(X.Enabled))
			print(Label .. " c0 " .. CF(X.C0) .. " c1 " .. CF(X.C1))
		elseif X:IsA("Constraint") or X:IsA("WeldConstraint") then
			print(Label .. " constraint " .. X.ClassName .. " " .. X.Name .. " in " .. Name(X.Parent))
		elseif not X:IsA("Attachment") and X.Name ~= "Handle" then
			print(Label .. " has " .. X.ClassName .. " " .. X.Name .. " in " .. Name(X.Parent))
		end
	end
	local Handle = Accessory:FindFirstChild("Handle")
	if Handle and Handle:IsA("BasePart") then
		print(Label .. " handle " .. V(Handle.Position) .. " anchored " .. tostring(Handle.Anchored) .. " collide " .. tostring(Handle.CanCollide)
			.. " query " .. tostring(Handle.CanQuery) .. " touch " .. tostring(Handle.CanTouch) .. " massless " .. tostring(Handle.Massless)
			.. " locked " .. tostring(Handle.Locked))
	end
end
-- Runs a case: the call (AddAccessory, or "parent" to set the accessory's Parent), the accessory right after it and after a frame
local function Case(Label, Humanoid, Accessory, How)
	local Order = {}
	local Watched = Humanoid.Parent
	local Connection
	if Watched then
		Connection = Watched.DescendantAdded:Connect(function(X)
			table.insert(Order, X.ClassName .. ":" .. X.Name)
		end)
	end
	local Result
	if How == "parent" then
		Result = P.try(function()
			Accessory.Parent = Humanoid.Parent
		end)
	else
		Result = P.try(Humanoid.AddAccessory, Humanoid, Accessory)
	end
	print(Label .. " call " .. Result)
	if typeof(Accessory) == "Instance" then
		Describe(Label .. " now", Accessory)
	end
	task.wait()
	if typeof(Accessory) == "Instance" then
		Describe(Label .. " later", Accessory)
	end
	if Connection then
		Connection:Disconnect()
		print(Label .. " added " .. table.concat(Order, " "))
	end
end

P.sync()
do
	local Model, Humanoid = Rig("Basic")
	Case("basic", Humanoid, (Hat("Hat", { "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("Placed")
	Model.Parent = workspace
	Case("placed", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Parented")
	Case("parented", Humanoid, (Hat("Hat", { "HatAttachment" })), "parent")
end
do
	local Model, Humanoid = Rig("ParentedPlaced")
	Model.Parent = workspace
	Case("parented-placed", Humanoid, (Hat("Hat", { "HatAttachment" })), "parent")
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("NoMatch")
	local Accessory = Hat("Hat", { "WaistBackAttachment" })
	Accessory.AttachmentPoint = CFrame.new(0, -0.25, 0.5) * CFrame.Angles(0, 0, math.rad(45))
	Case("nomatch", Humanoid, Accessory)
end
do
	local Model, Humanoid = Rig("NoMatchPlaced")
	Model.Parent = workspace
	local Accessory = Hat("Hat", { "WaistBackAttachment" })
	Accessory.AttachmentPoint = CFrame.new(0, -0.25, 0.5) * CFrame.Angles(0, 0, math.rad(45))
	Case("nomatch-placed", Humanoid, Accessory)
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("Bare")
	Case("no-attachment", Humanoid, (Hat("Hat", {})))
end
do
	local Model, Humanoid = Rig("NoHandle")
	local Accessory = Instance.new("Accessory")
	Accessory.Name = "Hat"
	Case("no-handle", Humanoid, Accessory)
end
do
	local Model, Humanoid = Rig("FolderHandle")
	local Accessory = Instance.new("Accessory")
	Accessory.Name = "Hat"
	local Handle = Instance.new("Model")
	Handle.Name = "Handle"
	Handle.Parent = Accessory
	Case("folder-handle", Humanoid, Accessory)
end
do
	local Model, Humanoid = Rig("NoHead", { NoHead = true })
	local Torso = Part(Model, "Torso", Vector3.new(2, 2, 1), CFrame.new(0, 8, 0))
	Attach(Torso, "HatAttachment", CFrame.new(0, 1, 0))
	Case("no-head", Humanoid, (Hat("Hat", { "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("NoHeadNoMatch", { NoHead = true })
	Case("no-head-nomatch", Humanoid, (Hat("Hat", { "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("NoRoot", { NoRoot = true })
	Case("no-root", Humanoid, (Hat("Hat", { "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("NoRootPlaced", { NoRoot = true })
	Model.Parent = workspace
	Case("no-root-placed", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Model:Destroy()
end
do
	local Model, Humanoid = Rig("NoRootNoHead", { NoRoot = true, NoHead = true })
	Case("no-root-no-head", Humanoid, (Hat("Hat", { "HatAttachment" })))
end
do
	local Humanoid = Instance.new("Humanoid")
	local Accessory = Hat("Hat", { "HatAttachment" })
	Case("loose", Humanoid, Accessory)
end
do
	local Folder = Instance.new("Folder")
	Folder.Name = "InFolder"
	local Head = Part(Folder, "Head", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0))
	Attach(Head, "HatAttachment", CFrame.new(0, 0.5, 0))
	local Humanoid = Instance.new("Humanoid")
	Humanoid.Parent = Folder
	Case("in-folder", Humanoid, (Hat("Hat", { "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("Both")
	Case("both", Humanoid, (Hat("Hat", { "HairAttachment", "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("Both2")
	Case("both-swapped", Humanoid, (Hat("Hat", { "HatAttachment", "HairAttachment" })))
end
do
	local Model, Humanoid = Rig("FirstNoMatch")
	Case("first-nomatch", Humanoid, (Hat("Hat", { "WaistBackAttachment", "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("TwoHats")
	local First = Hat("First", { "HatAttachment" })
	Case("two-first", Humanoid, First)
	Case("two-second", Humanoid, (Hat("Second", { "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("Nested", { NoHead = true })
	local Body = Instance.new("Model")
	Body.Name = "Body"
	Body.Parent = Model
	local Deep = Part(Body, "Deep", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0))
	Attach(Deep, "HatAttachment", CFrame.new(0, 0.5, 0))
	Case("nested", Humanoid, (Hat("Hat", { "HatAttachment" })))
end
do
	local Model, Humanoid = Rig("RootMatch")
	Attach(Model.HumanoidRootPart, "RootAttachment", CFrame.new(0, 0, 0))
	Case("root-match", Humanoid, (Hat("Hat", { "RootAttachment" })))
end
do
	local Model, Humanoid = Rig("Twice")
	local Accessory = Hat("Hat", { "HatAttachment" })
	Case("twice-first", Humanoid, Accessory)
	Case("twice-second", Humanoid, Accessory)
end
do
	local Model, Humanoid = Rig("Moved1")
	local Other, OtherHumanoid = Rig("Moved2")
	Other.Head.HatAttachment.CFrame = CFrame.new(0, 0.75, 0)
	local Accessory = Hat("Hat", { "HatAttachment" })
	Case("move-first", Humanoid, Accessory)
	Case("move-second", OtherHumanoid, Accessory)
end
do
	local Model, Humanoid = Rig("Already")
	local Accessory = Hat("Hat", { "HatAttachment" })
	Accessory.Parent = Model
	task.wait()
	Describe("already before", Accessory)
	Case("already", Humanoid, Accessory)
end
do
	local Model, Humanoid = Rig("Anchored")
	local Accessory, Handle = Hat("Hat", { "HatAttachment" })
	Handle.Anchored = true
	Handle.CanCollide = true
	Handle.Massless = false
	Case("anchored", Humanoid, Accessory)
end
do
	local Model, Humanoid = Rig("Accoutrement")
	local Ok, Accessory = pcall(function()
		return (Hat("Hat", { "HatAttachment" }, "Accoutrement"))
	end)
	if Ok then
		Case("accoutrement", Humanoid, Accessory)
	else
		print("accoutrement new " .. P.err(Accessory))
	end
end
do
	local Model, Humanoid = Rig("Folder")
	local Folder = Instance.new("Folder")
	Folder.Name = "Thing"
	Case("folder", Humanoid, Folder)
end
do
	local Model, Humanoid = Rig("Tool")
	local Tool = Instance.new("Tool")
	Tool.Name = "Thing"
	Part(Tool, "Handle", Vector3.new(1, 1, 1), CFrame.new(5, 5, 5))
	Case("tool", Humanoid, Tool)
end
do
	local Model, Humanoid = Rig("Nil")
	Case("nil", Humanoid, nil)
end
for _, Kind in { "R15", "R6" } do
	local Ok, Model = pcall(function()
		return Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType[Kind])
	end)
	if not Ok then
		print(Kind .. " rig " .. P.err(Model))
		continue
	end
	Model.Name = "Rig" .. Kind
	Model:PivotTo(CFrame.new(0, 20, 0))
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	Case(Kind .. "-hat", Humanoid, (Hat("Hat", { "HatAttachment" })))
	Case(Kind .. "-waist", Humanoid, (Hat("Belt", { "WaistBackAttachment" })))
	Case(Kind .. "-face", Humanoid, (Hat("Mask", { "FaceFrontAttachment" })))
	Model.Parent = workspace
	Case(Kind .. "-placed", Humanoid, (Hat("Cap", { "HatAttachment" })))
	print(Kind .. " accessories " .. #Humanoid:GetAccessories())
	Model:Destroy()
end
