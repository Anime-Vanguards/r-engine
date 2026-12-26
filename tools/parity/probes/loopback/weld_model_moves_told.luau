-- parity: loopback
-- What a client is told when its server moves a model that joints hold to a part outside it, with a model in it (weld_model_moves.luau
-- and weld_model_moves_after.luau say what the server's own side does): what the parts, the joints and the models of its copy say, where
-- they stand, whether the joints hold, and which pivots are the models' own.
local Step = Vector3.new(0, 0, 4)
local All = { "CFrame", "Position", "AssemblyCenterOfMass", "Orientation", "Rotation" }
local Keys = { "A", "B", "C", "J1", "J2", "M", "Inner" }
-- (those that switch WeldConstraints off come last: Model:move switches every one of them on again)
local Ways = {
	{ "PivotTo", function(M) M:PivotTo(M:GetPivot() + Step) end },
	{ "PivotTo as it is", function(M) M:PivotTo(M:GetPivot()) end },
	{ "TranslateBy", function(M) M:TranslateBy(Step) end },
	{ "ScaleTo", function(M) M:ScaleTo(1.5) end },
	{ "ScaleTo as it is", function(M) M:ScaleTo(1) end },
	{ "SetPrimaryPartCFrame", function(M)
		M.PrimaryPart = M.B
		M:SetPrimaryPartCFrame(M.B.CFrame + Step)
	end },
	{ "WorldPivot", function(M) M.WorldPivot += Step end },
	{ "WorldPivot as it is", function(M) M.WorldPivot = M.WorldPivot end },
	{ "move", function(M) M:move(M:GetPivot().Position + Step) end },
	{ "MoveTo as it is", function(M) M:MoveTo(M:GetPivot().Position) end },
	{ "MoveTo", function(M) M:MoveTo(M:GetPivot().Position + Step) end },
}
-- the joint to the part outside (between A and B), the one inside (between B and C), whether the model's parts are anchored too
local Kinds = {
	{ "Weld", "Weld", "Weld", false },
	{ "WeldConstraint", "WeldConstraint", "Weld", false },
	{ "WeldConstraint, anchored", "WeldConstraint", "WeldConstraint", true },
	{ "Weld, anchored", "Weld", "WeldConstraint", true },
}
local function Name(Kind, Way)
	return `{Kind}_{Way}`
end
local function Number(Value)
	return string.format("%g", math.round(Value * 100) / 100 + 0)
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
local function Stands(Case)
	local List = {}
	for _, Key in { "A", "B", "C" } do
		table.insert(List, Number(Case[Key].Position.Z - Case.Origin.Z))
	end
	for _, Key in { "J1", "J2" } do
		table.insert(List, `{Key} {tostring(Case[Key].Enabled)} {tostring(Case[Key].Active)} {if Case[Key].Parent then "in" else "out"}`)
	end
	for _, Key in { "M", "Inner" } do
		table.insert(List, `{Key} {Number(Case[Key].WorldPivot.Position.Z - Case.Origin.Z)}`)
	end
	return table.concat(List, " | ")
end
--- server
workspace.Gravity = 0
local Cases = {}
for KindIndex, Kind in Kinds do
	for WayIndex, Way in Ways do
		local Origin = Vector3.new(WayIndex * 60, 60, KindIndex * 80)
		local Folder, M, Inner = Instance.new("Folder"), Instance.new("Model"), Instance.new("Model")
		Folder.Name, M.Name, Inner.Name = Name(KindIndex, WayIndex), "M", "Inner"
		Folder:SetAttribute("Origin", Origin)
		Inner.Parent = M
		local Parts = {}
		for Index, Key in { "A", "B", "C" } do
			local Part = Instance.new("Part")
			Part.Name = Key
			Part.Size = Vector3.one * (if Key == "A" then 4 else 2)
			Part.Position = Origin + Vector3.zAxis * (Index - 1) * 6
			Part.Anchored = Key == "A" or Kind[4]
			Part.Parent = if Key == "A" then Folder elseif Key == "B" then M else Inner
			Parts[Key] = Part
		end
		for Index, Pair in { { "A", "B" }, { "B", "C" } } do
			local Joint = Instance.new(Kind[Index + 1])
			Joint.Name = "J" .. Index
			Joint.Part0, Joint.Part1 = Parts[Pair[1]], Parts[Pair[2]]
			if Joint:IsA("JointInstance") then
				Joint.C0 = CFrame.new(0, 0, 6)
			end
			Joint.Parent = if Index == 1 then Folder else M
		end
		M.Parent = Folder
		Folder.Parent = workspace
		table.insert(Cases, { Model = M, Way = Way, At = WayIndex })
	end
end
local Loose = Instance.new("Part")
Loose.Anchored, Loose.Position, Loose.Parent = true, Vector3.new(-100, 60, 0), workspace
P.meet("made")
P.meet("listening")
for WayIndex in Ways do
	for _, Case in Cases do
		if Case.At == WayIndex then
			Case.Way[2](Case.Model)
		end
	end
end
P.meet("done")
P.meet("read")
Loose.Position += Step
P.meet("again")
P.meet("over")
--- client
P.meet("made")
local Cases = {}
for KindIndex, Kind in Kinds do
	for WayIndex, Way in Ways do
		local Folder = workspace:WaitForChild(Name(KindIndex, WayIndex), 30)
		local M = Folder:WaitForChild("M", 30)
		local Inner = M:WaitForChild("Inner", 30)
		local Case: any = { Origin = Folder:GetAttribute("Origin"), Label = `{Kind[1]}: {Way[1]}`, M = M, Inner = Inner, Heard = {} }
		Case.A, Case.B, Case.C = Folder:WaitForChild("A", 30), M:WaitForChild("B", 30), Inner:WaitForChild("C", 30)
		Case.J1, Case.J2 = Folder:WaitForChild("J1", 30), M:WaitForChild("J2", 30)
		for _, Key in Keys do
			Case[Key].Changed:Connect(function(Property)
				table.insert(Case.Heard, { Key, Property })
			end)
		end
		table.insert(Cases, Case)
	end
end
for _ = 1, 10 do
	task.wait()
end
for _, Case in Cases do
	table.clear(Case.Heard)
end
P.meet("listening")
P.meet("done")
for _ = 1, 60 do
	task.wait()
end
for _, Case in Cases do
	print(Case.Label, "said", Said(Case.Heard))
	print(Case.Label, "stands", Stands(Case))
	table.clear(Case.Heard)
end
P.meet("read")
P.meet("again")
for _ = 1, 30 do
	task.wait()
end
for _, Case in Cases do
	print(Case.Label, "after another part's Position, said", Said(Case.Heard), "|", Stands(Case))
end
-- (a part more in the inner model: a pivot that is its own stays)
for _, Case in Cases do
	local Part = Instance.new("Part")
	Part.Anchored, Part.Position = true, Case.Origin + Vector3.zAxis * 40
	Part.Parent = Case.Inner
	print(Case.Label, "with one part more", Number(Case.M.WorldPivot.Position.Z - Case.Origin.Z), Number(Case.Inner.WorldPivot.Position.Z - Case.Origin.Z))
end
P.meet("over")
