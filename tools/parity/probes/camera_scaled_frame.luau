-- What the CurrentCamera keeps of a CFrame whose axes are not unit, not square or mirrored: read at once, at the next steps of a frame
-- and five frames on, with the ray through the middle of the view. A camera that is not the current one is read as well. The first
-- spawn makes the camera Custom, and Roblox's camera script then writes its CFrame each frame from its look alone: so the probe waits
-- for the character, where one comes, and keeps the camera Scriptable.
local RunService = game:GetService("RunService")
local Player = game:GetService("Players").LocalPlayer
local Camera = workspace.CurrentCamera
local function Axes(Frame)
	local Text = {}
	for _, Axis in { Frame.XVector, Frame.YVector, Frame.ZVector } do
		table.insert(Text, string.format("%.3f,%.3f,%.3f", Axis.X + 0, Axis.Y + 0, Axis.Z + 0))
	end
	return (string.gsub(table.concat(Text, " "), "%-0%.000", "0.000"))
end
local function Ray()
	local Made = Camera:ViewportPointToRay(Camera.ViewportSize.X / 2, Camera.ViewportSize.Y / 2)
	return string.format("ray %.3f long, %.3f out", Made.Direction.Magnitude, (Made.Origin - Camera.CFrame.Position).Magnitude)
end
local At = Vector3.new(0, 3000, 0)
local Turned = CFrame.Angles(0.3, 0.7, 0.4)
local X, Y, Z = Turned.XVector, Turned.YVector, Turned.ZVector
local Cases = {
	{ "z 1.19", CFrame.new(0, 3000, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1.19) },
	{ "z 0.5", CFrame.new(0, 3000, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0.5) },
	{ "x 2", CFrame.new(0, 3000, 0, 2, 0, 0, 0, 1, 0, 0, 0, 1) },
	{ "all 2", CFrame.new(0, 3000, 0, 2, 0, 0, 0, 2, 0, 0, 0, 2) },
	{ "all 1.0005", CFrame.new(0, 3000, 0, 1.0005, 0, 0, 0, 1.0005, 0, 0, 0, 1.0005) },
	{ "sheared", CFrame.new(0, 3000, 0, 1, 0.3, 0, 0, 1, 0, 0, 0, 1) },
	{ "mirrored", CFrame.new(0, 3000, 0, -1, 0, 0, 0, 1, 0, 0, 0, 1) },
	{ "turned", CFrame.fromMatrix(At, X, Y, Z) },
	{ "turned, x 0.6", CFrame.fromMatrix(At, X * 0.6, Y, Z) },
	{ "turned, z 0.6", CFrame.fromMatrix(At, X, Y, Z * 0.6) },
	{ "turned, each its own", CFrame.fromMatrix(At, X * 0.9, Y * 0.7, Z * 0.5) },
	{ "turned, x towards y", CFrame.fromMatrix(At, X + Y * 0.3, Y, Z) },
	{ "turned, y towards z", CFrame.fromMatrix(At, X, Y + Z * 0.3, Z) },
	{ "turned, z towards x", CFrame.fromMatrix(At, X, Y, Z + X * 0.3) },
	{ "turned, z mirrored", CFrame.fromMatrix(At, X, Y, -Z) },
}
local Waited = 0
while Waited < 8 and not (Player.Character and Camera.CameraSubject) do
	Waited += RunService.Heartbeat:Wait()
end
for _ = 1, 5 do
	RunService.Heartbeat:Wait()
end
Camera.CameraType = Enum.CameraType.Scriptable
for _ = 1, 5 do
	RunService.Heartbeat:Wait()
end
for _, Case in Cases do
	local Name, Frame = Case[1], Case[2]
	local Other = Instance.new("Camera")
	Other.CFrame = Frame
	Camera.CFrame = Frame
	print(Name, "at once", Axes(Camera.CFrame), Ray())
	for _, Step in { "PreSimulation", "PostSimulation", "Heartbeat", "PreRender" } do
		RunService[Step]:Wait()
		print(Name, "next", Step, Axes(Camera.CFrame))
	end
	for _ = 1, 5 do
		RunService.Heartbeat:Wait()
	end
	print(Name, "five frames on", Axes(Camera.CFrame), Ray(), Camera.CameraType.Name)
	print(Name, "a camera that is not the current one", Axes(Other.CFrame))
end
