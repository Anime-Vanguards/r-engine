-- A WeldConstraint's repositioning rules: setting a welded part's Position moves only that part and keeps the new offset;
-- setting a welded part's CFrame moves the connected parts with it. An anchored part welded to an unanchored one.
local function Pos(Part)
	local At = Part.Position
	return P.f32s(At.X, At.Y, At.Z)
end
local function Part(Anchored, At)
	local Made1 = Instance.new("Part")
	Made1.Size = Vector3.new(1, 1, 1)
	Made1.Anchored = Anchored
	Made1.CanCollide = false
	Made1.CanTouch = false
	Made1.CanQuery = false
	Made1.CFrame = CFrame.new(At)
	Made1.Parent = workspace
	return Made1
end
local A = Part(true, Vector3.new(900, 200, 0))
local B = Part(false, Vector3.new(904, 200, 0))
local W = Instance.new("WeldConstraint")
W.Part0 = A
W.Part1 = B
W.Parent = A

-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint#repositioning-behavior: "If a welded part's Position is updated, that part will move but none of the connected parts will move with it."
B.Position = Vector3.new(904, 210, 0)
print("B Position set:", "A", Pos(A), "B", Pos(B))
A.Position = Vector3.new(900, 190, 0)
print("A Position set:", "A", Pos(A), "B", Pos(B))

-- docs: https://create.roblox.com/docs/reference/engine/classes/WeldConstraint#repositioning-behavior: "If a welded part's CFrame is updated, that part will move and all of the connected parts will also move"
A.CFrame = CFrame.new(900, 230, 0)
print("A CFrame set:", "A", Pos(A), "B", Pos(B))
B.CFrame = CFrame.new(910, 250, 0)
print("B CFrame set:", "A", Pos(A), "B", Pos(B))

A:Destroy()
B:Destroy()
