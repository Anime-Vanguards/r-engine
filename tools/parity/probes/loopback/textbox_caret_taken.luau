-- parity: loopback
-- A focused TextBox whose caret a script takes away (CursorPosition -1), without a key: what IsFocused and GetFocusedTextBox say and
-- which focus events fire, at once and frames later, as the script then puts the caret back, captures the focus again, releases it,
-- gives it to another box, or changes the text; and where a caret and a selection start out of the text are put.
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
local Log = {}
local function Made(Name)
	local Box = Instance.new("TextBox")
	Box.Name = Name
	Box.Size = UDim2.fromOffset(300, 50)
	Box.ClearTextOnFocus = false
	Box.Text = "abc"
	Box.Parent = Gui
	Box.Focused:Connect(function() table.insert(Log, Name .. " Focused") end)
	Box.FocusLost:Connect(function(Entered) table.insert(Log, Name .. " FocusLost " .. tostring(Entered)) end)
	return Box
end
UIS.TextBoxFocused:Connect(function(Box) table.insert(Log, "service Focused " .. Box.Name) end)
UIS.TextBoxFocusReleased:Connect(function(Box) table.insert(Log, "service Released " .. Box.Name) end)
local function Case(Name, Take, Then)
	local Box = Made("Box")
	local Other = Made("Other")
	Frames(3)
	Box:CaptureFocus()
	Frames(5)
	table.clear(Log)
	local function At()
		local Found = UIS:GetFocusedTextBox()
		return `{Box.Text} {Box.CursorPosition} {Box.SelectionStart} {Box:IsFocused()} {if Found then Found.Name else "none"}`
	end
	local Before = At()
	Take(Box)
	local Taken = At()
	Frames(3)
	table.insert(Log, "then")
	Then(Box, Other)
	local Now = At()
	Frames(3)
	print(`{Name}: before {Before} | taken {Taken} | then {Now} | later {At()} | {table.concat(Log, ", ")}`)
	Box:ReleaseFocus()
	Other:ReleaseFocus()
	Frames(3)
	Box:Destroy()
	Other:Destroy()
	Frames(3)
end
local function Caret(Box)
	Box.CursorPosition = -1
end
Case("nothing", Caret, function() end)
Case("caret back", Caret, function(Box) Box.CursorPosition = 2 end)
Case("caret at 0", Caret, function(Box) Box.CursorPosition = 0 end)
Case("captured again", Caret, function(Box) Box:CaptureFocus() end)
Case("released", Caret, function(Box) Box:ReleaseFocus() end)
Case("released, submitted", Caret, function(Box) Box:ReleaseFocus(true) end)
Case("another box", Caret, function(_, Other) Other:CaptureFocus() end)
Case("text changed", Caret, function(Box) Box.Text = "abcdef" end)
Case("selection start", Caret, function(Box) Box.SelectionStart = 2 end)
Case("out of the text", function(Box)
	Box.CursorPosition = -5
	Box.SelectionStart = 9
end, function(Box)
	Box.CursorPosition = 50
	Box.SelectionStart = 0
end)
P.meet("done")
Gui:Destroy()
