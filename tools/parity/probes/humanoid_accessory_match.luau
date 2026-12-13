-- Which character attachment an Accessory meets when more than one could (services/accessories.rs, "Characters" in
-- docs/engine.md): the orders of the Handle's and the character's attachments, two parts holding the same name, an attachment
-- out of a part, another accessory's Handle; what leaving the character does to the joint and the Handle, and a character entering
-- the Workspace with its accessories (an R15 body's scales, a joint made before, the HeadWeld). Every rig is anchored.
local Players = game:GetService("Players")
local function V(X)
	return P.f32s(X.X, X.Y, X.Z)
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
local function Attach(Parent, AttachmentName, Y)
	local X = Instance.new("Attachment")
	X.Name = AttachmentName
	X.Position = Vector3.new(0, Y, 0)
	X.Parent = Parent
	return X
end
local function Rig(RigName, Build)
	local Model = Instance.new("Model")
	Model.Name = RigName
	Part(Model, "HumanoidRootPart", Vector3.new(2, 2, 1), CFrame.new(0, 8, 0))
	Build(Model)
	Instance.new("Humanoid").Parent = Model
	return Model, Model:FindFirstChildOfClass("Humanoid")
end
local function Hat(HatName, Attachments)
	local Accessory = Instance.new("Accessory")
	Accessory.Name = HatName
	local Handle = Part(Accessory, "Handle", Vector3.new(1, 1, 1), CFrame.new(5, 5, 5))
	Handle.Anchored = false
	for Index, AttachmentName in Attachments do
		Attach(Handle, AttachmentName, -0.1 * Index)
	end
	return Accessory, Handle
end
local function Joints(Label, Model, Accessory)
	local Found = {}
	for _, X in Model:GetDescendants() do
		if X:IsA("JointInstance") then
			table.insert(Found, X.ClassName .. " " .. X.Name .. " in " .. Name(X.Parent) .. " p1 " .. Name(X.Part1) .. " c0y " .. P.f32(X.C0.Y) .. " c1y " .. P.f32(X.C1.Y))
		elseif X:IsA("RigidConstraint") then
			table.insert(Found, X.ClassName .. " " .. X.Name .. " a0 " .. Name(X.Attachment0) .. " a1 " .. Name(X.Attachment1))
		end
	end
	print(Label .. " joints " .. #Found)
	for _, Line in Found do
		print(Label .. " joint " .. Line)
	end
	local Handle = Accessory and Accessory:FindFirstChild("Handle")
	if Handle then
		local Original = Handle:FindFirstChild("OriginalSize")
		print(Label .. " handle " .. V(Handle.Size) .. " collide " .. tostring(Handle.CanCollide) .. " original " .. (if Original then V(Original.Value) else "none") .. " children " .. #Handle:GetChildren())
	end
end
-- Head (and a Torso) holding the named attachments, in that order
local function Ordered(Label, HeadNames, HandleNames, Extra)
	local Model, Humanoid = Rig(Label, function(Model)
		local Head = Part(Model, "Head", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0))
		for Index, AttachmentName in HeadNames do
			Attach(Head, AttachmentName, Index)
		end
		if Extra then
			Extra(Model)
		end
	end)
	Model.Parent = workspace
	local Accessory = Hat("Hat", HandleNames)
	Humanoid:AddAccessory(Accessory)
	Joints(Label, Model, Accessory)
	Model:Destroy()
end

P.sync()
print("server " .. tostring(game:GetService("RunService"):IsServer()))
Ordered("hat-hair/hat-hair", { "HatAttachment", "HairAttachment" }, { "HatAttachment", "HairAttachment" })
Ordered("hair-hat/hat-hair", { "HairAttachment", "HatAttachment" }, { "HatAttachment", "HairAttachment" })
Ordered("hair-hat/hair-hat", { "HairAttachment", "HatAttachment" }, { "HairAttachment", "HatAttachment" })
Ordered("hat-hair/hair-hat", { "HatAttachment", "HairAttachment" }, { "HairAttachment", "HatAttachment" })
Ordered("z-y/z-y", { "ZAttachment", "YAttachment" }, { "ZAttachment", "YAttachment" })
Ordered("y-z/z-y", { "YAttachment", "ZAttachment" }, { "ZAttachment", "YAttachment" })
Ordered("z-y/y-z", { "ZAttachment", "YAttachment" }, { "YAttachment", "ZAttachment" })
Ordered("y-z/y-z", { "YAttachment", "ZAttachment" }, { "YAttachment", "ZAttachment" })
Ordered("a-b-c/c-a", { "AAttachment", "BAttachment", "CAttachment" }, { "CAttachment", "AAttachment" })
Ordered("c-b-a/a-c", { "CAttachment", "BAttachment", "AAttachment" }, { "AAttachment", "CAttachment" })
Ordered("plain-names", { "Top", "Front" }, { "Front", "Top" })
Ordered("torso-after", { "HatAttachment" }, { "WaistAttachment" }, function(Model)
	Attach(Part(Model, "Torso", Vector3.new(2, 2, 1), CFrame.new(0, 8, 0)), "WaistAttachment", 3)
	Attach(Part(Model, "Tail", Vector3.new(1, 1, 1), CFrame.new(0, 7, 0)), "WaistAttachment", 4)
end)
do
	-- two parts with the same attachment name, in either order among the model's children
	for _, First in { "Tail", "Torso" } do
		local Model, Humanoid = Rig("same-" .. First, function(Model)
			Part(Model, "Head", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0))
			local Second = if First == "Tail" then "Torso" else "Tail"
			Attach(Part(Model, First, Vector3.new(1, 1, 1), CFrame.new(0, 7, 0)), "WaistAttachment", 3)
			Attach(Part(Model, Second, Vector3.new(1, 1, 1), CFrame.new(0, 6, 0)), "WaistAttachment", 4)
		end)
		Model.Parent = workspace
		local Accessory = Hat("Belt", { "WaistAttachment" })
		Humanoid:AddAccessory(Accessory)
		Joints("same-" .. First, Model, Accessory)
		Model:Destroy()
	end
end
do
	-- the only attachment of the name is in a Folder in the character, or in another accessory's Handle
	local Model, Humanoid = Rig("elsewhere", function(Model)
		Part(Model, "Head", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0))
		local Folder = Instance.new("Folder")
		Folder.Name = "Bits"
		Folder.Parent = Model
		Attach(Folder, "WaistAttachment", 2)
	end)
	Model.Parent = workspace
	local First = Hat("First", { "HatAttachment", "PinAttachment" })
	Humanoid:AddAccessory(First)
	Joints("elsewhere-first", Model, First)
	local Belt = Hat("Belt", { "WaistAttachment" })
	Humanoid:AddAccessory(Belt)
	Joints("elsewhere-folder", Model, Belt)
	local Pin = Hat("Pin", { "PinAttachment" })
	Humanoid:AddAccessory(Pin)
	Joints("elsewhere-pin", Model, Pin)
	-- leaving the character, to the Workspace and then back
	First.Parent = workspace
	Joints("left-model", Model, First)
	Joints("left-first", First, First)
	task.wait()
	Joints("left-later", First, First)
	First.Parent = Model
	Joints("back", Model, First)
	First:Destroy()
	Model:Destroy()
end
do
	-- a character entering the Workspace with its accessories: one joined before, one without a match, and an R15 body's
	local Model, Humanoid = Rig("entering", function(Model)
		local Head = Part(Model, "Head", Vector3.new(2, 1, 1), CFrame.new(0, 10, 0))
		Attach(Head, "HatAttachment", 0.5)
	end)
	local Joined, JoinedHandle = Hat("Joined", { "HatAttachment" })
	local Weld = Instance.new("Weld")
	Weld.Name = "AccessoryWeld"
	Weld.Part0 = JoinedHandle
	Weld.Part1 = Model.Head
	Weld.Parent = JoinedHandle
	Humanoid:AddAccessory(Joined)
	local Odd = Hat("Odd", { "NoSuchAttachment" })
	Humanoid:AddAccessory(Odd)
	Joints("entering-before", Model, Joined)
	Model.Parent = workspace
	Joints("entering-joined", Model, Joined)
	Joints("entering-odd", Odd, Odd)
	Model:Destroy()
end
for _, Kind in { "R15", "R6" } do
	local Description = Instance.new("HumanoidDescription")
	Description.HeadScale = 1.5
	Description.WidthScale = 0.8
	local Model = Players:CreateHumanoidModelFromDescriptionAsync(Description, Enum.HumanoidRigType[Kind])
	for _, X in Model:GetChildren() do
		if X:IsA("BasePart") then
			X.Anchored = true
		end
	end
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	local Cap = Hat("Cap", { "HatAttachment" })
	Humanoid:AddAccessory(Cap)
	local Odd = Hat("Odd", { "NoSuchAttachment" })
	Humanoid:AddAccessory(Odd)
	Model.Parent = workspace
	Joints(Kind .. "-entering-cap", Cap, Cap)
	Joints(Kind .. "-entering-odd", Odd, Odd)
	task.wait()
	Joints(Kind .. "-entering-cap-later", Cap, Cap)
	Model:Destroy()
end
