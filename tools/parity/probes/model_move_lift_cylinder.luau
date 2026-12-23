-- How high Model:MoveTo puts a cylinder on a floor by its size, its roll about its axis and its tilt (src/world/round.rs): its side is
-- round, and its rim is rounded by 0.05 studs
P.sync()
workspace.Gravity = 0
local Floor = Instance.new("Part")
Floor.Anchored = true
Floor.Size = Vector3.new(20, 2, 20)
Floor.CFrame = CFrame.new(0, -2, 0)
Floor.Parent = workspace
local function Move(Label, Size, Turn)
	local M = Instance.new("Model")
	local Made = Instance.new("Part")
	Made.Shape = Enum.PartType.Cylinder
	Made.Anchored = true
	Made.CanTouch = false
	Made.Size = Size
	Made.CFrame = CFrame.new(0, 200, 0) * Turn
	Made.Parent = M
	M.PrimaryPart = Made
	M.Parent = workspace
	M:MoveTo(Vector3.new(0, -2, 0))
	print(Label, P.f32s(Made.Position.Y + 1))
	M:Destroy()
end
for Index = 0, 36 do
	Move("rolled " .. Index * 2.5, Vector3.new(2, 2, 2), CFrame.Angles(math.rad(Index * 2.5), 0, 0))
end
for _, Size in { Vector3.new(1, 2, 2), Vector3.new(4, 2, 2), Vector3.new(2, 1, 1), Vector3.new(2, 4, 4), Vector3.new(2, 10, 10), Vector3.new(2, 4, 2) } do
	for _, Roll in { 0, 5, 11.25, 15, 22.5, 45 } do
		Move("size " .. tostring(Size) .. " rolled " .. Roll, Size, CFrame.Angles(math.rad(Roll), 0, 0))
	end
end
for _, Tilt in { 0.05, 0.1, 0.25, 0.5, 0.75, 1, 1.25, 1.5, math.pi / 2 } do
	Move("tilted " .. Tilt, Vector3.new(2, 2, 2), CFrame.Angles(0, 0, Tilt))
end
for _, Size in {
	Vector3.new(1, 2, 2), Vector3.new(4, 2, 2), Vector3.new(16, 2, 2), Vector3.new(0.2, 2, 2), Vector3.new(0.6, 2, 2),
	Vector3.new(2, 1, 1), Vector3.new(2, 4, 4), Vector3.new(2, 10, 10), Vector3.new(2, 0.2, 0.2), Vector3.new(2, 0.6, 0.6),
	Vector3.new(0.2, 0.2, 0.2), Vector3.new(0.5, 0.5, 0.5), Vector3.new(1, 1, 1), Vector3.new(4, 4, 4), Vector3.new(8, 8, 8), Vector3.new(2, 4, 2),
} do
	for _, Tilt in { 0.25, 0.5, 1 } do
		Move("size " .. tostring(Size) .. " tilted " .. Tilt, Size, CFrame.Angles(0, 0, Tilt))
	end
end
for _, Tilt in { 0.25, 0.5, 1 } do
	Move("rolled 20 then tilted " .. Tilt, Vector3.new(2, 2, 2), CFrame.Angles(0, 0, Tilt) * CFrame.Angles(math.rad(20), 0, 0))
end
