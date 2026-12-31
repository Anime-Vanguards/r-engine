-- parity: loopback keys
-- What a focused TextBox does with a caret or selection start a script put out of its text (CursorPosition -1, 0 and -5, SelectionStart
-- 0, -5 and past the end), as the player types and presses keys. Try every combination on a live screen and on the same
-- controls after respawn has removed them. The time taken to send a key varies between recordings.
--- server
-- Avoid a respawn in the middle of a sequence of key requests. Load once at each boundary.
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Player = P.player()
local function Spawn()
	Player:LoadCharacterWithHumanoidDescription(Instance.new("HumanoidDescription"))
end
Spawn()
P.meet("first")
P.meet("reset")
Spawn()
P.meet("second")
P.meet("done")
print("server done")
--- client
local Player = P.player()
P.meet("first")
local First = Player.Character or Player.CharacterAdded:Wait()
local Gui = Instance.new("ScreenGui")
local Box = Instance.new("TextBox")
Box.Size = UDim2.fromOffset(300, 50)
Box.ClearTextOnFocus = false
Box.Parent = Gui
Gui.Parent = Player:WaitForChild("PlayerGui")
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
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
	assert(Folder.Name == "ParityKeyDone", "no reply for " .. Fields)
	Folder:Destroy()
end
local function At()
	return `"{Box.Text}" {Box.CursorPosition} {Box.SelectionStart}{if Box:IsFocused() then "" else " unfocused"}`
end
Frames(10)
local function Test(Phase)
	for _, Case in {
		{ -1, -1 }, { -5, -1 }, { 0, -1 }, { 3, 0 }, { 3, -5 }, { 2, 9 }, { -1, 2 }, { -1, 0 },
	} do
		for _, Key in { "text X", "Delete", "BackSpace", "Left", "Right", "Home", "End" } do
			Box.Text = "abc"
			Box:CaptureFocus()
			Frames(2)
			Box.CursorPosition = Case[1]
			Box.SelectionStart = Case[2]
			local Set = At()
			Frames(2)
			if Key == "text X" then Request("text\tX") else Request("press\t" .. (if Key == "BackSpace" then "Backspace" else Key)) end
			Frames(2)
			print(`{Phase} cursor {Case[1]} start {Case[2]}: {Set} | {Key} {At()}`)
			Box:ReleaseFocus()
			Frames(2)
		end
	end
end
print("attached", Gui.Parent == Player.PlayerGui)
Test("attached")
print("same", Player.Character == First, Gui.Parent == Player.PlayerGui)
P.meet("reset")
P.meet("second")
local Deadline = os.clock() + 10
while (Gui.Parent or not Player.Character or Player.Character == First) and os.clock() < Deadline do
	task.wait()
end
print("reset", Gui.Parent == nil, Player.Character ~= nil and Player.Character ~= First, Box:IsFocused())
Test("reset")
P.meet("done")
Gui:Destroy()
