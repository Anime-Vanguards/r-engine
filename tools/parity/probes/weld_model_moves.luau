-- A model's own moves (PivotTo, TranslateBy, MoveTo, ScaleTo) and a part's PivotTo with parts below it: which joints to parts outside the
-- model go, which parts say Changed, where the parts stand, and what they are joined to then.
P.sync()
workspace.Gravity = 0
local Step = Vector3.new(0, 0, 4)
local All = { "CFrame", "Position", "AssemblyCenterOfMass", "Orientation", "Rotation" }
local Keys = { "A", "B", "C", "D" }
local Moves = {
	{ "PivotTo", function(M) M:PivotTo(M:GetPivot() + Step) end },
	{ "TranslateBy", function(M) M:TranslateBy(Step) end },
	{ "TranslateBy zero", function(M) M:TranslateBy(Vector3.zero) end },
	{ "MoveTo", function(M) M:MoveTo(M:GetPivot().Position + Step) end },
	{ "MoveTo as it is", function(M) M:MoveTo(M:GetPivot().Position) end },
	{ "move", function(M) (M :: any):move(M:GetPivot().Position + Step) end },
	{ "ScaleTo", function(M) M:ScaleTo(1.5) end },
	{ "SetPrimaryPartCFrame", function(M)
		M.PrimaryPart = M:FindFirstChildWhichIsA("BasePart")
		M:SetPrimaryPartCFrame(M.PrimaryPart.CFrame + Step)
	end },
}
-- joints { upper, lower, class, inside the model }, which parts the model holds in what order, which are anchored
local Shapes = {
	{ "A outside, Weld", { { "AB", "Weld" }, { "BC", "Weld" } }, "BC", "A" },
	{ "A outside, WeldConstraint", { { "AB", "WeldConstraint" }, { "BC", "Weld" } }, "BC", "A" },
	{ "A outside, Motor6D", { { "AB", "Motor6D" }, { "BC", "Weld" } }, "BC", "A" },
	{ "A outside, nothing anchored", { { "AB", "Weld" }, { "BC", "Weld" } }, "BC", "" },
	{ "A outside, switched off", { { "AB", "Weld", Off = true }, { "BC", "Weld" } }, "BC", "A" },
	{ "A outside, held by both", { { "AB", "Weld" }, { "AC", "WeldConstraint" } }, "BC", "A" },
	{ "C B A", { { "AB", "Weld" }, { "BC", "Weld" } }, "CBA", "AC" },
	{ "C B A, C first", { { "BC", "Weld" }, { "AB", "Weld" } }, "CBA", "A" },
	{ "joints inside", { { "AB", "Weld", true }, { "BC", "Weld", true } }, "ABC", "A" },
	{ "held inside", { { "AB", "WeldConstraint", true }, { "BC", "WeldConstraint", true } }, "ABC", "A" },
	{ "two assemblies", { { "AB", "Weld", true }, { "CD", "Weld", true } }, "BADC", "AC" },
	{ "touching D", { { "AB", "Weld", true } }, "AB", "AD", Touch = true },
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
local function Offset(Value)
	local _, Y = Value:ToEulerAnglesYXZ()
	return `{Number(Value.X)} {Number(Value.Z)}{if math.abs(Y) > 0.01 then " turned " .. Number(math.deg(Y)) else ""}`
end
local function Holds(Case)
	local List = {}
	for _, Key in { "J1", "J2", "J3", "J4" } do
		local Joint = Case[Key]
		if Joint and Joint:IsA("JointInstance") then
			table.insert(List, `{Offset(Joint.C0)} / {Offset(Joint.C1)}`)
		end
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
		table.insert(Names, `{Joint.ClassName} {tostring(Joint.Part0)} {tostring(Joint.Part1)}`)
	end
	table.sort(Names)
	return if #Names == 0 then "none" else table.concat(Names, ", ")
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
			if Shape.Touch and Key == "D" then
				Part.Position = Origin + Vector3.new(0, 3, 4)
			end
			Part.Anchored = string.find(Shape[4], Key) ~= nil
			Part.Parent = Rest
			Case[Key] = Part
		end
		for Index = 1, #Shape[3] do
			Case[string.sub(Shape[3], Index, Index)].Parent = M
		end
		for Index, Spec in Shape[2] do
			local Joint = Instance.new(Spec[2])
			local Upper, Lower = Case[string.sub(Spec[1], 1, 1)], Case[string.sub(Spec[1], 2, 2)]
			Joint.Part0, Joint.Part1 = Upper, Lower
			if Joint:IsA("JointInstance") then
				Joint.C0 = CFrame.new(Lower.Position - Upper.Position)
			end
			Joint.Enabled = not Spec.Off
			Joint.Parent = if Spec[3] then M else Rest
			Case["J" .. Index] = Joint
		end
		Rest.Parent = workspace
		M.Parent = workspace
		for _, Key in { "A", "B", "C", "D", "J1", "J2" } do
			if Case[Key] then
				Case[Key].Changed:Connect(function(Name)
					table.insert(Case.Heard, { Key, Name })
				end)
			end
		end
		table.insert(Cases, Case)
	end
end
-- a part's PivotTo with parts below it: joined to it, and not
for Index, Spec in { { "nothing joined", {} }, { "B joined", { "AB" } }, { "all joined", { "AB", "BC" } }, { "C joined to B", { "BC" } } } do
	for WayIndex, Key in { "A", "B", "C" } do
		local Origin = Vector3.new(WayIndex * 40, 100, 2000 + Index * 80)
		local Case = { Origin = Origin, Label = `parts below, {Spec[1]}: {Key}:PivotTo`, Heard = {} }
		local Above = Instance.new("Folder")
		for PartIndex, Name in { "A", "B", "C" } do
			local Part = Instance.new("Part")
			Part.Name = Name
			Part.Size = Vector3.one * (if Name == "A" then 4 else 2)
			Part.Position = Origin + Vector3.zAxis * (PartIndex - 1) * 6
			Part.Parent = Above
			Case[Name] = Part
		end
		Case.B.Parent = Case.A
		Case.C.Parent = Case.B
		for JointIndex, Pair in Spec[2] do
			local Joint = Instance.new("Weld")
			Joint.Part0, Joint.Part1 = Case[string.sub(Pair, 1, 1)], Case[string.sub(Pair, 2, 2)]
			Joint.C0 = CFrame.new(0, 0, 6)
			Joint.Parent = Above
			Case["J" .. JointIndex] = Joint
		end
		Above.Parent = workspace
		for _, Name in { "A", "B", "C" } do
			Case[Name].Changed:Connect(function(Property)
				table.insert(Case.Heard, { Name, Property })
			end)
		end
		Case.Do = function()
			Case[Key]:PivotTo(Case[Key].CFrame + Step)
		end
		table.insert(Cases, Case)
	end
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
	print(Case.Label, "stands", Case.Now, if Then == Case.Now then "" else `then {Then}`, "joints", Holds(Case))
	local Joints = {}
	for _, Key in Keys do
		if Case[Key] then
			table.insert(Joints, `{Key}: {Joined(Case[Key])}`)
		end
	end
	print(Case.Label, "joined", table.concat(Joints, "; "))
end
