-- parity: capture=hand
-- parity-page: input group="Terrain and the mouse"
-- What the PlayerMouse's Target, TargetSurface and Hit say of smooth terrain and its water: from above, at a slant, from the side and
-- from below, on a slope and a ball, behind and before a part, level with one, and with a TargetFilter. The camera is turned until the
-- mouse's ray is the one asked for, wherever the mouse is. Captured by hand: a LocalScript in StarterPlayerScripts of an empty place, in
-- a Studio play test.
-- members: Mouse.Target, Mouse.TargetSurface, Mouse.Hit, Mouse.TargetFilter
local Mouse, Camera, Terrain = game:GetService("Players").LocalPlayer:GetMouse(), workspace.CurrentCamera, workspace.Terrain
local V, M = Vector3.new, Enum.Material
Camera.CameraType = Enum.CameraType.Scriptable
Terrain:Clear()
Terrain:FillBlock(CFrame.new(32, 2, 32), V(64, 4, 64), M.Grass)
Terrain:FillBlock(CFrame.new(32, 2, 176), V(64, 4, 32), M.Sand)
Terrain:FillBlock(CFrame.new(32, 8, 176), V(64, 8, 32), M.Water)
Terrain:FillWedge(CFrame.new(16, 8, 116), V(32, 16, 32), M.Grass)
Terrain:FillBall(V(160, 90, 60), 14, M.Grass)
task.wait(1)
local function N(Value)
	local Text = string.format("%.2f", Value)
	return if Text == "-0.00" then "0.00" else Text
end
local function Say(Key, From, Along, Filter)
	Along = Along.Unit
	Camera.CFrame = CFrame.new(From)
	for _ = 1, 12 do
		local Now = Mouse.UnitRay.Direction
		Camera.CFrame = CFrame.lookAt(Vector3.zero, Along) * CFrame.lookAt(Vector3.zero, Now):Inverse() * Camera.CFrame.Rotation + From
	end
	Camera.CFrame += From - Mouse.UnitRay.Origin
	Mouse.TargetFilter = Filter
	local Target, At = Mouse.Target, Mouse.Hit.Position
	print(Key, if Target then `{Target.Name} {Mouse.TargetSurface.Name} {N(At.X)} {N(At.Y)} {N(At.Z)}` else `nil {Mouse.TargetSurface.Name}`)
end
local Over, Down = V(33.3, 40, 31.7), V(0.01, -1, 0)
Say("ground", Over, Down)
Say("ground at a slant", V(20.3, 40, 31.7), V(20, -60, 7))
Say("water", V(30.3, 40, 176.3), Down)
Say("water at a slant", V(30.3, 40, 176.3), V(10, -30, 3))
Say("slope", V(16.3, 60, 111.3), Down)
Say("side", V(-20, 3.1, 31), V(1, 0, 0.01))
Say("from below", V(33, -40, 31), V(0.01, 1, 0))
Say("out of the ground", V(33, 2, 31), V(0.01, 1, 0))
Say("sky", Over, V(0.01, 1, 0))
for _, Side in { V(1, 0, 0), V(-1, 0, 0), V(0, 1, 0), V(0, 0, 1), V(0, 0, -1), V(1, -1, 0.3) } do
	Say(`ball {N(Side.X)} {N(Side.Y)} {N(Side.Z)}`, V(160.4, 90.2, 60.3) - Side * 40, Side + V(0.01, 0.02, 0.03))
end
Say("without the Terrain", Over, Down, Terrain)
Say("without the Workspace", Over, Down, workspace)
local Lid = Instance.new("Part")
Lid.Name, Lid.Anchored, Lid.Size, Lid.Position, Lid.Parent = "Lid", true, V(8, 2, 8), V(33, 5.5, 32), workspace
task.wait(0.5)
Say("a part above", Over, Down)
Say("a part above, left out", Over, Down, Lid)
Lid.Position = V(33, 5, 32)
task.wait(0.5)
Say("a part level with the ground", Over, Down)
Lid.Position = V(33, 3, 32)
task.wait(0.5)
Say("a part below", Over, Down)
Say("a part below without the Terrain", Over, Down, Terrain)
