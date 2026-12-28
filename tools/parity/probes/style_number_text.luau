-- Text as a StyleRule's value for an int property (ZIndex) and a float one (Rotation): which texts read as numbers, and what the
-- others warn of. Each text has a frame and a rule of its own; Sentinel's LayoutOrder shows that the pass is over.
local Players = game:GetService("Players")
local LP = Players.LocalPlayer
local Root = if LP then LP:WaitForChild("PlayerGui") else workspace
local Gui = Instance.new("ScreenGui")
Gui.Name = "G"
local Sheet = Instance.new("StyleSheet")
Sheet.Parent = Gui
local Link = Instance.new("StyleLink")
Link.StyleSheet = Sheet
Link.Parent = Gui
local Sentinel = Instance.new("Frame")
Sentinel.Name = "Sentinel"
Sentinel.Parent = Gui
local SentinelSheet = Instance.new("StyleSheet")
SentinelSheet.Parent = Sentinel
local SentinelLink = Instance.new("StyleLink")
SentinelLink.StyleSheet = SentinelSheet
SentinelLink.Parent = Sentinel
local SentinelRule = Instance.new("StyleRule")
SentinelRule.Selector = "#Sentinel"
SentinelRule.Parent = SentinelSheet
local Tick = 0
local function Settle()
	Tick += 1
	SentinelRule:SetProperty("LayoutOrder", Tick)
	local Frames = 0
	repeat
		task.wait()
		Frames += 1
	until Sentinel:GetStyled("LayoutOrder") == Tick or Frames > 30
end
Gui.Parent = Root
local Warned = {}
game:GetService("LogService").MessageOut:Connect(function(Message)
	local Rule = string.match(Message, "from '(R%d+)'")
	if Rule then Warned[Rule] = string.gsub(string.split(Message, "\n")[1], "from '.-'", "from the rule") end
end)
local Texts = {
	"7", "-7", "+7", " 7", "7 ", " +7 ", "7.5", "1e1", ".5", "7.", "7x", "0x7", "-0x7", "+0x7", "0X1F", " 0x7 ", "0x", "0x1.8", "0x1p3",
	"--7", "+-7", "-+7", "++7", "0x+7", "0x-7", "-0x-7", "- 7", "1e+1", "1e-1", "1e+-1", "", " ", "nan", "inf", "true",
}
local Made = {}
for _, Name in { "ZIndex", "Rotation" } do
	for _, Text in Texts do
		local Id = `R{#Made + 1}`
		local Frame = Instance.new("Frame")
		Frame.Name = Id
		Frame.Parent = Gui
		local Rule = Instance.new("StyleRule")
		Rule.Name = Id
		Rule.Selector = "#" .. Id
		Rule:SetProperty(Name, Text)
		Rule.Parent = Sheet
		table.insert(Made, { Name, Text, Id, Frame })
	end
	Settle()
	Settle()
	Settle()
end
for _, Case in Made do
	print(`{Case[1]} "{Case[2]}" {tostring(Case[4]:GetStyled(Case[1]))} | {Warned[Case[3]] or ""}`)
end
Gui:Destroy()
