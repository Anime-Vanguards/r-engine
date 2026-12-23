-- How high Model:MoveTo puts a model whose place is taken (src/lua/services.luau Lift): where it starts against a floor, near the
-- world's zero (where a float32 step is small) and far from it, parts of several heights, turned parts and floors, floors at two
-- heights and stacked, a model of two parts, other shapes, parts that cannot collide, a gap or an overlap too small to matter.
P.sync()
workspace.Gravity = 0
local All = {}
local function Part(Size, At, Parent, Class)
	local Made = Instance.new(Class or "Part")
	Made.Anchored = true
	Made.CanTouch = false
	Made.Size = Size
	Made.CFrame = At
	Made.Parent = Parent or workspace
	table.insert(All, Made)
	return Made
end
local function Clean()
	for _, Each in All do
		Each:Destroy()
	end
	table.clear(All)
end
-- One model of the parts given ({size, place in the model, class}), its first one primary, moved so that one's centre is at To
local function Move(Label, To, Parts, Change)
	local M = Instance.new("Model")
	local Made = {}
	for _, Each in Parts do
		table.insert(Made, Part(Each[1], Each[2], M, Each[3]))
	end
	M.PrimaryPart = Made[1]
	if Change then
		Change(Made)
	end
	M.Parent = workspace
	M:MoveTo(To)
	local Out = {}
	for _, Each in Made do
		local At = Each.Position
		table.insert(Out, P.f32s(At.X, At.Y, At.Z))
	end
	print(Label, table.concat(Out, " | "))
	M:Destroy()
end
local Two = Vector3.new(2, 2, 2)
local Away = CFrame.new(0, 200, 0)
local function One(Size, Turn, Class)
	return { { Size, Away * (Turn or CFrame.identity), Class } }
end

-- where it starts: a 2 stud part against a floor whose top is at -1, so it ends near 0
Part(Vector3.new(20, 2, 20), CFrame.new(0, -2, 0))
for _, Y in { -4.5, -4, -3.75, -3.5, -3, -2.5, -2.25, -2, -1.75, -1.5, -1, -0.75, -0.5, -0.25, -0.1, -0.01, -0.001, -0.0001, -0.00001, 0, 0.00001, 0.0001, 0.5 } do
	Move("start " .. Y, Vector3.new(0, Y, 0), One(Two))
end
for _, X in { 10.5, 10.9, 10.99, 10.999, 10.9999, 11, 11.0001 } do
	Move("side " .. X, Vector3.new(X, -2, 0), One(Two))
end
for _, H in { 0.05, 0.2, 0.5, 1, 1.5, 3, 4, 7, 10, 30 } do
	Move("height " .. H, Vector3.new(0, -2, 0), One(Vector3.new(2, H, 2)))
end
for _, Turn in { 0.01, 0.1, 0.25, 0.5, 0.7853982, 1, 1.25, 1.5 } do
	Move("turned " .. Turn, Vector3.new(0, -2, 0), One(Two, CFrame.Angles(0, 0, Turn)))
	Move("turned twice " .. Turn, Vector3.new(0, -2, 0), One(Vector3.new(1, 2, 3), CFrame.Angles(0.4, 0, Turn)))
end
Move("ball", Vector3.new(0, -2, 0), One(Two), function(Made) Made[1].Shape = Enum.PartType.Ball end)
Move("ball beside", Vector3.new(10.8, -1.2, 0), One(Two), function(Made) Made[1].Shape = Enum.PartType.Ball end)
Move("cylinder", Vector3.new(0, -2, 0), One(Two, CFrame.Angles(0, 0, 0.5)), function(Made) Made[1].Shape = Enum.PartType.Cylinder end)
Move("wedge", Vector3.new(0, -2, 0), One(Two, CFrame.Angles(0.5, 0, 0), "WedgePart"))
Move("cannot collide", Vector3.new(0, -2, 0), One(Two), function(Made) Made[1].CanCollide = false end)
Move("cannot query", Vector3.new(0, -2, 0), One(Two), function(Made) Made[1].CanQuery = false end)
Move("free", Vector3.new(0, -2, 0), One(Two), function(Made) Made[1].Anchored = false end)
Move("two, the upper clear", Vector3.new(0, -2, 0), { { Two, Away }, { Two, Away + Vector3.new(0, 6, 0) } })
Move("two, the lower second", Vector3.new(0, 1, 0), { { Two, Away }, { Two, Away - Vector3.new(0, 3, 0) } })
Move("two, both in", Vector3.new(0, -2, 0), { { Two, Away }, { Vector3.new(1, 1, 1), Away + Vector3.new(3, -0.75, 0) } })
Move("two, one cannot collide", Vector3.new(0, 1, 0), { { Two, Away }, { Two, Away - Vector3.new(0, 3, 0) } }, function(Made) Made[2].CanCollide = false end)
Clean()

-- the same floor at other heights
for _, Y in { 10, 60, 100, 500, 3000 } do
	Part(Vector3.new(20, 2, 20), CFrame.new(0, Y, 0))
	for _, From in { -1, -0.5, 0, 1 } do
		Move("floor " .. Y .. " from " .. From, Vector3.new(0, Y + From, 0), One(Two))
	end
	Clean()
end
-- floors of other sizes, turned, and other shapes
for _, H in { 0.2, 1, 5, 20, 100 } do
	Part(Vector3.new(20, H, 20), CFrame.new(0, -1 - H / 2, 0))
	Move("floor height " .. H .. " from the middle", Vector3.new(0, -1 - H / 2, 0), One(Two))
	Move("floor height " .. H .. " from the top", Vector3.new(0, -1, 0), One(Two))
	Clean()
end
for _, Turn in { 0.05, 0.2, 0.6 } do
	Part(Vector3.new(20, 2, 20), CFrame.new(0, -2, 0) * CFrame.Angles(0, 0, Turn))
	Move("floor turned " .. Turn, Vector3.new(0, -2, 0), One(Two))
	Move("floor turned " .. Turn .. " aside", Vector3.new(4, -2, 0), One(Two))
	Clean()
end
local Round = Part(Vector3.new(6, 6, 6), CFrame.new(0, -4, 0))
Round.Shape = Enum.PartType.Ball
Move("onto a ball", Vector3.new(0, -4, 0), One(Two))
Move("onto a ball's side", Vector3.new(2, -4, 0), One(Two))
Clean()
Part(Vector3.new(6, 6, 6), CFrame.new(0, -4, 0), nil, "WedgePart")
Move("onto a wedge", Vector3.new(0, -4, 0), One(Two))
Move("onto a wedge's low side", Vector3.new(0, -4, -2), One(Two))
Clean()
-- several floors at once and in turn
Part(Vector3.new(4, 2, 20), CFrame.new(-2, -2, 0))
Part(Vector3.new(4, 3, 20), CFrame.new(2, -1.5, 0))
Move("two floors at once", Vector3.new(0, -2, 0), One(Two))
Clean()
for Index = 0, 4 do
	Part(Vector3.new(20, 1, 20), CFrame.new(0, -10 + 2 * Index, 0))
end
Move("floors a stud apart", Vector3.new(0, -10, 0), One(Two))
Move("floors a stud apart, a thin part", Vector3.new(0, -10, 0), One(Vector3.new(2, 0.5, 2)))
Clean()
for Index = 0, 4 do
	Part(Vector3.new(20, 1, 20), CFrame.new(0, -5 + Index, 0))
end
Move("floors touching", Vector3.new(0, -5, 0), One(Two))
Clean()
local Ghost = Part(Vector3.new(20, 2, 20), CFrame.new(0, -2, 0))
Ghost.CanCollide = false
Move("a floor that cannot collide", Vector3.new(0, -2, 0), One(Two))
Ghost.CanCollide, Ghost.CanQuery = true, false
Move("a floor that cannot be queried", Vector3.new(0, -2, 0), One(Two))
Clean()
