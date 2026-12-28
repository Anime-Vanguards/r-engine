-- parity: loopback keys
-- What a focused TextBox does with a caret or selection start a script put out of its text (CursorPosition -1, 0 and -5, SelectionStart
-- 0, -5 and past the end), as the player types and presses keys.
--- server
P.player()
P.meet("done")
print("server done")
--- client
local Player = P.player()
local Gui = Instance.new("ScreenGui")
local Box = Instance.new("TextBox")
Box.Size = UDim2.fromOffset(300, 50)
Box.ClearTextOnFocus = false
Box.Parent = Gui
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
local function At()
	return `"{Box.Text}" {Box.CursorPosition} {Box.SelectionStart}{if Box:IsFocused() then "" else " unfocused"}`
end
Frames(10)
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
		print(`cursor {Case[1]} start {Case[2]}: {Set} | {Key} {At()}`)
		Box:ReleaseFocus()
		Frames(2)
	end
end
P.meet("done")
Gui:Destroy()
