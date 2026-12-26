-- More of a model's own moves (weld_model_moves.luau): to where it is, with several joints to parts outside it, held by constraints of
-- other kinds; the order a ScaleTo's parts, joints and attachments say theirs in; and a part's PivotTo with something other than a part
-- below it.
P.sync()
workspace.Gravity = 0
local Step = Vector3.new(0, 0, 4)
local All = { "CFrame", "Position", "AssemblyCenterOfMass", "Orientation", "Rotation" }
local Keys = { "A", "B", "C", "D" }
local function First(M)
	return M:FindFirstChildWhichIsA("BasePart")
end
local Moves = {
	{ "PivotTo as it is", function(M) M:PivotTo(M:GetPivot()) end },
	{ "TranslateBy a little", function(M) M:TranslateBy(Vector3.zAxis * 1e-6) end },
	{ "MoveTo", function(M) M:MoveTo(M:GetPivot().Position + Step) end },
	{ "MoveTo twice", function(M)
		M:MoveTo(M:GetPivot().Position + Step)
		M:MoveTo(M:GetPivot().Position + Step)
	end },
	{ "MoveTo, PivotTo", function(M)
		M:MoveTo(M:GetPivot().Position + Step)
		M:PivotTo(M:GetPivot() + Step)
	end },
	{ "ScaleTo as it is", function(M) M:ScaleTo(1) end },
	{ "SetPrimaryPartCFrame as it is", function(M)
		M.PrimaryPart = First(M)
		M:SetPrimaryPartCFrame(M.PrimaryPart.CFrame)
	end },
	{ "SetPrimaryPartCFrame turned", function(M)
		M.PrimaryPart = First(M)
		M:SetPrimaryPartCFrame(M.PrimaryPart.CFrame * CFrame.Angles(0, math.pi / 2, 0) + Step)
	end },
	{ "MoveTo, a PrimaryPart", function(M)
		M.PrimaryPart = First(M)
		M:MoveTo(M.PrimaryPart.Position + Step)
	end },
}
-- joints { upper, lower, class, inside the model }, which parts the model holds in what order, which are anchored
local Shapes = {
	{ "held to A and D", { { "AB", "WeldConstraint" }, { "CD", "WeldConstraint" }, { "BC", "Weld" } }, "BC", "A" },
	{ "held to D and A", { { "CD", "WeldConstraint" }, { "AB", "WeldConstraint" }, { "BC", "Weld" } }, "BC", "A" },
	{ "both kinds on each", { { "AB", "WeldConstraint" }, { "AB", "Weld" }, { "CD", "WeldConstraint" }, { "CD", "Weld" } }, "BC", "A" },
	{ "both kinds, C B", { { "AB", "WeldConstraint" }, { "AB", "Weld" }, { "CD", "WeldConstraint" }, { "CD", "Weld" } }, "CB", "A" },
	{ "a constraint inside", { { "BC", "WeldConstraint", true }, { "AB", "WeldConstraint", true } }, "BC", "A" },
	{ "off", { { "AB", "WeldConstraint", Off = true }, { "BC", "Weld" } }, "BC", "A" },
	{ "rigid", { { "AB", "RigidConstraint" }, { "BC", "Weld" } }, "BC", "A" },
	{ "a hinge", { { "AB", "HingeConstraint" }, { "BC", "Weld" } }, "BC", "A" },
	{ "nothing outside", { { "BC", "Weld", true } }, "BC", "" },
}
local function Number(Value)
	return string.format("%g", math.round(Value * 100) / 100 + 0)
end
local function Places(Case)
	local List = {}
	for _, Key in Keys do
		if not Case[Key] then
			continue
		end
		local At = Case[Key].CFrame
		local Offset = At.Position - Case.Origin
		local _, Y = At:ToEulerAnglesYXZ()
		table.insert(List, `{Number(Offset.X)} {Number(Offset.Z)}{if math.abs(Y) > 0.01 then " turned " .. Number(math.deg(Y)) else ""}`)
	end
	return table.concat(List, " | ")
end
-- the five properties a moved part names, in their order, as one word
local function Said(Heard)
	local List, Index = {}, 1
	while Index <= #Heard do
		local Whole = true
		for Ahead, Key in All do
			local Next = Heard[Index + Ahead - 1]
			if not Next or Next[1] ~= Heard[Index][1] or Next[2] ~= Key then
				Whole = false
				break
			end
		end
		table.insert(List, if Whole then `{Heard[Index][1]} moved` else `{Heard[Index][1]} {Heard[Index][2]}`)
		Index += if Whole then #All else 1
	end
	return if #List == 0 then "nothing" else table.concat(List, ", ")
end
local function Joined(Part)
	local Names = {}
	for _, Joint in Part:GetJoints() do
		table.insert(Names, Joint.Name)
	end
	return if #Names == 0 then "none" else table.concat(Names, " ")
end
local function Hear(Case, Object, Key)
	Object.Changed:Connect(function(Name)
		table.insert(Case.Heard, { Key, Name })
	end)
end
local Cases = {}
for ShapeIndex, Shape in Shapes do
	for MoveIndex, Move in Moves do
		local Origin = Vector3.new(MoveIndex * 40, 100, ShapeIndex * 80)
		local M, Rest = Instance.new("Model"), Instance.new("Folder")
		local Case = { Origin = Origin, Label = `{Shape[1]}: {Move[1]}`, Do = Move[2], Heard = {}, Model = M }
		for Index, Key in Keys do
			local Part = Instance.new("Part")
			Part.Name = Key
			Part.Size = Vector3.one * (if Key == "A" then 4 else 2)
			Part.Position = Origin + Vector3.zAxis * (Index - 1) * 6
			Part.CanCollide = false
			Part.Anchored = string.find(Shape[4], Key) ~= nil
			Part.Parent = Rest
			Case[Key] = Part
		end
		for Index = 1, #Shape[3] do
			Case[string.sub(Shape[3], Index, Index)].Parent = M
		end
		for Index, Spec in Shape[2] do
			local Joint = Instance.new(Spec[2])
			Joint.Name = "J" .. Index
			local Upper, Lower = Case[string.sub(Spec[1], 1, 1)], Case[string.sub(Spec[1], 2, 2)]
			if Joint:IsA("Constraint") then
				Joint.Attachment0, Joint.Attachment1 = Instance.new("Attachment"), Instance.new("Attachment")
				Joint.Attachment0.CFrame = CFrame.new(Lower.Position - Upper.Position)
				Joint.Attachment0.Parent, Joint.Attachment1.Parent = Upper, Lower
			else
				Joint.Part0, Joint.Part1 = Upper, Lower
			end
			if Joint:IsA("JointInstance") then
				Joint.C0 = CFrame.new(Lower.Position - Upper.Position)
			end
			Joint.Enabled = not Spec.Off
			Joint.Parent = if Spec[3] then M else Rest
			Case["J" .. Index] = Joint
		end
		Rest.Parent = workspace
		M.Parent = workspace
		for _, Key in { "A", "B", "C", "D", "J1", "J2", "J3", "J4" } do
			if Case[Key] then
				Hear(Case, Case[Key], Key)
			end
		end
		table.insert(Cases, Case)
	end
end
-- a part's PivotTo with something below it that is no part, or a part under that
for Index, Spec in { { "nothing", {} }, { "an attachment", { "Attachment" } }, { "a folder", { "Folder" } }, { "a model", { "Model" } }, { "a part in a folder", { "Folder", "Part" } }, { "a part in a model", { "Model", "Part" } } } do
	for WayIndex, By in { Step, Vector3.zero } do
		local Origin = Vector3.new(WayIndex * 40, 100, 2000 + Index * 80)
		local Case = { Origin = Origin, Label = `below, {Spec[1]}: PivotTo{if By == Step then "" else " as it is"}`, Heard = {} }
		local Above = Instance.new("Part")
		Above.Size, Above.Position, Above.Anchored = Vector3.one * 4, Origin, true
		Case.A = Above
		Hear(Case, Above, "A")
		local At = Above
		for _, Class in Spec[2] do
			local Below = Instance.new(Class)
			if Class == "Part" then
				Below.Size, Below.Position, Below.Anchored = Vector3.one * 2, Origin + Vector3.zAxis * 6, true
				Case.B = Below
			end
			Hear(Case, Below, if Class == "Part" then "B" else Class)
			Below.Parent = At
			At = Below
		end
		Above.Parent = workspace
		Case.Do = function()
			Above:PivotTo(Above.CFrame + By)
		end
		table.insert(Cases, Case)
	end
end
-- what a ScaleTo names, in which order: a model of parts, joints of three kinds, attachments, a mesh, a model of its own
for Index, Order in { { 1, 2, 3, 4, 5, 6 }, { 6, 5, 4, 3, 2, 1 }, { 3, 4, 1, 6, 2, 5 } } do
	local Origin = Vector3.new(Index * 60, 100, 3000)
	local M = Instance.new("Model")
	local Case = { Origin = Origin, Label = `scaled {Index}`, Heard = {}, Model = M, Do = function(Model) Model:ScaleTo(1.5) end }
	local A, B, C = Instance.new("Part"), Instance.new("Part"), Instance.new("Part")
	for At, Part in { A, B, C } do
		Part.Name = Keys[At]
		Part.Size = Vector3.one * (if At == 1 then 4 else 2)
		Part.Position = Origin + Vector3.zAxis * (At - 1) * 6
		Case[Keys[At]] = Part
	end
	A.Anchored = true
	A.PivotOffset = CFrame.new(1, 0, 0)
	local Hook = Instance.new("Attachment")
	Hook.Position = Vector3.new(0, 1, 0)
	Hook.Parent = A
	local Mesh = Instance.new("SpecialMesh")
	Mesh.Offset = Vector3.new(0, 1, 0)
	Mesh.Parent = B
	local Motor = Instance.new("Motor6D")
	Motor.Part0, Motor.Part1, Motor.C0, Motor.C1 = A, B, CFrame.new(0, 0, 3), CFrame.new(0, 0, -3)
	Motor.Parent = A
	local Held = Instance.new("WeldConstraint")
	Held.Part0, Held.Part1 = B, C
	local Inner = Instance.new("Model")
	Inner.WorldPivot = CFrame.new(Origin + Vector3.new(0, 0, 2))
	local Loose = Instance.new("Weld")
	Loose.C0 = CFrame.new(0, 2, 0)
	Loose.Parent = Inner
	for Name, Object in { Hook = Hook, Mesh = Mesh, Motor = Motor, Held = Held, Inner = Inner, Loose = Loose, A = A, B = B, C = C, M = M } do
		Hear(Case, Object, Name)
	end
	for _, At in Order do
		({ A, B, C, Held, Inner, Loose })[At].Parent = if At == 6 then Inner else M
	end
	M.Parent = workspace
	table.insert(Cases, Case)
end
for _ = 1, 5 do
	task.wait()
end
for _, Case in Cases do
	table.clear(Case.Heard)
end
for _, Case in Cases do
	Case.Do(Case.Model)
	Case.Now = Places(Case)
end
task.wait()
task.wait()
for _, Case in Cases do
	print(Case.Label, "said", Said(Case.Heard))
	local Then = Places(Case)
	local Joints = {}
	for _, Key in Keys do
		if Case[Key] and Case.J1 then
			table.insert(Joints, `{Key}: {Joined(Case[Key])}`)
		end
	end
	print(Case.Label, "stands", Case.Now, if Then == Case.Now then "" else `then {Then}`, table.concat(Joints, "; "))
end
