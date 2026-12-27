-- parity: rendered
-- Where a part outside a model stands once the model's ScaleTo has moved or rescaled what holds it and its joint goes, on a client that
-- shows its frames and has drawn the part (src/world/joints/unread.rs; weld_places_models_drawn.luau has the other moves).
P.sync()
workspace.Gravity = 0
-- (the client's first frames show nothing and step nothing)
task.wait(3)
local At = 0
local function Add(Name, Z, Parent)
	local Part = Instance.new("Part")
	Part.Name, Part.CanCollide, Part.Position = Name, false, Vector3.new(At, 50, Z)
	Part.Size = Vector3.one * (if Name == "A" then 4 else 2)
	Part.Parent = Parent
	return Part
end
-- a model of A (and of Far, which it pivots about, 20 studs behind A), B outside it 3 studs ahead of A, C 3 ahead of B
local function Build(Class, Inside, Pivoted, Chain, Turned)
	At += 40
	local Set = { M = Instance.new("Model") }
	Set.M.Parent = workspace
	Set.A = Add("A", 0, Set.M)
	Set.B = Add("B", 3, workspace)
	if Pivoted then
		Set.M.PrimaryPart = Add("Far", -20, Set.M)
	else
		Set.M.PrimaryPart = Set.A
	end
	local Joint = Instance.new(Class)
	if Class == "WeldConstraint" then
		Joint.Part0, Joint.Part1 = Set.A, Set.B
	elseif Turned then
		Joint.Part0, Joint.Part1, Joint.C1 = Set.A, Set.B, CFrame.new(0, 0, -3)
	else
		Joint.Part0, Joint.Part1, Joint.C0 = Set.A, Set.B, CFrame.new(0, 0, 3)
	end
	Joint.Parent = if Inside then Set.A else Set.B
	Set.J = Joint
	if Chain then
		Set.C = Add("C", 6, workspace)
		local Second = Instance.new("Weld")
		Second.Part0, Second.Part1, Second.C0, Second.Parent = Set.B, Set.C, CFrame.new(0, 0, 3), Set.B
	end
	return Set
end
local After = {
	{ "off", function() end },
	{ "read and off", function(Set) return Set.B.Position end },
	{ "A read and off", function(Set) return Set.A.Position end },
	{ "a frame and off", function() task.wait() end },
	{ "C0 written and off", function(Set) Set.J.C0 += Vector3.new(0, 0, 1) end },
	{ "scaled again and off", function(Set) Set.M:ScaleTo(4) end },
	{ "pivoted and off", function(Set) Set.M:PivotTo(Set.M:GetPivot() + Vector3.new(0, 0, 100)) end },
}
local Shapes = {
	{ "Weld in it", "Weld", true, false },
	{ "Weld in it, C1", "Weld", true, false, false, true },
	{ "Motor6D in it", "Motor6D", true, false },
	{ "Weld in it, a chain", "Weld", true, false, true },
	{ "Weld in it, moved", "Weld", true, true },
	{ "Weld outside, moved", "Weld", false, true },
	{ "Weld outside, moved, a chain", "Weld", false, true, true },
	{ "WeldConstraint in it", "WeldConstraint", true, false },
	{ "WeldConstraint in it, moved", "WeldConstraint", true, true },
	{ "WeldConstraint outside, moved", "WeldConstraint", false, true },
}
for _, Shape in Shapes do
	local Sets = {}
	for Index, Then in After do
		if Then[1] ~= "C0 written and off" or Shape[2] ~= "WeldConstraint" then
			Sets[Index] = Build(Shape[2], Shape[3], Shape[4], Shape[5], Shape[6])
		end
	end
	for _ = 1, 10 do
		task.wait()
	end
	for Index, Then in After do
		local Set = Sets[Index]
		if Set then
			Set.M:ScaleTo(2)
			Then[2](Set)
			Set.J.Enabled = false
			print(`{Shape[1]}: scaled, {Then[1]}: A {string.format("%.1f", Set.A.Position.Z)} B {string.format("%.1f", Set.B.Position.Z)}{if Set.C then string.format(" C %.1f", Set.C.Position.Z) else ""}`)
		end
	end
end
