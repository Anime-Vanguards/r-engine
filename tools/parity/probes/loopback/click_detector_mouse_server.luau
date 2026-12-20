-- parity: loopback mouse
-- ClickDetector's mouse events as the server hears them, step by step, while a player's mouse does what click_detector_mouse's does
-- ("This event fires from either a Script or LocalScript when a player interacts with a ClickDetector"), and whether the player each
-- passed is the one who moved the mouse. Only an unmodified Studio play test can record it (the expected file names it): our
-- own automation tool's server hears none of its client's clicks, whatever Roblox does.
-- The moves and clicks are a person's input: in r-engine the harness's Context.Pointer and Context.Button (`mouse`), in a recording
-- the recorder carries out each request the probe leaves (tools/parity/README.md, "mouse"). The character is held where it stands,
-- in reach of the part, as the place has no floor.
-- members: ClickDetector.MouseClick, ClickDetector.RightMouseClick, ClickDetector.MouseHoverEnter, ClickDetector.MouseHoverLeave
local EVENTS = { "MouseHoverEnter", "MouseHoverLeave", "MouseClick", "RightMouseClick" }
local STEPS = { "onto", "left click", "right click", "off", "out of reach" }
local function Listen(Detector, Player)
	local Heard = {}
	for _, Name in EVENTS do
		Detector[Name]:Connect(function(Who)
			table.insert(Heard, Name .. (if Who == Player then "" else " (" .. typeof(Who) .. ", not the player)"))
		end)
	end
	return function()
		local Line = if #Heard == 0 then "none" else table.concat(Heard, ", ")
		table.clear(Heard)
		return Line
	end
end
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
--- server
local Player = P.player()
local Character = Player.Character or Player.CharacterAdded:Wait()
local Root = Character:WaitForChild("HumanoidRootPart", 10)
Root.Anchored = true
Character:PivotTo(CFrame.new(0, 50, 0))
local Part = Instance.new("Part")
Part.Name = "ClickTarget"
Part.Anchored = true
Part.Size = Vector3.new(8, 8, 8)
Part.CFrame = CFrame.new(Root.Position + Vector3.new(0, 3, -12))
local Detector = Instance.new("ClickDetector")
Detector.Parent = Part
Part.Parent = workspace
local Heard = Listen(Detector, Player)
local function Reach()
	return (Root.Position - Part.Position).Magnitude <= 32
end
local Near = Reach()
P.meet("made")
for Index, Step in STEPS do
	if Step == "out of reach" then
		Detector.MaxActivationDistance = 1
		P.meet("far")
	end
	P.meet(Step)
	Frames(10)
	print(Index .. " " .. Step .. ": " .. Heard())
	P.meet(Step .. " heard")
end
print("in reach of the part at the start " .. tostring(Near) .. ", at the end " .. tostring(Reach()))
P.meet("done")
--- client
local Player = P.player()
P.meet("made")
local Part = workspace:WaitForChild("ClickTarget", 10)
local Detector = Part:WaitForChild("ClickDetector", 10)
local Camera = workspace.CurrentCamera
Camera.CameraType = Enum.CameraType.Scriptable
Camera.CFrame = CFrame.lookAt(Part.Position + Vector3.new(14, 0, 0), Part.Position)
Frames(5)
-- (Context is r-engine's harness alone: nil in a recording, where each request is a Folder the recorder carries out)
local Hands = if Context and Context.Pointer then Context else nil
local Requests = 0
local function Request(Fields)
	Requests += 1
	local Folder = Instance.new("Folder")
	Folder.Name = "ParityMouse\t" .. Requests .. "\t" .. Fields
	Folder.Parent = game:GetService("ReplicatedStorage")
	local Deadline = os.clock() + 20
	while Folder.Name ~= "ParityMouseDone" and os.clock() < Deadline do
		task.wait()
	end
	Folder:Destroy()
end
local function Move(X, Y)
	if Hands then
		Hands.Pointer(X, Y)
	else
		Request("move\t" .. X .. "\t" .. Y)
	end
	Frames(2)
end
local function Click(Button, X, Y)
	for _, State in { "down", "up" } do
		if Hands then
			Hands.Button(if Button == "left" then "MouseButton1" else "MouseButton2", State == "down")
		else
			Request("button\t" .. Button .. "\t" .. State .. "\t" .. X .. "\t" .. Y)
		end
		Frames(2)
	end
end
local Center = Camera:WorldToViewportPoint(Part.Position)
local X, Y = math.round(Center.X), math.round(Center.Y)
-- (a view too small to aim in, as a client without a window may have, says nothing about the detector)
assert(Camera.ViewportSize.X >= 400 and Camera.ViewportSize.Y >= 300, "the view is too small to aim in")
local function Aimed(AtX, AtY)
	local Ray = Camera:ViewportPointToRay(AtX, AtY)
	local Hit = workspace:Raycast(Ray.Origin, Ray.Direction * 100)
	return Hit ~= nil and Hit.Instance == Part
end
print("aim on the part " .. tostring(Aimed(X, Y)) .. ", off it " .. tostring(Aimed(10, 10)))
for _, Step in STEPS do
	if Step == "onto" then
		Move(X, Y)
	elseif Step == "left click" then
		Click("left", X, Y)
	elseif Step == "right click" then
		Click("right", X, Y)
	elseif Step == "off" then
		Move(10, 10)
	else
		P.meet("far")
		Frames(5)
		Move(X, Y)
		Click("left", X, Y)
		Move(10, 10)
	end
	Frames(10)
	P.meet(Step)
	-- (the next step waits until the server has listed this one's events)
	P.meet(Step .. " heard")
end
P.meet("done")
