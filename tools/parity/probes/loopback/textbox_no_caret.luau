-- parity: loopback keys
-- A focused TextBox whose CursorPosition a script sets to -1: whether it stays focused, and what the keys and typed text do then. Each case
-- has a box of its own, focused before the write (the first case, a caret in the text, is the control).
--- server
P.player()
P.meet("done")
print("server done")
--- client
local UIS = game:GetService("UserInputService")
local Player = P.player()
local Gui = Instance.new("ScreenGui")
Gui.Parent = Player.PlayerGui
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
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
Frames(60)
for _, Case in {
	{ 2, -1, "text X" }, { -1, -1, "text X" }, { -1, -1, "Delete" }, { -1, -1, "Backspace" }, { -1, -1, "Left" },
	{ -1, 2, "text X" }, { -1, 2, "Delete" }, { 2, 9, "Delete" }, { 3, -5, "Delete" },
} do
	local Box = Instance.new("TextBox")
	Box.Size = UDim2.fromOffset(300, 50)
	Box.ClearTextOnFocus = false
	Box.Text = "abc"
	Box.Parent = Gui
	local Lost = 0
	Box.FocusLost:Connect(function() Lost += 1 end)
	local function At()
		return `"{Box.Text}" {Box.CursorPosition} {Box.SelectionStart} focused {Box:IsFocused()} {UIS:GetFocusedTextBox() == Box} lost {Lost}`
	end
	Frames(3)
	Box:CaptureFocus()
	local Deadline = os.clock() + 3
	repeat task.wait() until (Box:IsFocused() and Box.CursorPosition == 4) or os.clock() > Deadline
	local Before = At()
	Box.CursorPosition = Case[1]
	Box.SelectionStart = Case[2]
	local Set = At()
	Frames(3)
	local Later = At()
	Request(if Case[3] == "text X" then "text\tX" else "press\t" .. Case[3])
	Frames(3)
	print(`{Case[1]} {Case[2]} {Case[3]}: before {Before} | set {Set} | later {Later} | key {At()}`)
	Box:ReleaseFocus()
	Frames(3)
	Box:Destroy()
end
P.meet("done")
Gui:Destroy()
