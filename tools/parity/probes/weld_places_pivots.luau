-- After weld_places_models.luau: whether Model:PivotTo reads the place of its PrimaryPart. A and B are joined just now and the model is
-- pivoted, then the joint goes with nothing else reading either part. The joint holds B 3 studs from A; B stood 13 off before it. The
-- target is worked out before the joint is made ("fixed"), or from GetPivot after it, which reads the PrimaryPart itself ("read").
P.sync()
workspace.Gravity = 0
local At = 0
local function Made(Name, Size, Z, Parent)
	local Part = Instance.new("Part")
	Part.Name, Part.CanCollide, Part.Size, Part.Position, Part.Parent = Name, false, Vector3.one * Size, Vector3.new(At, 50, Z), Parent
	return Part
end
local function Weld(X, Y)
	local Joint = Instance.new("Weld")
	Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = X, Y, CFrame.new(0, 0, 3), X
	return Joint
end
local function Text(...)
	local Places = {}
	for _, Part in { ... } do
		table.insert(Places, string.format("%.1f", Part.Position.Z))
	end
	return table.concat(Places, " ")
end
for _, Read in { false, true } do
	for _, Inside in { "A", "B", "AB" } do
		for _, Primary in { "A", "B", "none" } do
			if Primary == "none" or string.find(Inside, Primary) then
				At += 40
				local M = Instance.new("Model")
				M.Parent = workspace
				local Set = { A = Made("A", 4, 0, if string.find(Inside, "A") then M else workspace), B = Made("B", 2, 13, if string.find(Inside, "B") then M else workspace) }
				M.PrimaryPart = Set[Primary]
				local Target = M:GetPivot() + Vector3.new(0, 0, 100)
				local Joint = Weld(Set.A, Set.B)
				if Read then
					Target = M:GetPivot() + Vector3.new(0, 0, 100)
				end
				M:PivotTo(Target)
				Joint.Enabled = false
				print(`{if Read then "read" else "fixed"}, a model of {Inside}, PrimaryPart {Primary}:`, Text(Set.A, Set.B))
			end
		end
	end
end
-- three in a row, all in the model, each of them its PrimaryPart in turn
for _, Primary in { "A", "B", "C" } do
	At += 40
	local M = Instance.new("Model")
	M.Parent = workspace
	local Set = { A = Made("A", 4, 0, M), B = Made("B", 2, 13, M), C = Made("C", 2, 33, M) }
	M.PrimaryPart = Set[Primary]
	local Target = M:GetPivot() + Vector3.new(0, 0, 100)
	local First, Second = Weld(Set.A, Set.B), Weld(Set.B, Set.C)
	M:PivotTo(Target)
	Second.Enabled = false
	First.Enabled = false
	print(`fixed, three in a row, PrimaryPart {Primary}:`, Text(Set.A, Set.B, Set.C))
end
