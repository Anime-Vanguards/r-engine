-- Client input for a paired run with "keys". Let the probe use the recorder's request protocol
-- unchanged. Keep Context.Key here and give the probe the same environment as in the recording.
local Key = Context.Key
local Context = nil
local Input = game:GetService("UserInputService")
local Heartbeat = game:GetService("RunService").Heartbeat

-- A paired recording services its first requests about a second into play, then each
-- round trip takes a few frames (Studio 0.751, keyboard_focus_lifetime and
-- keyboard_request_frames). Start that clock on the first spawn when joining with
-- auto-load: an offline appearance can itself take two seconds. Later deaths don't
-- stop input. A game with auto-load off can use the keyboard before spawning.
local Players = game:GetService("Players")
local Player = Players.LocalPlayer
local Ready
local function Start()
	Ready = time() + 1
end
if Player.Character or not Players.CharacterAutoLoads then
	Start()
else
	Player.CharacterAdded:Once(Start)
end

-- A text commit is independent of the physical keys. Only an editable box with a caret takes it.
-- CursorPosition and SelectionStart are one-based byte offsets (textbox_no_caret).
local function TypeText(Text)
	local Box = Input:GetFocusedTextBox()
	if not Box or not Box.TextEditable or Text == "" then return end
	local Cursor, Start = Box.CursorPosition, Box.SelectionStart
	if Cursor < 1 then return end
	if Start < 1 then Start = Cursor end
	local Left, Right = math.min(Cursor, Start), math.max(Cursor, Start)
	Box.Text = Box.Text:sub(1, Left - 1) .. Text .. Box.Text:sub(Right)
	Box.CursorPosition, Box.SelectionStart = Left + #Text, -1
end

game:GetService("ReplicatedStorage").ChildAdded:Connect(function(Request)
	local Action, Value = Request.Name:match("^ParityKey\t%d+\t(%a+)\t(.*)$")
	if not Action or not Request:IsA("Folder") then return end
	while not Ready and Players.CharacterAutoLoads and Request.Parent do task.wait() end
	if Ready and time() < Ready then task.wait(Ready - time()) end
	-- Deliver between Heartbeat and the controls' render step, just as a recorded
	-- press reaches InputBegan, JumpRequest and then PreRender in that order.
	task.wait()
	Heartbeat:Wait()
	if not Request.Parent then return end
	if Action == "text" then
		TypeText(Value)
	elseif Action == "press" then
		Key(Enum.KeyCode[Value], true)
		Heartbeat:Wait()
		Key(Enum.KeyCode[Value], false)
	elseif Action == "down" or Action == "up" then
		Key(Enum.KeyCode[Value], Action == "down")
	else
		error("Unknown keyboard action " .. Action)
	end
	task.wait()
	task.wait()
	Request.Name = "ParityKeyDone"
end)
