-- Two Humanoids with scales in one model: whose scales size the body as the model comes into the Workspace, and at a later write of
-- either one's height. And a joint whose rig attachment has a saved place that is no number, at the next resize
-- parity: physics=on
-- members: Instance.Parent, JointInstance.C0, JointInstance.C1
local function V(X) return string.format("%.3f %.3f %.3f", X.X, X.Y, X.Z) end
local function Described()
	local Model = game:GetService("Players"):CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	Model.PrimaryPart.Anchored = true
	Model:PivotTo(CFrame.new(0, 300, 50))
	return Model
end
for _, Order in { "the second one taller", "the first one taller", "the second one alone has scales", "the first one alone has scales" } do
	local Model = Described()
	local First = Model.Humanoid
	local Second = First:Clone()
	Second.Name = "Second"
	First.BodyHeightScale.Value = if Order == "the first one taller" then 2 else 1.5
	Second.BodyHeightScale.Value = if Order == "the second one taller" then 2 else 1.5
	local function Bare(Humanoid)
		for _, Child in Humanoid:GetChildren() do if Child:IsA("NumberValue") then Child:Destroy() end end
	end
	if Order == "the second one alone has scales" then Bare(First) elseif Order == "the first one alone has scales" then Bare(Second) end
	Second.Parent = Model
	local Torso, Changes = Model.UpperTorso, 0
	local Before = Torso.Size.Y
	Torso:GetPropertyChangedSignal("Size"):Connect(function() Changes += 1 end)
	Model.Parent = workspace
	local Text = string.format("%.3f of its size", Torso.Size.Y / Before)
	task.wait()
	Text ..= string.format(", %d changes", Changes)
	for _, Name in { "Second", "Humanoid" } do
		local Humanoid = Model[Name]
		local Height = Humanoid:FindFirstChild("BodyHeightScale")
		if not Height then continue end
		Height.Value = 3
		Text ..= string.format(" | %s at 3: %.3f", if Name == "Second" then "the second" else "the first", Torso.Size.Y / Before)
		task.wait()
	end
	print(`{Order} | placed: {Text}`)
	Model:Destroy()
end
for _, Next in { "a height of 2", "a width of 2", "out and in" } do
	for _, What in { "a saved place", "a place" } do
		local Model = Described()
		local Upper, Lower = Model.UpperTorso, Model.LowerTorso
		local Waist = Upper:FindFirstChild("Waist")
		if not Waist or not Waist:IsA("Motor6D") then
			if Waist then Waist:Destroy() end
			Waist = Instance.new("Motor6D")
			Waist.Name, Waist.Part0, Waist.Part1, Waist.Parent = "Waist", Lower, Upper, Upper
		end
		Model.Parent = workspace
		local At, Bad = Lower.WaistRigAttachment, 0 / 0
		local Saved = At:FindFirstChild("OriginalPosition")
		if What == "a place" then At.Position = Vector3.new(0, Bad, 0) elseif Saved then Saved.Value = Vector3.new(0, Bad, 0) end
		if Next == "out and in" then
			Model.Parent = nil
			Model.Parent = workspace
		else
			Model.Humanoid[if Next == "a height of 2" then "BodyHeightScale" else "BodyWidthScale"].Value = 2
		end
		print(`{What} that is no number ({if Saved then "saved before" else "none saved"}), {Next} | attachment {V(At.Position)} | C0 {V(Waist.C0.Position)} | C1 {V(Waist.C1.Position)}`)
		Model:Destroy()
	end
end
