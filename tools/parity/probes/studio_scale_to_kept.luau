-- Model:ScaleTo and what a model keeps of what it scaled, to the last digit: a SurfaceGui's PixelsPerStud past the end of its range and
-- what a script's write of it gives ("pixels"), a scale value of 0.95 ("head"), positions of parts, joints and attachments through 1.7 and
-- back ("place"), a clone of a scaled R15 ("clone"), whom an Explosion scaled past 100 studs reaches ("blast"), a description put on a
-- scaled R15 ("description"), when a part and a spring start over from what they read ("kept"), and Humanoid:ReplaceBodyPartR15 on a
-- scaled R15 ("replace")
-- parity: physics=on
-- members: Model:ScaleTo, Model:GetScale, Explosion.BlastRadius, Explosion.Hit
local function V(Value)
	return `{P.num(Value.X)},{P.num(Value.Y)},{P.num(Value.Z)}`
end
local function Block(Name, Size, Position, Parent)
	local Part = Instance.new("Part")
	Part.Name, Part.Anchored, Part.Size, Part.Position, Part.Parent = Name, true, Size, Position, Parent
	return Part
end

-- pixels
for _, Case in { { 1.5, 2 }, { 0.5, 0.5 }, { 1.5, 0.5 }, { 6000, 2 } } do
	local Model = Instance.new("Model")
	local Face = Block("Face", Vector3.new(4, 4, 1), Vector3.new(0, 3000, 0), Model)
	local Gui = Instance.new("SurfaceGui")
	Gui.SizingMode, Gui.PixelsPerStud, Gui.Parent = Enum.SurfaceGuiSizingMode.PixelsPerStud, Case[1], Face
	Model.Parent = workspace
	task.wait(0.1)
	local Line = { `{P.num(Gui.PixelsPerStud)} {P.num(Gui.AbsoluteSize.X)}x{P.num(Gui.AbsoluteSize.Y)}` }
	for _, Scale in { Case[2], 1 } do
		Model:ScaleTo(Scale)
		task.wait(0.1)
		table.insert(Line, `at {Scale}: {P.num(Gui.PixelsPerStud)} {P.num(Gui.AbsoluteSize.X)}x{P.num(Gui.AbsoluteSize.Y)}`)
	end
	print("pixels", Case[1], table.concat(Line, ", "))
	Model:Destroy()
end
for _, Written in { 0.5, 0, -1, 1, 10000, 20000 } do
	local Gui = Instance.new("SurfaceGui")
	Gui.PixelsPerStud = Written
	print("pixels written", Written, P.num(Gui.PixelsPerStud))
	Gui:Destroy()
end

local function Rig(Originals)
	local Model = game:GetService("Players"):CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	for _, X in Model:GetDescendants() do
		if X:IsA("BasePart") then
			X.Anchored = true
		elseif X:IsA("Vector3Value") and not Originals then
			X:Destroy()
		end
	end
	return Model
end
local SCALES = { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale" }
local function See(Label, Model)
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	local Values = {}
	for _, Name in SCALES do
		local Value = Humanoid:FindFirstChild(Name)
		table.insert(Values, if Value then P.num(Value.Value) else "none")
	end
	print(`{Label}: torso {V(Model.UpperTorso.Size)}, head {V(Model.Head.Size)}, root {V(Model.HumanoidRootPart.Size)}, foot {V(Model.LeftFoot.Size)}`)
	print(`{Label}: hip {P.num(Humanoid.HipHeight)}, values {table.concat(Values, " ")}, scale {P.num(Model:GetScale())}`)
end

-- head
do
	local Model = Rig(true)
	Model.Humanoid.HeadScale.Value = 0.95
	Model.Parent = workspace
	P.sync()
	See("head 0.95", Model)
	for _, Scale in { 1.7, 1 } do
		Model:ScaleTo(Scale)
		P.sync()
		See(`head 0.95 at {Scale}`, Model)
	end
	Model:Destroy()
end

-- place
do
	local Model = Instance.new("Model")
	local Pivot = Block("Pivot", Vector3.new(1, 1, 1), Vector3.new(0.1, 3000, 0.3), Model)
	Model.PrimaryPart = Pivot
	local Line = Random.new(5)
	local function Near()
		return Vector3.new(Line:NextNumber(-20, 20), Line:NextNumber(-20, 20), Line:NextNumber(-20, 20))
	end
	local Things = {}
	for Index = 1, 6 do
		local Part = Block(`Part{Index}`, Vector3.new(1, 2, 3) * (Index / 7), Pivot.Position + Near(), Model)
		local Attachment = Instance.new("Attachment")
		Attachment.Position, Attachment.Parent = Near(), Part
		local Weld = Instance.new("Weld")
		Weld.C0, Weld.C1, Weld.Enabled = CFrame.new(Near()), CFrame.new(Near()), false
		Weld.Part0, Weld.Part1, Weld.Parent = Pivot, Part, Part
		Things[Index] = { Part, Attachment, Weld }
	end
	Model.Parent = workspace
	local function Read(Label)
		for Index, Thing in Things do
			print("place", Index, Label, `part {V(Thing[1].Position)}, size {V(Thing[1].Size)}, attachment {V(Thing[2].Position)}, C0 {V(Thing[3].C0.Position)}, C1 {V(Thing[3].C1.Position)}`)
		end
	end
	Read("first")
	Model:ScaleTo(1.7)
	Read("at 1.7")
	Model:ScaleTo(1)
	Read("back at 1")
	Model:Destroy()
end

-- clone
for _, Originals in { true, false } do
	local Label = `clone {if Originals then "with" else "without"} originals`
	local Model = Rig(Originals)
	Model.Parent = workspace
	P.sync()
	Model:ScaleTo(1.7)
	P.sync()
	See(Label .. ", its source at 1.7", Model)
	local Clone = Model:Clone()
	Model:Destroy()
	Clone.Parent = workspace
	P.sync()
	See(Label .. ", placed", Clone)
	Clone:ScaleTo(1)
	P.sync()
	See(Label .. ", at 1", Clone)
	Clone.Humanoid.BodyHeightScale.Value = 1.25
	P.sync()
	See(Label .. ", height 1.25", Clone)
	Clone:Destroy()
end

-- blast
for _, Scale in { 1, 2 } do
	local Model = Instance.new("Model")
	local Holder = Block("Holder", Vector3.new(1, 1, 1), Vector3.new(0, 6000, 0), Model)
	Model.PrimaryPart = Holder
	local Blast = Instance.new("Explosion")
	Blast.BlastRadius, Blast.BlastPressure, Blast.DestroyJointRadiusPercent = 80, 0, 0
	Blast.Position, Blast.Parent = Holder.Position, Model
	Model:ScaleTo(Scale)
	local Radius, Position = Blast.BlastRadius, Blast.Position
	Blast.Parent = nil
	local Targets = Instance.new("Folder")
	Targets.Parent = workspace
	for _, Distance in { 70, 90, 110, 150, 170 } do
		local Target = Block(tostring(Distance), Vector3.new(1, 1, 1), Holder.Position + Vector3.new(Distance, 0, 0), Targets)
		Target.Anchored = false
	end
	local Hit = {}
	Blast.Hit:Connect(function(Part)
		table.insert(Hit, tonumber(Part.Name) or 0)
	end)
	Blast.Position, Blast.Parent = Holder.Position, workspace
	task.wait(0.5)
	table.sort(Hit)
	print("blast at", Scale, `BlastRadius {P.num(Radius)}, moved {Position ~= Holder.Position}, hit {table.concat(Hit, " ")}`)
	Targets:Destroy()
	Model:Destroy()
	Blast:Destroy()
end

-- description
for _, Scale in { 1, 2 } do
	local Model = Rig(true)
	Model.Parent = workspace
	P.sync()
	Model:ScaleTo(Scale)
	P.sync()
	See(`description at {Scale}, before`, Model)
	local Description = Instance.new("HumanoidDescription")
	Description.HeightScale, Description.HeadScale = 1.05, 0.95
	print(`description at {Scale}`, "applied", (pcall(Model.Humanoid.ApplyDescription, Model.Humanoid, Description)))
	P.sync()
	See(`description at {Scale}, after`, Model)
	Model:ScaleTo(1)
	P.sync()
	See(`description at {Scale}, then at 1`, Model)
	Model:Destroy()
end

-- kept: a part of 0.05 studs and a spring's FreeLength of 1 are both held at a limit at 0.01, so what they come back to says whether the
-- model still knew their values at scale 1 or started from what they read
local function Kept(Label, Step)
	local Model, Folder, Other = Instance.new("Model"), Instance.new("Folder"), Instance.new("Folder")
	Model.Name, Folder.Name, Other.Name = "Kept", "Folder", "Other"
	Folder.Parent, Other.Parent = Model, Model
	local Small = Block("Small", Vector3.new(0.05, 0.05, 0.05), Vector3.new(0, 3000, 0), Folder)
	local Spring = Instance.new("SpringConstraint")
	Spring.FreeLength, Spring.Parent = 1, Folder
	Model.Parent = workspace
	Model:ScaleTo(0.01)
	local Middle = `{P.num(Small.Size.X)} {P.num(Spring.FreeLength)}`
	Step(Model, Folder, Other, Small, Spring)
	Model:ScaleTo(1)
	print("kept", `{Label}:`, Middle, "|", P.num(Small.Size.X), P.num(Spring.FreeLength))
	Model:Destroy()
end
Kept("nothing", function() end)
Kept("out of the model and in", function(_, Folder, _, Small, Spring)
	Small.Parent, Spring.Parent = nil, nil
	Small.Parent, Spring.Parent = Folder, Folder
end)
Kept("out of the model and in, a frame between", function(_, Folder, _, Small, Spring)
	Small.Parent, Spring.Parent = nil, nil
	task.wait()
	Small.Parent, Spring.Parent = Folder, Folder
end)
Kept("their folder out of the model and in", function(Model, Folder)
	Folder.Parent = nil
	Folder.Parent = Model
end)
Kept("their folder into another folder of the model", function(_, Folder, Other)
	Folder.Parent = Other
end)
Kept("to another folder of the model", function(_, _, Other, Small, Spring)
	Small.Parent, Spring.Parent = Other, Other
end)
Kept("to another folder of the model and back", function(_, Folder, Other, Small, Spring)
	Small.Parent, Spring.Parent = Other, Other
	Small.Parent, Spring.Parent = Folder, Folder
end)
Kept("the model out of the Workspace and in", function(Model)
	Model.Parent = nil
	Model.Parent = workspace
end)
Kept("out while the model goes to 0.02 and back, then in", function(Model, Folder, _, Small, Spring)
	Small.Parent, Spring.Parent = nil, nil
	Model:ScaleTo(0.02)
	Model:ScaleTo(0.01)
	Small.Parent, Spring.Parent = Folder, Folder
end)
-- the same with no script holding what the model scaled
do
	local function Make()
		local Model = Instance.new("Model")
		Model.Name = "Unheld"
		Block("Small", Vector3.new(0.05, 0.05, 0.05), Vector3.new(0, 3000, 0), Model)
		local Spring = Instance.new("SpringConstraint")
		Spring.FreeLength, Spring.Parent = 1, Model
		Model.Parent = workspace
		Model:ScaleTo(0.01)
	end
	Make()
	for _ = 1, 40 do
		table.create(200000, 0)
		task.wait(0.1)
	end
	workspace.Unheld:ScaleTo(1)
	print("kept", "unheld for four seconds:", P.num(workspace.Unheld.Small.Size.X), P.num(workspace.Unheld.SpringConstraint.FreeLength))
	workspace.Unheld:Destroy()
end

-- replace: the new part is a copy of the old one at scale 1, with the originals a body part of an R15 holds or none
for _, Way in { "at 1", "at 2", "HeadScale 1.5", "width 1.5" } do
	for _, Name in { "LeftFoot", "Head" } do
		for _, Originals in { true, false } do
			local Model = Rig(true)
			local New = Model[Name]:Clone()
			for _, X in New:GetDescendants() do
				if X:IsA("JointInstance") or X:IsA("Constraint") or X:IsA("Vector3Value") and not Originals then
					X:Destroy()
				end
			end
			Model.Parent = workspace
			P.sync()
			if Way == "at 2" then
				Model:ScaleTo(2)
			elseif Way == "HeadScale 1.5" then
				Model.Humanoid.HeadScale.Value = 1.5
			elseif Way == "width 1.5" then
				Model.Humanoid.BodyWidthScale.Value = 1.5
			end
			P.sync()
			local Label = `replace {Name} {Way} {if Originals then "with" else "without"} originals`
			local Attachment, Joint = if Name == "Head" then "NeckRigAttachment" else "LeftAnkleRigAttachment", if Name == "Head" then "Neck" else "LeftAnkle"
			local function Show(When, Found)
				local Original, Motor = Found:FindFirstChild("OriginalSize"), Model:FindFirstChild(Joint, true)
				local Joined = if Motor and Motor:IsA("Motor6D") then `{V(Motor.C0.Position)} {V(Motor.C1.Position)}` elseif Motor then Motor.ClassName else "none"
				print(`{Label}, {When}: size {V(Found.Size)} of {if Original then V(Original.Value) else "none"}, attachment {V(Found[Attachment].Position)}, joint {Joined}`)
			end
			Show("old", Model[Name])
			local Fine, Answer = pcall(Model.Humanoid.ReplaceBodyPartR15, Model.Humanoid, Enum.BodyPartR15[Name], New)
			print(`{Label}: {Fine} {if Fine then tostring(Answer) else P.err(Answer)}`)
			Show("new", New)
			P.sync()
			Show("new later", New)
			print(`{Label}: hip {P.num(Model.Humanoid.HipHeight)}`)
			Model:Destroy()
		end
	end
end
