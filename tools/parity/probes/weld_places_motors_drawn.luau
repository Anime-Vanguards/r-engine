-- parity: rendered physics=on
-- Which writes of a joint place its parts at once on a client that shows its frames and has drawn them (src/world/joints/unread.rs), by the
-- joint's kind: the joint is written and switched off with nothing read between, and B stands where the write put it or where it was.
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
local function Build(Kind, Anchored)
	At += 40
	local Set = { A = Part("A", 0), B = Part("B", 3) }
	Set.A.Anchored = Anchored
	local Joint = Instance.new(Kind)
	Joint.Part0, Joint.Part1 = Set.A, Set.B
	if Kind ~= "WeldConstraint" then
		Joint.C0 = CFrame.new(0, 0, 3)
	end
	Joint.Parent = Set.A
	Set.J = Joint
	return Set
end
-- (what a ray down at 10 studs from A meets, where the write puts B, and at 3, where it was)
local function Rays(Set)
	Set.J.C0 += Vector3.zAxis * 7
	local Met = {}
	for _, Z in { 10, 3 } do
		local Hit = workspace:Raycast(Vector3.new(Set.A.Position.X, 60, Z), Vector3.yAxis * -20)
		table.insert(Met, if Hit then Hit.Instance.Name else "nothing")
	end
	return `, a ray meets {Met[1]} at 10 and {Met[2]} at 3`
end
-- (one ray down at `Z` from A, which meets where the write puts B (9 to 11) or not, nearer or farther from where it was (2 to 4))
local function RayAt(Z)
	return { `C0, then a ray at {Z}`, function(Set)
		Set.J.C0 += Vector3.zAxis * 7
		local Hit = workspace:Raycast(Vector3.new(Set.A.Position.X, 60, Z), Vector3.yAxis * -20)
		return `, the ray meets {if Hit then Hit.Instance.Name else "nothing"}`
	end }
end
-- (C hangs from B by a weld that goes before the joint does)
local function Chained(Read)
	return function(Set)
		Set.J.C0 += Vector3.zAxis
		local _ = Read and Set[Read].Position
		Set.W.Enabled = false
		return `, C {string.format("%.1f", Set.C.Position.Z)}`
	end
end
local Kinds = { "Weld", "Snap", "ManualWeld", "Motor", "Motor6D", "WeldConstraint" }
local Writes = {
	{ "C0", function(Set) Set.J.C0 += Vector3.zAxis end },
	{ "C1", function(Set) Set.J.C1 += Vector3.zAxis end },
	{ "C0 twice", function(Set) Set.J.C0 += Vector3.zAxis Set.J.C0 += Vector3.zAxis end },
	{ "Transform", function(Set) Set.J.Transform = CFrame.new(0, 0, 1) end },
	{ "C0, then A read", function(Set) Set.J.C0 += Vector3.zAxis return Set.A.Position end },
	{ "C0, then B read", function(Set) Set.J.C0 += Vector3.zAxis return Set.B.Position end },
	{ "C0, then a query", function(Set) Set.J.C0 += Vector3.zAxis return workspace:Raycast(Vector3.yAxis * 500, Vector3.yAxis) end },
	{ "C0, then a frame", function(Set) Set.J.C0 += Vector3.zAxis task.wait() end },
	{ "C0, then ten frames", function(Set) Set.J.C0 += Vector3.zAxis for _ = 1, 10 do task.wait() end end },
	{ "C0, then rays", Rays },
	{ "C0, then boxes", function(Set)
		Set.J.C0 += Vector3.zAxis * 7
		local X = Set.A.Position.X
		local New = workspace:GetPartBoundsInBox(CFrame.new(X, 50, 10), Vector3.one)
		local Old = workspace:GetPartBoundsInBox(CFrame.new(X, 50, 3.5), Vector3.one * 0.5)
		return `, a box meets {#New} at 10 and {#Old} at 3`
	end },
	{ "C0 of a moving one, then ten frames", function(Set)
		Set.A.AssemblyLinearVelocity = Vector3.yAxis
		for _ = 1, 3 do
			task.wait()
		end
		Set.J.C0 += Vector3.zAxis
		for _ = 1, 10 do
			task.wait()
		end
	end },
	{ "C0, then a weld on B", function(Set)
		Set.J.C0 += Vector3.zAxis
		local C = Part("C", 6)
		local Second = Instance.new("Weld")
		Second.Part0, Second.Part1, Second.C0, Second.Parent = Set.B, C, CFrame.new(0, 0, 3), Set.B
	end },
	{ "C0, then B's Size", function(Set) Set.J.C0 += Vector3.zAxis Set.B.Size = Vector3.one end },
	{ "C0, then B's Color", function(Set) Set.J.C0 += Vector3.zAxis Set.B.Color = Color3.new(1, 0, 0) end },
	{ "Transform, then ten frames", function(Set) Set.J.Transform = CFrame.new(0, 0, 1) for _ = 1, 10 do task.wait() end end },
	{ "Transform, then B read", function(Set) Set.J.Transform = CFrame.new(0, 0, 1) return Set.B.Position end },
	{ "C0, then A's CFrame", function(Set) Set.J.C0 += Vector3.zAxis Set.A.CFrame += Vector3.new(0, 0, 100) end },
	{ "A's CFrame, then C0", function(Set) Set.A.CFrame += Vector3.new(0, 0, 100) Set.J.C0 += Vector3.zAxis end },
	{ "A's CFrame", function(Set) Set.A.CFrame += Vector3.new(0, 0, 100) end },
	{ "B's CFrame", function(Set) Set.B.CFrame += Vector3.new(0, 0, 100) end },
	{ "B's Position", function(Set) Set.B.Position += Vector3.new(0, 0, 100) end },
	RayAt(4.5),
	RayAt(7.5),
	RayAt(8.5),
	RayAt(12.5),
	RayAt(17),
	RayAt(33),
	{ "C0 with a C on B", Chained() },
	{ "C0 with a C on B, then B read", Chained("B") },
	{ "C0 with a C on B, then C read", Chained("C") },
}
for _, Kind in Kinds do
	for _, Anchored in { false, true } do
		local Sets = {}
		for Index, Write in Writes do
			if not (Kind == "WeldConstraint" and string.find(Write[1], "C[01]")) and (not string.find(Write[1], "Transform") or Kind == "Motor6D") then
				local Set = Build(Kind, Anchored)
				Sets[Index] = Set
				if string.find(Write[1], "C on B") then
					Set.C, Set.W = Part("C", 6), Instance.new("Weld")
					Set.W.Part0, Set.W.Part1, Set.W.C0, Set.W.Parent = Set.B, Set.C, CFrame.new(0, 0, 3), Set.B
				end
			end
		end
		for _ = 1, 10 do
			task.wait()
		end
		for Index, Write in Writes do
			local Set = Sets[Index]
			if Set then
				local Said = Write[2](Set)
				Set.J.Enabled = false
				print(`{Kind}, A {if Anchored then "anchored" else "free"}: {Write[1]}, off: A {string.format("%.1f", Set.A.Position.Z)} B {string.format("%.1f", Set.B.Position.Z)}{if type(Said) == "string" then Said else ""}`)
			end
		end
	end
end
