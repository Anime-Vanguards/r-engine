-- weld_places_motors_apart_drawn.luau on a server and on a client that shows no frame: what places the part that a joint's C0 write moves in
-- an assembly taken apart (src/world/joints/unread.rs), by the joint's kind. The joint is switched off afterwards, and B stands where the
-- write put it (4 studs from A) or where it was (3).
P.sync()
workspace.Gravity = 0
-- (the client's first frames show nothing and step nothing)
task.wait(3)
local At = 0
local function Part(Name, Z)
	local Made = Instance.new("Part")
	Made.Name, Made.CanCollide, Made.Size = Name, false, Vector3.one * (if Name == "A" then 4 else 2)
	Made.Position, Made.Parent = Vector3.new(At, 50, Z), workspace
	return Made
end
local function Build(Kind)
	At += 40
	local Set = { A = Part("A", 0), B = Part("B", 3), J = Instance.new(Kind) }
	Set.J.Part0, Set.J.Part1, Set.J.C0, Set.J.Parent = Set.A, Set.B, CFrame.new(0, 0, 3), Set.A
	return Set
end
local function Join(Set)
	local D, Second = Part("D", -4), Instance.new("Weld")
	Second.Part0, Second.Part1, Second.C0, Second.Parent = Set.A, D, CFrame.new(0, 0, -4), Set.A
end
local function C0(Set) Set.J.C0 += Vector3.zAxis end
local function Frame() task.wait() end
local function Far() return workspace:Raycast(Vector3.yAxis * 500, Vector3.yAxis) end
local Apart = {
	{ "a part joined to A", Join },
	{ "A's Size written", function(Set) Set.A.Size = Vector3.one * 3 end },
	{ "B's Size written", function(Set) Set.B.Size = Vector3.one end },
}
local After = {
	{ "off", function() end },
	{ "A read", function(Set) return Set.A.Position end },
	{ "B read", function(Set) return Set.B.Position end },
	{ "a query", Far },
	{ "a frame", Frame },
	{ "ten frames", function() for _ = 1, 10 do task.wait() end end },
	{ "A's CFrame", function(Set) Set.A.CFrame += Vector3.zAxis * 100 end },
}
local Cases = {}
for _, First in Apart do
	for _, Then in After do
		table.insert(Cases, { `{First[1]}, C0, {Then[1]}`, function(Set)
			First[2](Set)
			C0(Set)
			Then[2](Set)
		end })
	end
end
for _, Then in { After[4], After[5], After[6] } do
	table.insert(Cases, { `C0, a part joined to A, {Then[1]}`, function(Set)
		C0(Set)
		Join(Set)
		Then[2](Set)
	end })
end
-- (the write ahead of a frame or a query, and a second one after it)
for _, Then in { After[4], After[5] } do
	table.insert(Cases, { `a part joined to A, C0, {Then[1]}, C0, off`, function(Set)
		Join(Set)
		C0(Set)
		Then[2](Set)
		C0(Set)
	end })
end
for _, Kind in { "Weld", "Motor", "Motor6D" } do
	local Sets = {}
	for Index in Cases do
		Sets[Index] = Build(Kind)
	end
	for _ = 1, 10 do
		task.wait()
	end
	for Index, Case in Cases do
		local Set = Sets[Index]
		Case[2](Set)
		Set.J.Enabled = false
		print(`{Kind}: {Case[1]}: A {string.format("%.1f", Set.A.Position.Z)} B {string.format("%.1f", Set.B.Position.Z)}`)
	end
end
