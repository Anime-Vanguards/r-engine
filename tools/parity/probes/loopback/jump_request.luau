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
local Log, Fires, FrameCount = {}, 0, 0
local On = false
UIS.JumpRequest:Connect(function(...)
	Fires += 1
	if On and #Log < 40 then table.insert(Log, "jump" .. select("#", ...)) end
end)
UIS.InputBegan:Connect(function(Object, Processed)
	if Object.KeyCode == Enum.KeyCode.Space then On = true table.insert(Log, "began " .. tostring(Processed)) end
end)
UIS.InputEnded:Connect(function(Object)
	if Object.KeyCode == Enum.KeyCode.Space then table.insert(Log, "ended") end
end)
for _, Name in { "PreRender", "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
	RunService[Name]:Connect(function()
		if Name == "Heartbeat" then FrameCount += 1 end
		if On and #Log < 40 then table.insert(Log, Name) end
	end)
end
local Requests = 0
local function Request(Fields)
	-- (Context is r-engine's harness alone, which has no keyboard: nothing is pressed there, nor waited for)
	if Context then
		return
	end
	Requests += 1
	local Folder = Instance.new("Folder")
	Folder.Name = "ParityKey\t" .. Requests .. "\t" .. Fields
	Folder.Parent = game:GetService("ReplicatedStorage")
	local Deadline = os.clock() + 20
	while Folder.Name ~= "ParityKeyDone" and os.clock() < Deadline do
		task.wait()
	end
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
	Fires, FrameCount, On = 0, 0, false
end
local function Show(Step)
	print(`{Step}: fires {if Fires == 0 then "none" elseif Fires == 1 then "once" else "more than once"}, a frame {string.format("%.1f", if FrameCount > 0 then Fires / FrameCount else 0)}`)
end
for _, Step in STEPS do
	Start()
	if Step == "tap" then
		Request("press\tSpace")
		Frames(5)
		Show(Step)
		print("order " .. table.concat(Log, ","))
	elseif Step == "hold" then
		Request("down\tSpace")
		Frames(3)
		Fires, FrameCount = 0, 0
		Frames(60)
		Show("held, 3 frames on")
		Request("up\tSpace")
		Frames(5)
		Fires = 0
		Frames(10)
		Show("released")
	elseif Step == "sunk" then
		CAS:BindActionAtPriority("Sink", function() return Enum.ContextActionResult.Sink end, false, 100000, Enum.KeyCode.Space)
		Request("press\tSpace")
		Frames(5)
		CAS:UnbindAction("Sink")
		Show(Step)
	elseif Step == "typed" then
		local Gui = Instance.new("ScreenGui")
		local Box = Instance.new("TextBox")
		Box.Size = UDim2.fromOffset(200, 50)
		Box.Parent = Gui
		Gui.Parent = Player.PlayerGui
		Box:CaptureFocus()
		Frames(3)
		Request("press\tSpace")
		Frames(5)
		Show(Step)
		Gui:Destroy()
	elseif Step == "jump property" then
		Humanoid.Jump = true
		Frames(5)
		Show(Step)
	elseif Step == "jump property off" then
		Humanoid.Jump = false
		Frames(5)
		Show(Step)
	elseif Step == "no character" then
		Player.Character = nil
		Request("press\tSpace")
		Frames(5)
		Show(Step)
		Player.Character = Character
	elseif Step == "platform stand" then
		Humanoid.PlatformStand = true
		Frames(3)
		Request("press\tSpace")
		Frames(5)
		Humanoid.PlatformStand = false
		Show(Step)
	else
		Humanoid:SetStateEnabled(Enum.HumanoidStateType.Jumping, false)
		Request("press\tSpace")
		Frames(5)
		Show(Step)
	end
end
P.meet("done")
