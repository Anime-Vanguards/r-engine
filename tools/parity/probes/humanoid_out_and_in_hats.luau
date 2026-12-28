-- A scaled R15 with three hats whose Humanoid alone leaves the Workspace and comes back, with its scale values changed before it leaves,
-- while it is out, or after it is back: the Handles' sizes, their joints and the body's sizes at each stage. The hats meet an attachment
-- of the Head, one of the UpperTorso, and none (the HeadWeld); "new" and "same" is the joint against the stage before.
-- parity: physics=on
-- members: Instance.Parent, NumberValue.Value, BasePart.Size, JointInstance.C0, JointInstance.C1
local function V(X)
	return (string.gsub(string.format("%.3f %.3f %.3f", X.X, X.Y, X.Z), "%-0%.000", "0.000"))
end
local function Hat(Name, Meets)
	local Accessory = Instance.new("Accessory")
	Accessory.Name = Name
	local Handle = Instance.new("Part")
	Handle.Name, Handle.Size, Handle.Parent = "Handle", Vector3.new(1, 0.5, 1.5), Accessory
	if Meets then
		local Attachment = Instance.new("Attachment")
		Attachment.Name, Attachment.Position, Attachment.Parent = Meets, Vector3.new(0.25, -0.25, 0.125), Handle
	end
	return Accessory
end
local PARTS = { "HumanoidRootPart", "Head", "UpperTorso", "LeftUpperArm" }
local HATS = { "HeadHat", "TorsoHat", "LooseHat" }
local function Run(Label, Steps)
	local Model = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	local Humanoid = Model.Humanoid
	Model.PrimaryPart.Anchored = true
	Model:PivotTo(CFrame.new(0, 300, 50))
	Hat("HeadHat", "HatAttachment").Parent = Model
	Hat("TorsoHat", "BodyFrontAttachment").Parent = Model
	Hat("LooseHat").Parent = Model
	Humanoid.BodyHeightScale.Value = 1.5
	local Before, Last = {}, {}
	local function Say(Stage)
		local Text = {}
		for _, Name in PARTS do
			local Size = Model[Name].Size
			Before[Name] = Before[Name] or Size
			table.insert(Text, `{Name} {V(Size / Before[Name])}`)
		end
		print(`{Label} | {Stage} | body {table.concat(Text, ", ")}`)
		for _, Name in HATS do
			local Handle = Model[Name].Handle
			local Joints = {}
			for _, X in Model:GetDescendants() do
				if X:IsA("RigidConstraint") and X.Attachment0 and X.Attachment0.Parent == Handle then
					table.insert(Joints, X)
				elseif X:IsA("JointInstance") and (X.Part0 == Handle or X.Part1 == Handle) then
					table.insert(Joints, X)
				end
			end
			local Said = {}
			for _, X in Joints do
				local Kept = if Last[X] then "same" else "new"
				if X:IsA("RigidConstraint") then
					table.insert(Said, `{Kept} {X.Name} at {V(X.Attachment0.Position)} to {if X.Attachment1 then X.Attachment1.Parent.Name else "none"} {if X.Attachment1 then V(X.Attachment1.Position) else ""}`)
				else
					table.insert(Said, `{Kept} {X.Name} C0 {V(X.C0.Position)} C1 {V(X.C1.Position)}`)
				end
			end
			for _, X in Joints do Last[X] = true end
			print(`{Label} | {Stage} | {Name} {V(Handle.Size)} | {if #Said > 0 then table.concat(Said, " and ") else "no joint"}`)
		end
	end
	local Do = {
		change = function()
			Humanoid.BodyWidthScale.Value = 3
			Humanoid.BodyHeightScale.Value = 2
			Humanoid.HeadScale.Value = 1.25
		end,
		out = function() Humanoid.Parent = nil end,
		back = function() Humanoid.Parent = Model end,
		wait = function() task.wait(0.1) end,
	}
	Model.Parent = workspace
	Say("placed")
	task.wait(0.1)
	for _, Step in Steps do
		Do[Step]()
		Say(Step)
	end
	Model:Destroy()
end
P.sync()
Run("never out", { "change", "wait" })
Run("no change", { "out", "wait", "back", "wait" })
Run("before, at once", { "change", "out", "back", "wait" })
Run("before, a while", { "change", "wait", "out", "wait", "back", "wait" })
Run("while out", { "out", "wait", "change", "wait", "back", "wait" })
Run("while out, at once", { "out", "change", "back", "wait" })
Run("after, at once", { "out", "wait", "back", "change", "wait" })
Run("after, a while", { "out", "wait", "back", "wait", "change", "wait" })
