-- What Model:MoveTo lifts a model clear of: only a part of it that can collide, off only what can collide, whatever CanQuery and
-- Anchored say. (Where it stops is a few hundred thousandths of a stud over the floor and depends on where it started: a hundredth
-- is compared.)
P.sync()
workspace.Gravity = 0
local function Part(At, Parent)
	local Made = Instance.new("Part")
	Made.Anchored, Made.CanTouch, Made.Size, Made.Position, Made.Parent = true, false, Vector3.new(2, 2, 2), At, Parent
	return Made
end
local Floor = Part(Vector3.new(0, -2, 0), workspace)
Floor.Size = Vector3.new(20, 2, 20)
local function Move(Label, Height, Second, Change)
	local Moved = Instance.new("Model")
	local Made = { Part(Vector3.new(0, 200, 0), Moved) }
	if Second then
		table.insert(Made, Part(Vector3.new(0, 200 + Second, 0), Moved))
	end
	Moved.PrimaryPart = Made[1]
	if Change then
		Change(Made)
	end
	Moved.Parent = workspace
	Moved:MoveTo(Vector3.new(0, Height, 0))
	local Out = {}
	for _, Each in Made do
		table.insert(Out, string.format("%.2f", math.round(Each.Position.Y * 100) / 100 + 0))
	end
	print(Label, table.concat(Out, " and "))
	Moved:Destroy()
end
Move("one part into the floor", -2)
Move("one that cannot collide", -2, nil, function(Made) Made[1].CanCollide = false end)
Move("one that cannot be queried", -2, nil, function(Made) Made[1].CanQuery = false end)
Move("one that can move", -2, nil, function(Made) Made[1].Anchored = false end)
Move("two, the upper one clear", -2, 6)
Move("two, the lower one in", 1, -3)
Move("two, the lower one in that cannot collide", 1, -3, function(Made) Made[2].CanCollide = false end)
Move("two, the primary one in that cannot collide", -2, 6, function(Made) Made[1].CanCollide = false end)
Floor.CanCollide = false
Move("a floor that cannot collide", -2)
Floor.CanCollide, Floor.CanQuery = true, false
Move("a floor that cannot be queried", -2)
