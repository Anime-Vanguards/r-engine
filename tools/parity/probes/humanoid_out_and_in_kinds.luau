-- The joints of three hats while a rig's Humanoid alone leaves its model and comes back, for R6 and R15 rigs with scale values and
-- without: taken to nil, to ReplicatedStorage, destroyed with another put in, with a second Humanoid that stays, and one put into a placed
-- model that had none. "new" and "same" is the joint against the stage before; the rigs are made of parts and anchored.
-- parity: physics=on
-- members: Instance.Parent, Humanoid.RigType, BasePart.CanCollide
local function V(X)
	return (string.gsub(string.format("%.3f %.3f %.3f", X.X, X.Y, X.Z), "%-0%.000", "0.000"))
end
local function Point(Name, At, Part)
	local X = Instance.new("Attachment")
	X.Name, X.Position, X.Parent = Name, At, Part
end
local HATS = { { "HeadHat", "HatAttachment" }, { "TorsoHat", "BodyFrontAttachment" }, { "LooseHat" } }
local SCALES = { BodyHeightScale = 1.5, BodyWidthScale = 2, BodyDepthScale = 3, HeadScale = 1.25 }
local function MakeHumanoid(Kind, Scaled)
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType = Kind
	for _, Name in if Scaled then { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale" } else {} do
		local X = Instance.new("NumberValue")
		X.Name, X.Value, X.Parent = Name, SCALES[Name], Humanoid
	end
	return Humanoid
end
local function Rig(Kind)
	local Model = Instance.new("Model")
	for _, Name in { "HumanoidRootPart", "Head", if Kind == Enum.HumanoidRigType.R15 then "UpperTorso" else "Torso" } do
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.Anchored, Part.Parent = Name, Vector3.new(2, 1, 1), Vector3.new(0, 300, 0), true, Model
		if Name == "Head" then
			Point("HatAttachment", Vector3.new(0, 0.5, 0), Part)
		elseif Name ~= "HumanoidRootPart" then
			Point("BodyFrontAttachment", Vector3.new(0, 0, -0.5), Part)
		end
	end
	for _, Row in HATS do
		local Hat, Handle = Instance.new("Accessory"), Instance.new("Part")
		Hat.Name, Handle.Name, Handle.Size, Handle.Anchored = Row[1], "Handle", Vector3.new(1, 0.5, 1.5), true
		if Row[2] then
			Point(Row[2], Vector3.new(0.25, -0.25, 0.125), Handle)
		end
		Handle.Parent, Hat.Parent = Hat, Model
	end
	return Model
end
local function Watch(Label, Model)
	local Last = {}
	return function(Stage)
		for _, Row in HATS do
			local Handle, Said, Now = Model[Row[1]].Handle, {}, {}
			for _, X in Model:GetDescendants() do
				local Rigid = X:IsA("RigidConstraint") and X.Attachment0 and X.Attachment0.Parent == Handle
				if Rigid or X:IsA("JointInstance") and (X.Part0 == Handle or X.Part1 == Handle) then
					Now[X] = true
					table.insert(Said, `{if Last[X] then "same" else "new"} {X.Name}`)
				end
			end
			for X in Now do
				Last[X] = true
			end
			print(`{Label} | {Stage} | {Row[1]} {V(Handle.Size)}, original {if Handle:FindFirstChild("OriginalSize") then V(Handle.OriginalSize.Value) else "none"}, collides {Handle.CanCollide} | {if #Said > 0 then table.concat(Said, " and ") else "no joint"}`)
		end
	end
end
local Storage = game:GetService("ReplicatedStorage")
P.sync()
for _, Kind in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	for _, Scaled in { false, true } do
		local Name = `{Kind.Name} {if Scaled then "scaled" else "unscaled"}`
		for _, Way in { "nil", "ReplicatedStorage", "destroyed", "beside another", "put in late" } do
			local Model, Humanoid = Rig(Kind), MakeHumanoid(Kind, Scaled)
			local Say = Watch(`{Name}, {Way}`, Model)
			if Way ~= "put in late" then
				Humanoid.Parent = Model
			end
			if Way == "beside another" then
				MakeHumanoid(Kind, Scaled).Parent = Model
			end
			Model.Parent = workspace
			Say("placed")
			task.wait(0.1)
			if Way == "put in late" then
				Humanoid.Parent = Model
				Say("in")
			else
				if Way == "destroyed" then
					Humanoid:Destroy()
				else
					Humanoid.Parent = if Way == "ReplicatedStorage" then Storage else nil
				end
				Say("out")
				task.wait(0.1)
				Say("wait")
				if Way == "destroyed" then
					Humanoid = MakeHumanoid(Kind, Scaled)
				end
				Humanoid.Parent = Model
				Say("back")
			end
			task.wait(0.1)
			Say("later")
			Model:Destroy()
		end
	end
end
