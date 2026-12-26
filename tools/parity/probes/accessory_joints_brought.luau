-- What becomes of the joint an accessory has already as its character comes into the Workspace, or is scaled there: on a clone of a placed
-- character, on another character that brings a clone of its accessory or gets it, on the character itself taken out and put back, each
-- with the scale it had and with another; then a constraint a script made to somewhere else. A joint is marked with an attribute, which a
-- clone of it has too: "old" is a marked one, "new" one made since. Every rig is anchored.
-- parity: physics=on
-- members: Humanoid.AutomaticScalingEnabled, Humanoid.RigType, Humanoid:AddAccessory, Instance:Clone
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local R15, R6 = Enum.HumanoidRigType.R15, Enum.HumanoidRigType.R6
local function Short(V) return `{math.round(V.X * 1000) / 1000} {math.round(V.Y * 1000) / 1000} {math.round(V.Z * 1000) / 1000}` end
local function Point(Name, At, Part)
	local X = Instance.new("Attachment")
	X.Name, X.Position, X.Parent = Name, At, Part
	return X
end
local function Scale(Name, Value, Humanoid)
	local X = Instance.new("NumberValue")
	X.Name, X.Value, X.Parent = Name, Value, Humanoid
	return X
end
local function Rig(Name, Case)
	local Model, Humanoid = Instance.new("Model"), Instance.new("Humanoid")
	Model.Name = Name
	for _, PartName in { "HumanoidRootPart", "Head" } do
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.Anchored, Part.Parent = PartName, Vector3.new(2, 1, 1), Vector3.new(0, 600, 0), true, Model
	end
	Point("HatAttachment", Vector3.new(0, 0.5, 0), Model.Head)
	Humanoid.RigType, Humanoid.AutomaticScalingEnabled, Humanoid.Parent = Case.Kind, not Case.Off, Model
	if Case.Scaled then Scale("HeadScale", 1.5, Humanoid) end
	return Model
end
local function Dress(Model, Matching)
	local Hat, Handle = Instance.new("Accessory"), Instance.new("Part")
	Hat.Name, Handle.Name, Handle.Size, Handle.Position, Handle.Anchored, Handle.Parent = "Hat", "Handle", Vector3.one, Vector3.new(0, 600, 0), true, Hat
	Point(if Matching then "HatAttachment" else "Other", Vector3.new(0, -0.25, 0), Handle)
	Model.Humanoid:AddAccessory(Hat)
end
local function Joints(Model)
	local Handle, All = Model.Hat.Handle, {}
	for _, X in Handle:GetChildren() do
		if X:IsA("JointInstance") or X:IsA("Constraint") then table.insert(All, X) end
	end
	for _, X in Model.Head:GetChildren() do
		if X:IsA("JointInstance") and X.Part1 == Handle then table.insert(All, X) end
	end
	return All
end
local function Mark(Model)
	for _, X in Joints(Model) do X:SetAttribute("Old", true) end
end
local function See(Model)
	local Handle, All = Model.Hat.Handle, {}
	for _, X in Joints(Model) do
		local Other = if X:IsA("Constraint") then X.Attachment1 and X.Attachment1.Parent elseif X.Part0 == Handle then X.Part1 else X.Part0
		local Whose = if not Other then "nothing" elseif Other:IsDescendantOf(Model) then `its {Other.Name}` else `{Other.Parent.Name}'s {Other.Name}`
		local Offsets = if X:IsA("Weld") then ` ({Short(X.C0.Position)}, {Short(X.C1.Position)})` else ""
		table.insert(All, `{if X:GetAttribute("Old") then "old" else "new"} {X.Name} to {Whose}{Offsets}`)
	end
	return `{if #All == 0 then "no joint" else table.concat(All, " and ")}, size {Short(Handle.Size)}, point {Short(Handle:FindFirstChildOfClass("Attachment").Position)}`
end
-- A placed character whose accessory is joined by `Joint`, marked
local function Made(Case, Joint)
	local Model = Rig("Rig", { Kind = Case.Kind, Scaled = Case.Scaled })
	Dress(Model, Joint ~= "HeadWeld")
	Model.Parent = workspace
	-- (a client joins the accessories of an R15 character without scales as one is put in)
	if #Joints(Model) == 0 then Scale("BodyDepthScale", 1, Model.Humanoid):Destroy() end
	Model.Humanoid.AutomaticScalingEnabled = not Case.Off
	local Handle = Model.Hat.Handle
	if Joint == "AccessoryWeld" and Case.Kind == R15 then
		Handle.AccessoryRigidConstraint:Destroy()
		local Weld = Instance.new("Weld")
		Weld.Name, Weld.Part0, Weld.Part1, Weld.C0, Weld.C1, Weld.Parent = "AccessoryWeld", Handle, Model.Head, Handle.HatAttachment.CFrame, Model.Head.HatAttachment.CFrame, Handle
	end
	Mark(Model)
	return Model
end
local CASES = {
	{ Name = "R15 scaled", Kind = R15, Scaled = true },
	{ Name = "R15 with scaling off", Kind = R15, Scaled = true, Off = true },
	{ Name = "R15 without scales", Kind = R15 },
	{ Name = "R6", Kind = R6 },
}
for _, Case in CASES do
	for _, Joint in if Case.Kind == R15 then { "AccessoryRigidConstraint", "AccessoryWeld", "HeadWeld" } else { "AccessoryWeld", "HeadWeld" } do
		local Model = Made(Case, Joint)
		print(`{Case.Name}, {Joint}: {See(Model)}`)
		for _, Value in if Case.Scaled then { 1.5, 2 } else { 1 } do
			local With = if Value == 2 then ", its scale 2" else ""
			local function Set(Other)
				if Value == 2 then Other.Humanoid.HeadScale.Value = 2 end
			end
			local Copy = Model:Clone()
			Copy.Name = "Copy"
			Set(Copy)
			Copy.Parent = workspace
			print(`  a clone{With}: {See(Copy)}`)
			Copy:Destroy()
			local Other = Rig("Other", Case)
			Set(Other)
			Model.Hat:Clone().Parent = Other
			Other.Parent = workspace
			print(`  brought by another{With}: {See(Other)}`)
			Other:Destroy()
			Other = Rig("Other", Case)
			Other.Parent = workspace
			Model.Hat:Clone().Parent = Other
			Set(Other)
			print(`  put into another in the Workspace{if Value == 2 then ", then its scale 2" else ""}: {See(Other)}`)
			Other:Destroy()
		end
		if Joint ~= "HeadWeld" or not Case.Scaled then
			Model.Parent = nil
			local Line = `  taken out: {See(Model)}`
			Mark(Model)
			Model.Parent = workspace
			print(`{Line} | put back: {See(Model)}`)
		end
		if Joint ~= "HeadWeld" and Case.Kind == R15 then
			Mark(Model)
			Model.Parent = ReplicatedStorage
			local Line = `  into ReplicatedStorage: {See(Model)}`
			Model.Parent = workspace
			print(`{Line} | put back: {See(Model)}`)
		end
		Model:Destroy()
		if Case.Scaled then
			Model = Made(Case, Joint)
			Model.Humanoid.HeadScale.Value = 2
			local Line = `  its scale 2 in place: {See(Model)}`
			Scale("BodyWidthScale", 3, Model.Humanoid)
			print(`{Line} | a width of 3 put in: {See(Model)}`)
			Model:Destroy()
		end
	end
end
-- A constraint named as the engine's
local Else = Rig("Else", CASES[1])
Else.Parent = workspace
local ENDS = {
	{ "to the attachment that matches", function(Hat, Head) return Hat, Head end },
	{ "to nothing", function(Hat) return Hat, nil end },
	{ "from nothing", function(_, Head) return nil, Head end },
	{ "the other way round", function(Hat, Head) return Head, Hat end },
	{ "to another of its attachments", function(Hat, _, Model) return Hat, Point("Lower", Vector3.yAxis, Model.HumanoidRootPart) end },
	{ "from another of the Handle's", function(Hat, Head) return Point("Upper", Vector3.yAxis, Hat.Parent), Head end },
	{ "to another character", function(Hat) return Hat, Else.Head.HatAttachment end },
}
for _, Case in { CASES[1], CASES[3], CASES[4] } do
	for _, Ends in ENDS do
		local Model = Rig("Rig", Case)
		Dress(Model, true)
		local Handle, X = Model.Hat.Handle, Instance.new("RigidConstraint")
		X.Name, X.Parent = "AccessoryRigidConstraint", Handle
		X.Attachment0, X.Attachment1 = Ends[2](Handle.HatAttachment, Model.Head.HatAttachment, Model)
		Mark(Model)
		Model.Parent = workspace
		local Line = `{Case.Name}, a constraint {Ends[1]}: {See(Model)}`
		if Case.Scaled then
			Model.Humanoid.HeadScale.Value = 2
			Line ..= ` | its scale 2: {See(Model)}`
		end
		Model.Parent = nil
		print(`{Line} | taken out: {See(Model)}`)
		Model:Destroy()
	end
end
Else:Destroy()
