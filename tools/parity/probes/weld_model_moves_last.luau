-- The last of a model's own moves (weld_model_moves.luau, weld_model_moves_after.luau): the pivots they store to the bit, with turned
-- parts and a PivotOffset; and the WeldConstraints that MoveTo switched off where the model or the part that a call is made on is in
-- another world or in none, or where the constraint is cloned or changed meanwhile.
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
local function Bits(Value)
	local List = {}
	for _, Each in { Value:GetComponents() } do
		table.insert(List, string.format("%.9g", Each))
	end
	return table.concat(List, " ")
end
local Turned = CFrame.new(3.137, 101.7, 0.913) * CFrame.Angles(0.7, 1.3, 0.37)
local Target = CFrame.new(-7.31, 63.17, 22.9) * CFrame.Angles(-1.1, 0.4, 2.2)
local Ways = {
	{ "PivotTo", function(M) M:PivotTo(Target) end },
	{ "PivotTo twice", function(M)
		M:PivotTo(Target)
		M:PivotTo(Turned)
	end },
	{ "SetPrimaryPartCFrame", function(M) M:SetPrimaryPartCFrame(Target) end, true },
	{ "MoveTo", function(M) M:MoveTo(Vector3.new(-7.31, 263.17, 22.9)) end },
	{ "ScaleTo", function(M) M:ScaleTo(1.7) end },
	{ "TranslateBy", function(M) M:TranslateBy(Vector3.new(0.123, -0.456, 0.789)) end },
	{ "a part above it", function(_, Above) Above:PivotTo(Target) end },
}
for _, Way in Ways do
	for _, Primary in { "no PrimaryPart", "a PrimaryPart", "a PrimaryPart with an offset" } do
		if Way[3] and Primary == "no PrimaryPart" then
			continue
		end
		for _, Within in { "never set", "set" } do
			local Above, M, Inner = Instance.new("Part"), Instance.new("Model"), Instance.new("Model")
			Above.CFrame, Above.PivotOffset, Above.Anchored = Turned * CFrame.new(9, 0, 0), CFrame.new(0.3, 0.1, -0.7) * CFrame.Angles(0.2, 0, 0), true
			local First = Block("First", 2, Vector3.zero, M)
			First.CFrame = Turned
			local Part = Block("Part", 3, Vector3.zero, Inner)
			Part.CFrame = Turned * CFrame.new(1.3, 4.1, -5.7) * CFrame.Angles(0.31, -0.7, 1.9)
			if Primary ~= "no PrimaryPart" then
				M.PrimaryPart = First
			end
			if Primary == "a PrimaryPart with an offset" then
				First.PivotOffset = CFrame.new(0.7, -0.3, 1.1) * CFrame.Angles(0, 0.9, 0.1)
			end
			if Within == "set" then
				Inner.WorldPivot = Turned * CFrame.new(-2.1, 0.7, 1.9) * CFrame.Angles(1.7, 0.2, -0.4)
			end
			Inner.Parent = M
			M.Parent = Above
			Above.Parent = workspace
			Way[2](M, Above)
			local Label = `{Way[1]}, {Primary}, inner {Within}:`
			print(Label, "model", Bits(M.WorldPivot))
			print(Label, "inner", Bits(Inner.WorldPivot))
			print(Label, "parts", Bits(First.CFrame), "|", Bits(Part.CFrame))
			Above:Destroy()
		end
	end
end

-- a model held by a constraint, in the Workspace or a WorldModel or out of both
local function Moved(Parent, Class)
	local At = Place()
	local Folder, M = Instance.new("Folder"), Instance.new("Model")
	local Outer, Held = Block("Outer", 2, At, Folder), Block("Held", 2, At + Vector3.zAxis * 6, M)
	Block("Other", 2, At + Vector3.zAxis * 12, M)
	local Joint = Instance.new(Class or "WeldConstraint") :: any
	Joint.Name, Joint.Part0, Joint.Part1 = "J", Outer, Held
	if Class then
		Joint.C0 = CFrame.new(0, 0, 6)
	end
	Joint.Parent = Folder
	M.Parent = Folder
	Folder.Parent = Parent
	return { Folder = Folder, Model = M, Outer = Outer, Held = Held, Joint = Joint, At = At }
end
local function MoveTo(Case)
	Case.Model:MoveTo(Case.Model:GetPivot().Position + Step)
end
local World = Instance.new("WorldModel")
World.Parent = workspace
local Storage = game:GetService("ReplicatedStorage")
for _, Where in { { "in the Workspace", workspace }, { "in a WorldModel", World }, { "in ReplicatedStorage", Storage } } do
	for _, Class in { "WeldConstraint", "Weld" } do
		for _, Method in { "MoveTo", "move" } do
			local Case = Moved(Where[2], if Class == "Weld" then Class else nil)
			task.wait()
			local Heard = {}
			Case.Joint.Changed:Connect(function(Property)
				table.insert(Heard, Property)
			end);
			(Case.Model :: any)[Method](Case.Model, Case.Model:GetPivot().Position + Step)
			local Now = `{tostring(Case.Joint.Enabled)} {tostring(Case.Joint.Parent)} {string.format("%.2f", Case.Held.Position.Z - Case.At.Z)}`
			task.wait()
			print(`{Method} {Where[1]}, {Class}:`, Now, "heard", if #Heard == 0 then "nothing" else table.concat(Heard, ", "))
			Case.Folder:Destroy()
		end
	end
end

-- calls on parts of other worlds, and what is done to the constraint before a part's Position is written
local Acts = {
	{ "a WorldModel part's Position", function() Block("Within", 2, Place(), World).Position += Step end },
	{ "a WorldModel part's MakeJoints", function() Block("Within", 2, Place(), World):MakeJoints() end },
	{ "a stored part's Position", function() Block("Stored", 2, Place(), Storage).Position += Step end },
	{ "a stored part's MakeJoints", function() Block("Stored", 2, Place(), Storage):MakeJoints() end },
	{ "a stored model's MakeJoints", function()
		local M = Instance.new("Model")
		Block("Stored", 2, Place(), M)
		M.Parent = Storage
		M:MakeJoints()
	end },
	{ "a folder's part's Position", function(Case) Block("New", 2, Place(), Case.Folder).Position += Step end },
	{ "a clone of the constraint", function(Case)
		local Copy = Case.Joint:Clone()
		Copy.Parent = Case.Folder
		Case.Copy = Copy
	end, true },
	{ "a clone of all of it", function(Case)
		local Copy = Case.Folder:Clone()
		Copy.Parent = workspace
		Case.Copy = Copy.J
	end, true },
	{ "Part0 taken and given back", function(Case)
		Case.Joint.Part0 = nil
		Case.Joint.Part0 = Case.Outer
	end, true },
	{ "Part0 taken, a Position, Part0 given back", function(Case)
		Case.Joint.Part0 = nil
		Block("New", 2, Place(), Case.Folder).Position += Step
		Case.Joint.Part0 = Case.Outer
	end, true },
	{ "stored", function(Case) Case.Folder.Parent = Storage end, true },
	{ "the constraint destroyed", function(Case) Case.Joint:Destroy() end, true },
	{ "the held part destroyed", function(Case) Case.Held:Destroy() end, true },
}
for _, Act in Acts do
	local Case: any = Moved(workspace)
	local Loose = Block("Loose", 2, Place(), workspace)
	task.wait()
	local Heard = {}
	Case.Joint.Changed:Connect(function(Property)
		table.insert(Heard, `{Property} {tostring(Case.Joint[Property])}`)
	end)
	MoveTo(Case)
	Act[2](Case)
	if Act[3] then
		Loose.Position += Step
	end
	local Now = tostring(Case.Joint.Enabled)
	task.wait()
	print(`{Act[1]}:`, Now, if Case.Copy then `the copy {tostring(Case.Copy.Enabled)}` else "", "heard", table.concat(Heard, ", "))
	Case.Folder:Destroy()
	Loose:Destroy()
end

-- a part with a constraint of its own, written while another's waits, before and after it was moved
local Case = Moved(workspace)
local At = Place()
local First, Second = Block("First", 2, At, Case.Folder), Block("Second", 2, At + Vector3.zAxis * 6, Case.Folder)
local Link = Instance.new("WeldConstraint")
Link.Part0, Link.Part1 = First, Second
Link.Parent = Case.Folder
task.wait()
local Heard = {}
for Name, Joint in { J = Case.Joint, Link = Link } do
	Joint.Changed:Connect(function(Property)
		table.insert(Heard, `{Name} {Property}`)
	end)
end
MoveTo(Case)
First.Position += Step
task.wait()
print("a part of another constraint:", table.concat(Heard, ", "))
Case.Folder:Destroy()
