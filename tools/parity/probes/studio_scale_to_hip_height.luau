-- Model:ScaleTo and the HipHeight of the Humanoids under the model: at any depth, in a nested model, in a folder, at 0 and below 0,
-- in the Workspace or out of it, back to 1, and how often its HipHeight's own signal fires. Then an R15 with an Accessory ("rig"), with its
-- parts' OriginalSizes and without them, scaled to 2 outside the Workspace and placed in it, or scaled there: its parts, OriginalSizes and scale values
-- parity: physics=on
-- members: Model:ScaleTo, Humanoid.HipHeight
local function F(Value)
	return string.format("%.4f", Value)
end
local function Rig(Parent, HipHeight)
	local Root = Instance.new("Part")
	Root.Name = "HumanoidRootPart"
	Root.Anchored = true
	Root.Parent = Parent
	local Humanoid = Instance.new("Humanoid")
	Humanoid.HipHeight = HipHeight
	Humanoid.Parent = Parent
	return Humanoid
end
for _, Place in { "loose", "workspace" } do
	for _, HipHeight in { 2.1924, 1, 0, -1 } do
		local Model = Instance.new("Model")
		local Humanoid = Rig(Model, HipHeight)
		if Place == "workspace" then
			Model.Parent = workspace
		end
		local Heights = {}
		for _, Scale in { 2.5, 0.4, 0.4, 1 } do
			Model:ScaleTo(Scale)
			table.insert(Heights, F(Humanoid.HipHeight))
		end
		print(Place, F(HipHeight), table.concat(Heights, " "))
		Model:Destroy()
	end
end
local Outer, Inner, Folder = Instance.new("Model"), Instance.new("Model"), Instance.new("Folder")
Inner.Parent, Folder.Parent = Outer, Outer
local InModel, InFolder = Rig(Inner, 3), Rig(Folder, 3)
Outer:ScaleTo(2)
print("nested", F(InModel.HipHeight), "in a folder", F(InFolder.HipHeight))
Inner:ScaleTo(1)
print("inner back to 1", F(InModel.HipHeight), "in a folder", F(InFolder.HipHeight))
InModel.HipHeight = 5
Outer:ScaleTo(1)
print("written between", F(InModel.HipHeight), F(InFolder.HipHeight))
local Heard = 0
InFolder:GetPropertyChangedSignal("HipHeight"):Connect(function()
	Heard += 1
end)
Outer:ScaleTo(3)
task.wait()
task.wait()
print("signals", Heard)
Outer:Destroy()

local function G(Value)
	return string.format("%.4g", Value)
end
local function S(Value)
	return `{G(Value.X)},{G(Value.Y)},{G(Value.Z)}`
end
local function See(Label, Model)
	local Line = {}
	for _, Part in { Model.UpperTorso, Model.Head, Model.HumanoidRootPart, Model.Hat.Handle } do
		local Original = Part:FindFirstChild("OriginalSize")
		table.insert(Line, `{Part.Name} {S(Part.Size)} of {if Original then S(Original.Value) else "none"}`)
	end
	local Values = {}
	for _, Name in { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale" } do
		table.insert(Values, G(Model.Humanoid[Name].Value))
	end
	print(`rig {Label}: {table.concat(Line, ", ")}, hip {G(Model.Humanoid.HipHeight)}, values {table.concat(Values, " ")}, scale {G(Model:GetScale())}`)
end
for _, Originals in { true, false } do
	for _, Outside in { true, false } do
		local Model = game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
		local Accessory, Handle, Attachment = Instance.new("Accessory"), Instance.new("Part"), Instance.new("Attachment")
		Accessory.Name, Handle.Name, Handle.Size, Attachment.Name = "Hat", "Handle", Vector3.new(1, 0.5, 1), "HatAttachment"
		Attachment.Parent, Handle.Parent, Accessory.Parent = Handle, Accessory, Model
		for _, X in Model:GetDescendants() do
			if X:IsA("BasePart") then
				X.Anchored = true
			elseif X:IsA("Vector3Value") and not Originals then
				X:Destroy()
			end
		end
		local Label = `{if Originals then "with" else "without"} originals, scaled {if Outside then "outside" else "inside"}`
		if Outside then
			Model:ScaleTo(2)
			See(Label .. ", at 2", Model)
			Model.Parent = workspace
			P.sync()
			See(Label .. ", placed", Model)
		else
			Model.Parent = workspace
			P.sync()
			See(Label .. ", placed", Model)
			Model:ScaleTo(2)
			P.sync()
			See(Label .. ", at 2", Model)
		end
		Model:ScaleTo(1)
		P.sync()
		See(Label .. ", back at 1", Model)
		Model:Destroy()
	end
end
