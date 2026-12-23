-- How far above clear Model:MoveTo leaves a model it lifts (src/lua/services.luau Lift), over many lifts between two of its steps:
-- one part against a floor whose top is at 0, its height setting how far it must rise. It starts beside the floor near the world's
-- zero, where a float32 step is small. Each line: the lift needed, and the height of the part's underside afterwards.
P.sync()
workspace.Gravity = 0
local Floor = Instance.new("Part")
Floor.Anchored = true
Floor.Size = Vector3.new(20, 40, 20)
Floor.CFrame = CFrame.new(0, -20, 0)
Floor.Parent = workspace
-- A part this high starts with its centre at Y, so it must rise by Height / 2 - Y
local function Rise(Label, Y, Height)
	local M = Instance.new("Model")
	local Made = Instance.new("Part")
	Made.Anchored = true
	Made.CanTouch = false
	Made.Size = Vector3.new(2, Height, 2)
	Made.CFrame = CFrame.new(30, 0, 0)
	Made.Parent = M
	M.PrimaryPart = Made
	M.Parent = workspace
	M:MoveTo(Vector3.new(0, Y, 0))
	print(Label, P.f32s(Made.Size.Y / 2 - Y, Made.Position.Y))
	M:Destroy()
end
for Index = 0, 24 do
	Rise("under one " .. Index, 0, 0.0625 + Index * 0.0771)
end
for Index = 0, 24 do
	Rise("one to two " .. Index, -1, 0.0625 + Index * 0.0781)
end
for Index = 0, 15 do
	Rise("near the middle, one to two " .. Index, -1, 0.82 + Index * 0.0157)
end
for Index = 0, 24 do
	Rise("two to three " .. Index, -2, 0.0625 + Index * 0.0829)
end
for Index = 0, 15 do
	Rise("near the middle, two to three " .. Index, -2, 0.88 + Index * 0.0157)
end
for Index = 0, 11 do
	Rise("ten to eleven " .. Index, -9, 1.92 + Index * 0.2037)
end
for Index = 0, 15 do
	Rise("near the middle, under one " .. Index, 0, 0.82 + Index * 0.0157)
end
for Index = 0, 11 do
	Rise("far " .. Index, -20 - Index * 3.37, 1.7)
end
