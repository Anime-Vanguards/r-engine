-- When a character's accessories are joined to it, by its rig type, Humanoid.AutomaticScalingEnabled and the scale values its Humanoid
-- holds: a hat put in before and after the character is placed, then a write of a scale, a turn of AutomaticScalingEnabled, another
-- write, and the character taken out of the Workspace and put back; then the turn alone, with no scale written; and the other
-- changes of a scale value (put in, taken out, renamed, written with no part changing size). Every rig is anchored.
-- parity: physics=on
-- members: Humanoid.AutomaticScalingEnabled, Humanoid.RigType, Humanoid:AddAccessory
local Players = game:GetService("Players")
local SCALES = { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale", "BodyTypeScale", "BodyProportionScale" }
local function Parts(Kind, Scales)
	local Model = Instance.new("Model")
	for _, Name in { "HumanoidRootPart", "Head" } do
		local Part = Instance.new("Part")
		Part.Name, Part.Parent = Name, Model
	end
	local Point = Instance.new("Attachment")
	Point.Name, Point.Parent = "HatAttachment", Model.Head
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType, Humanoid.Parent = Kind, Model
	for _, Name in Scales or {} do
		local Scale = Instance.new("NumberValue")
		Scale.Name, Scale.Value, Scale.Parent = Name, if Name == "BodyTypeScale" or Name == "BodyProportionScale" then 0 else 1, Humanoid
	end
	return Model
end
local function Dress(Humanoid)
	local Hat, Handle, Point = Instance.new("Accessory"), Instance.new("Part"), Instance.new("Attachment")
	Handle.Name, Handle.Size, Handle.Parent = "Handle", Vector3.one, Hat
	Point.Name, Point.Parent = "HatAttachment", Handle
	Humanoid:AddAccessory(Hat)
	return Handle
end
local function Joint(Handle)
	for _, X in Handle:GetChildren() do
		if X:IsA("JointInstance") or X:IsA("Constraint") then return X.ClassName end
	end
	return "none"
end
local function Case(Label, Model, Auto, DressedFirst)
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	Humanoid.AutomaticScalingEnabled = Auto
	for _, X in Model:GetDescendants() do
		if X:IsA("BasePart") then X.Anchored = true end
	end
	Model:PivotTo(CFrame.new(0, 600, 0))
	local Handle
	if DressedFirst then
		Handle = Dress(Humanoid)
		Model.Parent = workspace
	else
		Model.Parent = workspace
		Handle = Dress(Humanoid)
	end
	local Line = `{Label}, scaling {if Auto then "on" else "off"}, {if DressedFirst then "dressed, then placed" else "placed, then dressed"} | at once {Joint(Handle)}`
	task.wait(0.2)
	Line ..= ` | later {Joint(Handle)}`
	local Scale = Humanoid:FindFirstChild("BodyHeightScale") or Humanoid:FindFirstChildOfClass("NumberValue")
	if Scale then
		Scale.Value += 0.2
		Line ..= ` | {Scale.Name} written {Joint(Handle)}`
	end
	Humanoid.AutomaticScalingEnabled = not Auto
	Line ..= ` | scaling turned {Joint(Handle)}`
	if Scale then
		Scale.Value += 0.2
		Line ..= ` | written {Joint(Handle)}`
	end
	Model.Parent = nil
	Model.Parent = workspace
	print(`{Line} | out and in {Joint(Handle)}`)
	Model:Destroy()
end
for _, Kind in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	for _, Auto in { true, false } do
		for _, DressedFirst in { true, false } do
			Case(`{Kind.Name} of a description`, Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Kind), Auto, DressedFirst)
			Case(`{Kind.Name} of parts`, Parts(Kind), Auto, DressedFirst)
			Case(`{Kind.Name} of parts with every scale`, Parts(Kind, SCALES), Auto, DressedFirst)
		end
	end
end
for _, Name in SCALES do
	Case(`R15 of parts with {Name}`, Parts(Enum.HumanoidRigType.R15, { Name }), true, true)
end
-- The scaling turned on alone: no scale changes, and no part its size
local function Anchor(Model)
	for _, X in Model:GetDescendants() do
		if X:IsA("BasePart") then X.Anchored = true end
	end
	Model:PivotTo(CFrame.new(0, 600, 0))
end
for _, Kind in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	for _, Name in { "of a description", "of parts", "of parts with every scale" } do
		for _, DressedFirst in { true, false } do
			local Model = if Name == "of a description" then Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Kind)
				else Parts(Kind, if Name == "of parts" then nil else SCALES)
			local Humanoid, Handle = Model:FindFirstChildOfClass("Humanoid"), nil
			Humanoid.AutomaticScalingEnabled = false
			Anchor(Model)
			if DressedFirst then Handle = Dress(Humanoid) end
			Model.Parent = workspace
			Handle = Handle or Dress(Humanoid)
			task.wait(0.2)
			local Line = `{Kind.Name} {Name}, {if DressedFirst then "dressed, then placed" else "placed, then dressed"}, scaling off {Joint(Handle)}`
			for _, On in { true, false, true } do
				Humanoid.AutomaticScalingEnabled = On
				Line ..= ` | turned {if On then "on" else "off"} {Joint(Handle)}`
			end
			print(Line)
			Model:Destroy()
		end
	end
end
-- Each change alone, on a character of parts that hangs an accessory added after it was placed
local function Scale(Name, Value, Parent)
	local X = Instance.new("NumberValue")
	X.Name, X.Value, X.Parent = Name, Value, Parent
	return X
end
local CHANGES = {
	{ "a scale put in at 1", function(Humanoid) Scale("BodyHeightScale", 1, Humanoid) end },
	{ "another scale put in at 1", function(Humanoid) Scale("BodyWidthScale", 1, Humanoid) end, "BodyHeightScale" },
	{ "the last scale taken out", function(Humanoid) Humanoid.BodyHeightScale.Parent = nil end, "BodyHeightScale" },
	{ "one of two scales taken out", function(Humanoid) Humanoid.BodyHeightScale.Parent = nil end, "BodyHeightScale", "BodyWidthScale" },
	{ "a value renamed to a scale", function(Humanoid) Humanoid.Other.Name = "BodyHeightScale" end, "Other" },
	{ "a scale renamed", function(Humanoid) Humanoid.BodyHeightScale.Name = "Other" end, "BodyHeightScale", "BodyWidthScale" },
	{ "a body type written", function(Humanoid) Humanoid.BodyTypeScale.Value = 0.5 end, "BodyTypeScale" },
	{ "a scale written as it is", function(Humanoid) Humanoid.BodyHeightScale.Value = 1 end, "BodyHeightScale" },
	{ "scaling written as it is", function(Humanoid) Humanoid.AutomaticScalingEnabled = true end, "BodyHeightScale" },
	{ "the rig type written as it is", function(Humanoid) Humanoid.RigType = Humanoid.RigType end, "BodyHeightScale" },
	{ "the rig type written", function(Humanoid) Humanoid.RigType = if Humanoid.RigType == Enum.HumanoidRigType.R15 then Enum.HumanoidRigType.R6 else Enum.HumanoidRigType.R15 end, "BodyHeightScale" },
}
for _, Kind in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	for _, Change in CHANGES do
		local Model = Parts(Kind)
		local Humanoid = Model:FindFirstChildOfClass("Humanoid")
		for Index = 3, #Change do Scale(Change[Index], 1, Humanoid) end
		Anchor(Model)
		Model.Parent = workspace
		local Handle = Dress(Humanoid)
		task.wait(0.2)
		local Line = `{Kind.Name}, {Change[1]}: {Joint(Handle)}`
		Change[2](Humanoid)
		print(`{Line} | {Joint(Handle)}`)
		Model:Destroy()
	end
end
