-- parity: loopback mouse
-- ClickDetector's mouse events as the player's own client hears them (expected/loopback/click_detector_mouse.txt names the
-- recording; click_detector_mouse_server lists what the server hears): the player's mouse moves onto a part with a ClickDetector,
-- clicks it with each button and moves off it; then, the server having set MaxActivationDistance to 1 ("the player's Character must
-- be within the MaxActivationDistance of the detector"), it moves onto it and clicks again. After each step the client lists the
-- events it heard, in order, and whether the player each passed is its own ("playerWhoClicked: The Player who clicked on the parent
-- of a ClickDetector").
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
local function Reach()
	return (Root.Position - Part.Position).Magnitude <= 32
end
local Near = Reach()
P.meet("made")
for _, Step in STEPS do
	if Step == "out of reach" then
		Detector.MaxActivationDistance = 1
		P.meet("far")
	end
	P.meet(Step)
end
print("in reach of the part at the start " .. tostring(Near) .. ", at the end " .. tostring(Reach()))
P.meet("done")
--- client
local Player = P.player()
P.meet("made")
local Part = workspace:WaitForChild("ClickTarget", 10)
local Detector = Part:WaitForChild("ClickDetector", 10)
local Heard = Listen(Detector, Player)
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
for Index, Step in STEPS do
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
	print(Index .. " " .. Step .. ": " .. Heard())
	P.meet(Step)
end
P.meet("done")
