-- parity: physics=on
-- Where a loose part meets one that a motor's C0 write moved while nothing has read its place since (src/world/joints/unread.rs): A is
-- anchored, B hangs from it 3 studs out, the write puts B at 23, and a ball falls over the one or the other. Then the joint is switched
-- off, and B stands where the write put it once something had placed it, or where it was.
P.sync()
local At = 0
local function Part(Name, Size, Z, Y)
	local Made = Instance.new("Part")
	Made.Name, Made.Size, Made.Anchored = Name, Vector3.one * Size, Name == "A"
	Made.Position, Made.Parent = Vector3.new(At, Y, Z), workspace
	return Made
end
local Runs = {}
for _, Kind in { "Weld", "Motor", "Motor6D" } do
	for _, Where in { "new", "old", "neither" } do
		At += 40
		local Run = { Name = `{Kind}, over the {Where} place`, Where = Where, A = Part("A", 2, 0, 50), B = Part("B", 4, 3, 50) }
		local Joint = Instance.new(Kind)
		Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = Run.A, Run.B, CFrame.new(0, 0, 3), Run.A
		Run.J = Joint
		table.insert(Runs, Run)
	end
end
for _ = 1, 20 do
	task.wait()
end
for _, Run in Runs do
	Run.J.C0 += Vector3.zAxis * 20
	if Run.Where ~= "neither" then
		At = Run.A.Position.X
		Run.Ball = Part("Ball", 1, if Run.Where == "new" then 23 else 3.5, 56)
	end
end
task.wait(2)
for _, Run in Runs do
	local Ball = if Run.Ball then `the ball {if Run.Ball.Position.Y > 45 then "rests on it" else "falls past"}, ` else ""
	Run.J.Enabled = false
	print(`{Run.Name}: {Ball}B {string.format("%.1f", Run.B.Position.Z)}`)
end
