-- How far a Mouse looks for a part (world/mouse.rs REACH), and its Hit under a camera whose CFrame is scaled: a wall square to the
-- mouse's own ray, its near face at each distance along it. (The pointer's place is the session's own: only distances are printed.)
local RunService = game:GetService("RunService")
local Mouse = game:GetService("Players").LocalPlayer:GetMouse()
local Camera = workspace.CurrentCamera
-- (the first spawn makes the camera Custom, and Roblox's camera script then writes its CFrame: so after it, where a character comes)
local Waited = 0
while Waited < 8 and not (game:GetService("Players").LocalPlayer.Character and Camera.CameraSubject) do
	Waited += RunService.Heartbeat:Wait()
end
for _ = 1, 5 do
	RunService.Heartbeat:Wait()
end
Camera.CameraType = Enum.CameraType.Scriptable
Camera.CFrame = CFrame.new(0, 3000, 0)
local Wall = Instance.new("Part")
Wall.Name = "Wall"
Wall.Anchored = true
Wall.Size = Vector3.new(400, 400, 2)
Wall.Parent = workspace
local function Frames(Count)
	for _ = 1, Count do
		RunService.Heartbeat:Wait()
	end
end
Frames(5)
local function Look(Label, Distance)
	local Ray = Mouse.UnitRay
	local Along = Ray.Direction.Unit
	Wall.CFrame = CFrame.lookAt(Ray.Origin + Along * (Distance + 1), Ray.Origin + Along * (Distance + 2))
	Frames(5)
	local Target = Mouse.Target
	local Met = (Mouse.Hit.Position - Ray.Origin):Dot(Along)
	print(Label, Distance, if Target == Wall then "Wall" else tostring(Target), "Hit", string.format("%.1f", Met), "length of the ray's direction", string.format("%.3f", Ray.Direction.Magnitude))
end
for _, Distance in { 50, 1000, 2000, 2040, 2047, 2049, 2060, 3000, 4090, 4100, 5000, 9000, 9990, 10010, 12000, 14900, 15100, 19000 } do
	Look("reach", Distance)
end
for _, Scale in { 1.19, 0.5 } do
	Camera.CFrame = CFrame.new(0, 3000, 0, 1, 0, 0, 0, 1, 0, 0, 0, Scale)
	Frames(5)
	print("camera", Camera.CameraType.Name, `Z {string.format("%.2f", Camera.CFrame.ZVector.Z)}`)
	Look(`Z scaled {Scale}`, 50)
	Camera.CFrame = CFrame.new(0, 3000, 0, Scale, 0, 0, 0, Scale, 0, 0, 0, Scale)
	Frames(5)
	Look(`all scaled {Scale}`, 50)
	local Middle = Camera:ViewportPointToRay(Camera.ViewportSize.X / 2, Camera.ViewportSize.Y / 2)
	print("middle ray", string.format("%.3f %.3f", Middle.Direction.Magnitude, (Middle.Origin - Camera.CFrame.Position).Magnitude))
end
Wall:Destroy()
