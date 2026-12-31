-- parity: loopback keys
-- UserInputService.JumpRequest on a playing client: which presses and writes fire it, how often, and where in the frame.
local STEPS = { "tap", "hold", "sunk", "typed", "jump property", "jump property off", "no character", "platform stand", "disabled state" }
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
--- server
local Player = P.player()
local Character = Player.Character or Player.CharacterAdded:Wait()
local Root = Character:WaitForChild("HumanoidRootPart", 10)
local Floor = Instance.new("Part")
Floor.Name = "JumpFloor"
Floor.Anchored = true
Floor.Size = Vector3.new(200, 4, 200)
Floor.CFrame = CFrame.new(0, 40, 0)
Floor.Parent = workspace
Character:PivotTo(CFrame.new(0, 46, 0))
P.meet("made")
P.meet("done")
print("server done")
--- client
local UIS = game:GetService("UserInputService")
local RunService = game:GetService("RunService")
local CAS = game:GetService("ContextActionService")
local Player = P.player()
P.meet("made")
local Character = Player.Character or Player.CharacterAdded:Wait()
local Humanoid = Character:WaitForChild("Humanoid", 10)
workspace:WaitForChild("JumpFloor", 10)
Frames(60)
print("control scripts " .. tostring(Player.PlayerScripts:FindFirstChild("PlayerModule") ~= nil))
-- Measure a press from InputBegan. The wait for a key acknowledgement includes a variable number
-- of frames. Keep the total across that wait as well as cumulative counts at the next five Heartbeats.
local Log, Counts = {}, {}
local Fires, FrameCount, Presses, Releases = 0, 0, 0, 0
local function DuringPress(Name)
	if Presses > 0 and FrameCount == 0 then table.insert(Log, Name) end
end
Humanoid.Changed:Connect(function(Name)
	if Name == "Jump" then DuringPress("changed") end
end)
Humanoid:GetPropertyChangedSignal("Jump"):Connect(function() DuringPress("property") end)
game.ItemChanged:Connect(function(Object, Name)
	if Object == Humanoid and Name == "Jump" then DuringPress("item") end
end)
local Pressed, First, Arguments
UIS.JumpRequest:Connect(function(...)
	Fires += 1
	First = First or FrameCount
	Arguments = select("#", ...)
	DuringPress("jump" .. Arguments)
end)
UIS.InputBegan:Connect(function(Object, Processed)
	if Object.KeyCode ~= Enum.KeyCode.Space then return end
	Presses += 1
	if Presses == 1 then
		if Fires > 0 then First = "before key" end
		FrameCount = 0
		Pressed = Processed
		table.insert(Log, "began " .. tostring(Processed))
	end
end)
UIS.InputEnded:Connect(function(Object)
	if Object.KeyCode ~= Enum.KeyCode.Space then return end
	Releases += 1
	DuringPress("ended")
end)
-- There can be several renders before one Heartbeat. Record the first occurrence of each phase.
local Phases = {}
for _, Name in { "PreRender", "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
	RunService[Name]:Connect(function()
		if Presses > 0 and FrameCount == 0 and not Phases[Name] then
			Phases[Name] = true
			table.insert(Log, Name)
		end
		if Name == "Heartbeat" then
			FrameCount += 1
			if Presses > 0 and #Counts < 63 then table.insert(Counts, Fires) end
		end
	end)
end
local Requests = 0
local function Request(Fields)
	Requests += 1
	local Folder = Instance.new("Folder")
	Folder.Name = "ParityKey\t" .. Requests .. "\t" .. Fields
	Folder.Parent = game:GetService("ReplicatedStorage")
	local Deadline = os.clock() + 20
	while Folder.Name ~= "ParityKeyDone" and os.clock() < Deadline do
		task.wait()
	end
	assert(Folder.Name == "ParityKeyDone", "Space request timed out")
	Folder:Destroy()
end
local function Settle()
	local Deadline = os.clock() + 4
	repeat task.wait() until Humanoid.FloorMaterial ~= Enum.Material.Air or os.clock() > Deadline
	Frames(10)
end
local function Start()
	Settle()
	table.clear(Log)
	table.clear(Phases)
	table.clear(Counts)
	Fires, FrameCount, Presses, Releases = 0, 0, 0, 0
	Pressed, First, Arguments = nil, nil, nil
end
local function Delivered(Step)
	print(`{Step}: down {Presses} processed {tostring(Pressed)} first {tostring(First)} args {tostring(Arguments)} frames {table.concat(Counts, ",", 1, 5)}`)
end
local function Show(Step, Total, Rate)
	local Which = if Total == 0 then "none" elseif Total == 1 then "once" else "more than once"
	print(`{Step}: fires {Which}, a frame {string.format("%.1f", Rate)}`)
end
local function Tap(Step)
	Request("press\tSpace")
	Frames(5)
	assert(#Counts >= 5, "no Space press")
	Delivered(Step)
	print(`{Step}: up {Releases} total {Fires}`)
	Show(Step, Fires, Counts[5] / 5)
end
for _, Step in STEPS do
	Start()
	if Step == "tap" then
		Tap(Step)
		print("order " .. table.concat(Log, ","))
	elseif Step == "hold" then
		Request("down\tSpace")
		local Deadline = os.clock() + 5
		while #Counts < 63 and os.clock() < Deadline do task.wait() end
		assert(#Counts == 63, "held Space never reached the client")
		Delivered(Step)
		local Held = Counts[63] - Counts[3]
		Show("held, 3 frames on", Held, Held / 60)
		print("hold count", Held)
		Request("up\tSpace")
		Frames(5)
		Fires, FrameCount = 0, 0
		print("hold up", Releases)
		Frames(10)
		Show("released", Fires, Fires / FrameCount)
	elseif Step == "sunk" then
		CAS:BindActionAtPriority("Sink", function() return Enum.ContextActionResult.Sink end, false, 100000, Enum.KeyCode.Space)
		Tap(Step)
		CAS:UnbindAction("Sink")
	elseif Step == "typed" then
		local Gui = Instance.new("ScreenGui")
		local Box = Instance.new("TextBox")
		Box.Size = UDim2.fromOffset(200, 50)
		Box.Parent = Gui
		Gui.Parent = Player.PlayerGui
		Box:CaptureFocus()
		Frames(3)
		Tap(Step)
		Gui:Destroy()
	elseif Step == "jump property" then
		Humanoid.Jump = true
		Frames(5)
		Show(Step, Fires, Fires / FrameCount)
	elseif Step == "jump property off" then
		Humanoid.Jump = false
		Frames(5)
		Show(Step, Fires, Fires / FrameCount)
	elseif Step == "no character" then
		Player.Character = nil
		Tap(Step)
		Player.Character = Character
	elseif Step == "platform stand" then
		Humanoid.PlatformStand = true
		Frames(3)
		Tap(Step)
		Humanoid.PlatformStand = false
	else
		Humanoid:SetStateEnabled(Enum.HumanoidStateType.Jumping, false)
		Tap(Step)
	end
end
P.meet("done")
