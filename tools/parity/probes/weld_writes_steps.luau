-- weld_writes.luau to the float: where the parts of a turned assembly stand after one of them is written, and the C0 and C1 its joints hold.
P.sync()
workspace.Gravity = 0
local Start = CFrame.new(1.234567, 100.7654, -3.21) * CFrame.Angles(0.3, 0.5, 0.7)
local C0, C1 = CFrame.new(0.37, 1.91, -2.3) * CFrame.Angles(-1.1, 0.2, 0.4), CFrame.new(-0.6, 0.45, 0.8) * CFrame.Angles(0.9, -0.3, 0.1)
local Transform = CFrame.new(0.05, -0.11, 0.07) * CFrame.Angles(0.25, 0.1, -0.35)
local Target = CFrame.new(-7.654321, 93.21, 5.4321) * CFrame.Angles(-0.8, 1.3, 0.2)
-- { class, whether Part0 is the upper part, which part is anchored }
local Kinds = {
	{ "Weld", true, "A" },
	{ "Weld", false, "A" },
	{ "Motor6D", true, "A" },
	{ "Motor6D", false, "A" },
	{ "WeldConstraint", true, "A" },
	{ "WeldConstraint", false, "A" },
	{ "Weld", true, "C" },
	{ "Motor6D", true, "C" },
	{ "Weld", true, "" },
}
local Ways = { { "as made", function() end } }
for _, Key in { "A", "B", "C" } do
	table.insert(Ways, { Key .. ".Position", function(Case) Case[Key].Position = Target.Position end })
	table.insert(Ways, { Key .. ".Orientation", function(Case) Case[Key].Orientation = Vector3.new(12.3, -45.6, 78.9) end })
	table.insert(Ways, { Key .. ".CFrame", function(Case) Case[Key].CFrame = Target end })
	table.insert(Ways, { Key .. ":PivotTo", function(Case) Case[Key]:PivotTo(Target) end })
end
table.insert(Ways, { "bulk A", function(Case) workspace:BulkMoveTo({ Case.A }, { Target }) end })
table.insert(Ways, { "bulk C", function(Case) workspace:BulkMoveTo({ Case.C }, { Target }) end })
table.insert(Ways, { "model:PivotTo", function(Case) Case.Model:PivotTo(Target) end })
table.insert(Ways, { "model:TranslateBy", function(Case) Case.Model:TranslateBy(Vector3.new(0.1, 0.2, 0.3)) end })
table.insert(Ways, { "model:MoveTo", function(Case) Case.Model:MoveTo(Vector3.new(0.1, 300.2, 0.3)) end })
table.insert(Ways, { "B.Position there and back", function(Case)
	local At = Case.B.Position
	Case.B.Position = Target.Position
	Case.B.Position = At
end })
table.insert(Ways, { "B.CFrame there and back", function(Case)
	local At = Case.B.CFrame
	Case.B.CFrame = Target
	Case.B.CFrame = At
end })
local function Line(At)
	local Parts = { At:GetComponents() }
	for Index, Value in Parts do
		Parts[Index] = P.f32(Value)
	end
	return table.concat(Parts, " ")
end
local Cases = {}
for KindIndex, Kind in Kinds do
	for WayIndex, Way in Ways do
		local M = Instance.new("Model")
		local Case = { Model = M, Way = Way, Label = `{Kind[1]}{if Kind[2] then "" else " from below"}, {if Kind[3] == "" then "none" else Kind[3]} anchored: {Way[1]}` }
		local At = Start + Vector3.new(WayIndex * 40, 0, KindIndex * 40)
		for _, Key in { "A", "B", "C" } do
			local Part = Instance.new("Part")
			Part.Name = Key
			Part.CanCollide = false
			Part.Size = Vector3.one * (if Key == "A" then 4 else 2)
			Part.CFrame = At
			Part.Anchored = Key == Kind[3]
			Part.Parent = M
			Case[Key] = Part
			At *= CFrame.new(0.7, 2.9, 1.3) * CFrame.Angles(0.2, -0.6, 0.9)
		end
		for Index, Pair in { { "A", "B" }, { "B", "C" } } do
			local Joint = Instance.new(Kind[1])
			Joint.Name = "J" .. Index
			Joint.Part0, Joint.Part1 = Case[Pair[if Kind[2] then 1 else 2]], Case[Pair[if Kind[2] then 2 else 1]]
			if Joint:IsA("JointInstance") then
				Joint.C0, Joint.C1 = C0, C1
			end
			if Joint:IsA("Motor6D") then
				Joint.Transform = Transform
			end
			Joint.Parent = M
			Case["J" .. Index] = Joint
		end
		M.PrimaryPart = Case.A
		M.Parent = workspace
		table.insert(Cases, Case)
	end
end
for _ = 1, 3 do
	task.wait()
end
local function Tell(Case, When)
	for _, Key in { "A", "B", "C" } do
		print(Case.Label, When, Key, Line(Case[Key].CFrame))
	end
	if Case.J1:IsA("JointInstance") then
		print(Case.Label, When, "J1.C0", Line(Case.J1.C0), "J1.C1", Line(Case.J1.C1))
		print(Case.Label, When, "J2.C0", Line(Case.J2.C0), "J2.C1", Line(Case.J2.C1))
	end
end
for _, Case in Cases do
	Case.Way[2](Case)
	Tell(Case, "now")
end
