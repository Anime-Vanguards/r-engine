-- What switches the WeldConstraints that Model:MoveTo switched off on again: a call or write on other parts, which ones and in what
-- order; what Model:move joins and says; and which pivots a model's own moves store and say, its own and those of the models in it.
P.sync()
workspace.Gravity = 0
local Step = Vector3.new(0, 0, 4)
local Row = 0
local function Place()
	Row += 1
	return Vector3.new((Row % 40) * 60, 100, (Row // 40) * 80)
end
local function Block(Name, Size, At, Parent)
	local Part = Instance.new("Part")
	Part.Name, Part.Size, Part.Position, Part.Anchored = Name, Vector3.one * Size, At, true
	Part.Parent = Parent
	return Part
end
local function Constraint(Name, From, To, Parent)
	local Joint = Instance.new("WeldConstraint")
	Joint.Name, Joint.Part0, Joint.Part1 = Name, From, To
	Joint.Parent = Parent
	return Joint
end
local function Hear(List, Object, Name, Only)
	Object.Changed:Connect(function(Property)
		if not Only or Only[Property] then
			table.insert(List, if Object:IsA("WeldConstraint") then `{Name} {Property} {tostring((Object :: any)[Property])}` else `{Name} {Property}`)
		end
	end)
end
local function Moved(Folder, Name)
	local At = Place()
	local M = Instance.new("Model")
	local Outer, Held = Block(`Outer{Name}`, 2, At, Folder), Block(`Held{Name}`, 2, At + Vector3.zAxis * 6, M)
	Block(`Other{Name}`, 2, At + Vector3.zAxis * 12, M)
	local Joint = Constraint(`J{Name}`, Outer, Held, Folder)
	M.Parent = Folder
	return { Model = M, Outer = Outer, Held = Held, Joint = Joint, At = At }
end
local function MoveTo(Case)
	Case.Model:MoveTo(Case.Model:GetPivot().Position + Step)
end
-- acts on parts apart: { its name, function(loose part, model of two parts joined by a WeldConstraint, that joint, the moved model) }
local Acts = {
	{ "nothing", function() end },
	{ "a loose part's Position", function(Loose) Loose.Position += Step end },
	{ "a loose part's Position as it is", function(Loose) Loose.Position = Loose.Position end },
	{ "a loose part's Orientation", function(Loose) Loose.Orientation = Vector3.new(0, 90, 0) end },
	{ "a loose part's Rotation", function(Loose) Loose.Rotation = Vector3.new(0, 90, 0) end },
	{ "a loose part's CFrame", function(Loose) Loose.CFrame += Step end },
	{ "a loose part's Size", function(Loose) Loose.Size *= 2 end },
	{ "a loose part's PivotTo", function(Loose) Loose:PivotTo(Loose.CFrame + Step) end },
	{ "a loose part's Anchored", function(Loose) Loose.Anchored = false end },
	{ "a loose part's Parent", function(Loose) Loose.Parent = nil end },
	{ "a loose part's MakeJoints", function(Loose) Loose:MakeJoints() end },
	{ "a loose part's BreakJoints", function(Loose) Loose:BreakJoints() end },
	{ "a loose part's Clone", function(Loose) Loose:Clone().Parent = Loose.Parent end },
	{ "a loose part's Position out of the world", function(Loose)
		Loose.Parent = nil
		Loose.Position += Step
	end },
	{ "a new part's Position", function() Instance.new("Part").Position = Step end },
	{ "a held part's Position", function(_, Pair) Pair.First.Position += Step end },
	{ "a held part's CFrame", function(_, Pair) Pair.First.CFrame += Step end },
	{ "a held part's Size", function(_, Pair) Pair.First.Size *= 2 end },
	{ "a model's PivotTo", function(_, Pair) Pair:PivotTo(Pair:GetPivot() + Step) end },
	{ "a model's TranslateBy", function(_, Pair) Pair:TranslateBy(Step) end },
	{ "a model's MoveTo", function(_, Pair) Pair:MoveTo(Pair:GetPivot().Position + Step) end },
	{ "a model's move", function(_, Pair) Pair:move(Pair:GetPivot().Position + Step) end },
	{ "a model's ScaleTo", function(_, Pair) Pair:ScaleTo(2) end },
	{ "a model's MakeJoints", function(_, Pair) Pair:MakeJoints() end },
	{ "a model's BreakJoints", function(_, Pair) Pair:BreakJoints() end },
	{ "an empty model's MakeJoints", function() Instance.new("Model"):MakeJoints() end },
	{ "an empty model's move", function(_, Pair)
		local Empty = Instance.new("Model")
		Empty.Parent = Pair;
		(Empty :: any):move(Step)
	end },
	{ "JoinToOutsiders", function(Loose) workspace:JoinToOutsiders({ Loose }, Enum.JointCreationMode.All) end },
	{ "JoinToOutsiders of nothing", function() workspace:JoinToOutsiders({}, Enum.JointCreationMode.All) end },
	{ "JoinToOutsiders by None", function(Loose) workspace:JoinToOutsiders({ Loose }, Enum.JointCreationMode.None) end },
	{ "UnjoinFromOutsiders", function(Loose) workspace:UnjoinFromOutsiders({ Loose }) end },
	{ "UnjoinFromOutsiders of the model", function(_, _, _, Case) workspace:UnjoinFromOutsiders({ Case.Model }) end },
	{ "BulkMoveTo", function(Loose) workspace:BulkMoveTo({ Loose }, { Loose.CFrame + Step }) end },
	{ "another constraint switched off and on", function(_, _, Link)
		Link.Enabled = false
		Link.Enabled = true
	end },
	{ "a new constraint", function(Loose, Pair) Constraint("New", Loose, Pair.First, Loose) end },
	{ "a new Weld", function(Loose, Pair)
		local Weld = Instance.new("Weld")
		Weld.Part0, Weld.Part1 = Loose, Pair.First
		Weld.Parent = Loose
	end },
}
for _, Act in Acts do
	for _, Late in { false, true } do
		local Folder = Instance.new("Folder")
		local Case = Moved(Folder, "")
		local At = Place()
		local Loose, Pair = Block("Loose", 2, At, Folder), Instance.new("Model")
		local First, Second = Block("First", 2, At + Vector3.zAxis * 20, Pair), Block("Second", 2, At + Vector3.zAxis * 30, Pair)
		local Link = Constraint("Link", First, Second, Pair)
		Pair.Parent, Folder.Parent = Folder, workspace
		task.wait()
		task.wait()
		local Heard = {}
		Hear(Heard, Case.Joint, "J")
		MoveTo(Case)
		if Late then
			task.wait()
			task.wait()
		end
		Act[2](Loose, Pair, Link, Case)
		local Now = tostring(Case.Joint.Enabled)
		task.wait()
		print(Act[1], if Late then "later:" else "at once:", Now, tostring(Case.Joint.Enabled), "heard", table.concat(Heard, ", "))
		Folder:Destroy()
	end
end

-- which constraints, in what order: three models moved second, first, third, then a loose part's Position
local Between = {
	{ "as they are", function() end },
	{ "the second out of the world", function(Cases) Cases[2].Joint.Parent = nil end },
	{ "the second's part out of the world", function(Cases) Cases[2].Outer.Parent = nil end },
	{ "the second to another part", function(Cases) Cases[2].Joint.Part0 = Cases[1].Outer end },
	{ "the second to no part", function(Cases) Cases[2].Joint.Part0 = nil end },
	{ "the second switched off", function(Cases) Cases[2].Joint.Enabled = false end },
	{ "the second switched on", function(Cases) Cases[2].Joint.Enabled = true end },
	{ "the second switched on and off", function(Cases)
		Cases[2].Joint.Enabled = true
		Cases[2].Joint.Enabled = false
	end },
	{ "the second moved again", function(Cases) MoveTo(Cases[2]) end },
	{ "the second unjoined", function(Cases) Cases[2].Held:BreakJoints() end },
	{ "the outer part moved", function(Cases) Cases[2].Outer.CFrame += Step end },
}
for _, Way in Between do
	local Folder = Instance.new("Folder")
	local Cases = {}
	for Index = 1, 3 do
		Cases[Index] = Moved(Folder, Index)
	end
	local Loose = Block("Loose", 2, Place(), Folder)
	Folder.Parent = workspace
	task.wait()
	task.wait()
	local Heard = {}
	for Index, Case in Cases do
		Hear(Heard, Case.Joint, `J{Index}`)
	end
	MoveTo(Cases[2])
	MoveTo(Cases[1])
	MoveTo(Cases[3])
	Way[2](Cases)
	Loose.Position += Step
	local Now = {}
	for Index, Case in Cases do
		Now[Index] = `{tostring(Case.Joint.Enabled)} {tostring(Case.Joint.Active)}`
	end
	Cases[2].Outer.CFrame += Vector3.xAxis * 3
	local Offset = Cases[2].Held.Position - Cases[2].At
	Loose.Position += Step
	task.wait()
	print(Way[1] .. ":", table.concat(Now, ", "), "held at", string.format("%g %g %g", Offset.X, Offset.Y, Offset.Z), "heard", table.concat(Heard, ", "))
	Folder:Destroy()
end

-- what move joins: a model of two parts that ends against an outer part it was joined to in some way
local function Joints(Under)
	local List = {}
	for _, Each in Under:GetDescendants() do
		if Each:IsA("JointInstance") or Each:IsA("WeldConstraint") then
			table.insert(List, `{Each.ClassName} {Each.Name} in {Each.Parent.Name} {tostring(Each.Part0)} {tostring(Each.Part1)}`)
		end
	end
	return if #List == 0 then "none" else table.concat(List, "; ")
end
local Values = { CFrame = true, Parent = true, Enabled = true }
for _, Held in { "nothing", "WeldConstraint", "Weld", "WeldConstraint switched off", "WeldConstraint between others" } do
	for _, Anchored in { true, false } do
		local At = Place()
		local Folder, M = Instance.new("Folder"), Instance.new("Model")
		local Wall, Floor = Block("Wall", 4, At, Folder), Block("Floor", 4, At + Vector3.new(0, -3, 6), Folder)
		local Low, High = Block("Low", 2, At + Vector3.zAxis * 15, M), Block("High", 2, At + Vector3.new(0, 2, 15), M)
		Low.Anchored, High.Anchored = Anchored, Anchored
		M.PrimaryPart = Low
		local Class = string.split(Held, " ")[1]
		local Joint = nil
		if Class ~= "nothing" then
			Joint = Instance.new(Class) :: any
			Joint.Name = "J"
			Joint.Part0, Joint.Part1 = Wall, if Held == "WeldConstraint between others" then High else Low
			if Class == "Weld" then
				Joint.C0 = CFrame.new(0, 0, 15)
			end
			Joint.Enabled = Held ~= "WeldConstraint switched off"
			Joint.Parent = Folder
		end
		M.Parent, Folder.Parent = Folder, workspace
		task.wait()
		task.wait()
		local Heard = {}
		for Name, Object in { Low = Low, High = High, J = Joint } :: any do
			Hear(Heard, Object, Name, Values)
		end
		M.DescendantAdded:Connect(function(New)
			table.insert(Heard, `new {New.ClassName} {tostring((New :: any).Part1)}`)
		end);
		(M :: any):move(At + Vector3.zAxis * 3)
		local Offset = Low.Position - At
		task.wait()
		print(`move, held by {Held}, {if Anchored then "anchored" else "free"}:`, string.format("%.2f %.2f %.2f", Offset.X, Offset.Y, Offset.Z), Joints(Folder), "heard", table.concat(Heard, ", "))
		Folder:Destroy()
	end
end

-- the pivots a move stores and says: a model with or without a pivot of its own and a PrimaryPart, a model in it with or without one
local Ways = {
	{ "PivotTo", function(M) M:PivotTo(M:GetPivot() + Step) end },
	{ "PivotTo as it is", function(M) M:PivotTo(M:GetPivot()) end },
	{ "TranslateBy", function(M) M:TranslateBy(Step) end },
	{ "MoveTo", function(M) M:MoveTo(M:GetPivot().Position + Step) end },
	{ "ScaleTo", function(M) M:ScaleTo(1.5) end },
	{ "ScaleTo as it is", function(M) M:ScaleTo(1) end },
	{ "SetPrimaryPartCFrame", function(M) M:SetPrimaryPartCFrame(M.PrimaryPart.CFrame + Step) end, true },
	{ "SetPrimaryPartCFrame as it is", function(M) M:SetPrimaryPartCFrame(M.PrimaryPart.CFrame) end, true },
	{ "WorldPivot", function(M) M.WorldPivot += Step end },
	{ "WorldPivot as it is", function(M) M.WorldPivot = M.WorldPivot end },
	{ "WorldPivot of the inner one as it is", function(_, Inner) Inner.WorldPivot = Inner.WorldPivot end },
}
for _, Way in Ways do
	for _, Primary in { false, true } do
		if Way[3] and not Primary then
			continue
		end
		for _, Own in { false, true } do
			for _, Within in { false, true } do
				local At = Place()
				local Folder, M, Inner = Instance.new("Folder"), Instance.new("Model"), Instance.new("Model")
				local First = Block("First", 2, At + Vector3.zAxis * 6, M)
				Inner.Parent = M
				Block("Part", 2, At + Vector3.zAxis * 12, Inner)
				if Primary then
					M.PrimaryPart = First
				end
				if Own then
					M.WorldPivot = CFrame.new(At + Vector3.zAxis * 2)
				end
				if Within then
					Inner.WorldPivot = CFrame.new(At + Vector3.zAxis * 9)
				end
				M.Parent, Folder.Parent = Folder, workspace
				task.wait()
				local Heard = {}
				Hear(Heard, M, "model")
				Hear(Heard, Inner, "inner")
				Hear(Heard, First, "part", Values)
				Way[2](M, Inner)
				local function Z(Model)
					return string.format("%g", math.round((Model.WorldPivot.Position.Z - At.Z) * 100) / 100)
				end
				local After = `{Z(M)} {Z(Inner)}`
				Block("New", 2, At + Vector3.zAxis * 30, Inner)
				local Grown = `{Z(M)} {Z(Inner)}`
				task.wait()
				print(`{Way[1]}, {if Primary then "a PrimaryPart" else "no PrimaryPart"}, {if Own then "own pivot" else "no pivot"}, inner {if Within then "own pivot" else "no pivot"}:`, After, "with one part more", Grown, "heard", if #Heard == 0 then "nothing" else table.concat(Heard, ", "))
				Folder:Destroy()
			end
		end
	end
end
