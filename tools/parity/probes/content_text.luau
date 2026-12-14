-- TextLabel / TextButton / TextBox ContentText: what it reads after Text and RichText change (at once, in the same frame,
-- loose and in a ScreenGui), whether its Changed and GetPropertyChangedSignal fire and in what order beside Text's (a Text that
-- shows the same too, a reset Text), and what rich markup leaves of it: entities, <br />, nested tags, malformed markup, empty text; a
-- TextBox's PlaceholderText and a focused TextBox.
local Players = game:GetService("Players")
P.sync()
local function Q(Text)
	return '"' .. P.text(Text) .. '"'
end

-- Defaults, loose and parented
for _, ClassName in { "TextLabel", "TextButton", "TextBox" } do
	local Object = Instance.new(ClassName)
	print("default", ClassName, Q(Object.Text), Q(Object.ContentText), tostring(Object.RichText))
end

-- Reads right after a write, loose
for _, ClassName in { "TextLabel", "TextButton", "TextBox" } do
	local Object = Instance.new(ClassName)
	Object.Text = "<b>A</b>W"
	local Plain = Object.ContentText
	Object.RichText = true
	local Rich = Object.ContentText
	Object.Text = "x &lt; y"
	local Escaped = Object.ContentText
	Object.RichText = false
	print("loose", ClassName, Q(Plain), Q(Rich), Q(Escaped), Q(Object.ContentText))
end

local Gui = Instance.new("ScreenGui")
Gui.Name = "ParityContentText"
Gui.ResetOnSpawn = false
-- (a client's PlayerGui; a server's Workspace, which needs no player)
Gui.Parent = if Players.LocalPlayer then Players.LocalPlayer:WaitForChild("PlayerGui") else workspace

-- Signals: Changed and GetPropertyChangedSignal("ContentText") against Text's, in a frame
for _, ClassName in { "TextLabel", "TextButton", "TextBox" } do
	local Object = Instance.new(ClassName)
	Object.Parent = Gui
	P.sync()
	local Log = {}
	local Changed = Object.Changed:Connect(function(Name)
		if Name == "Text" or Name == "ContentText" or Name == "RichText" then
			table.insert(Log, "C:" .. Name .. "=" .. Q(Object.ContentText))
		end
	end)
	local Signal = Object:GetPropertyChangedSignal("ContentText"):Connect(function()
		table.insert(Log, "S:" .. Q(Object.ContentText))
	end)
	Object.Text = "<i>Hi</i>"
	table.insert(Log, "after Text " .. Q(Object.ContentText))
	Object.RichText = true
	table.insert(Log, "after RichText " .. Q(Object.ContentText))
	Object.Text = "<i>Hi</i>"
	table.insert(Log, "same Text " .. Q(Object.ContentText))
	P.sync()
	table.insert(Log, "|")
	Object.Text = "<i>Hi</i> "
	Object.Text = "<i>Hi</i>"
	P.sync()
	table.insert(Log, "|")
	Object.Text = "<u>Hi</u>"
	P.sync()
	table.insert(Log, "|")
	Object.Text = "<b>Hi</b>"
	P.sync()
	table.insert(Log, "|")
	Object:ResetPropertyToDefault("Text")
	P.sync()
	table.insert(Log, "|")
	Object.Text = "<b>Hi</b>"
	P.sync()
	table.insert(Log, "|")
	Object.RichText = false
	P.sync()
	Changed:Disconnect()
	Signal:Disconnect()
	print("signals", ClassName, table.concat(Log, " "))
	Object:Destroy()
end

-- Markup
local Label = Instance.new("TextLabel")
Label.RichText = true
Label.Parent = Gui
local Cases = {
	"", " ", "plain", "<b>A</b>", "<b><i>A</i>W</b>", "<font color=\"#FF0000\" size=\"30\">A</font>W",
	"A<br />W", "A<br/>W", "A<br>W", "A\nW", "&lt;b&gt;", "&amp;amp;", "&quot;&apos;", "&#66;&#x42;", "a & b", "a < b", "a > b",
	"<b>A", "A</b>", "<b>A<i>W</b></i>", "<B>A</B>", "<foo>A</foo>", "<!--x-->A", "<uc>av</uc>", "<sc>av</sc>",
	"<stroke color=\"#000\" thickness=\"2\">A</stroke>", "<mark color=\"#FF0\">A</mark>", "<font face=\"Arial\">A</font>",
	"<font face=\"Nope\">A</font>", "<font size=\"x\">A</font>", "\t<b>A</b>\t",
}
for Index, Source in Cases do
	Label.Text = Source
	local Rich = Label.ContentText
	Label.RichText = false
	local Plain = Label.ContentText
	Label.RichText = true
	print("markup", Index, Q(Source), Q(Rich), Q(Plain))
end

-- TextBox: PlaceholderText, ClearTextOnFocus, a focused box
local Box = Instance.new("TextBox")
Box.Size = UDim2.fromOffset(200, 50)
Box.Text = ""
Box.PlaceholderText = "<b>hint</b>"
Box.RichText = true
Box.Parent = Gui
print("placeholder", Q(Box.ContentText))
Box.Text = "<b>A</b>W"
Box.ClearTextOnFocus = false
P.sync()
local Focused = pcall(function()
	Box:CaptureFocus()
end)
P.sync()
print("focused", tostring(Focused), tostring(Box:IsFocused()), Q(Box.ContentText))
Box.Text = "<i>B</i>"
print("focused write", Q(Box.ContentText))
Box:ReleaseFocus()
P.sync()
print("released", Q(Box.ContentText))

-- Leaving the DataModel
Label.Text = "<b>Out</b>"
Label.Parent = nil
Label.Text = "<i>Gone</i>"
print("unparented", Q(Label.ContentText))
Gui:Destroy()
