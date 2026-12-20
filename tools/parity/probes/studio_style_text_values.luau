-- What a TextLabel's Text reads where a StyleRule holds a value that is no string for it: every datatype a rule keeps. The engine's
-- warning, if it gives one, beside it.
local LogService = game:GetService("LogService")
local RunService = game:GetService("RunService")
local Container = if RunService:IsServer() then game:GetService("StarterGui") else game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
local Warned = {}
local Listener = LogService.MessageOut:Connect(function(Message, Kind)
	if Kind == Enum.MessageType.MessageWarning and string.find(Message, "TextRule", 1, true) then
		table.insert(Warned, (string.split(Message, "\n")[1]))
	end
end)
local function Settle()
	for _ = 1, 4 do
		RunService.Heartbeat:Wait()
	end
end
local Gui = Instance.new("ScreenGui")
local Sheet = Instance.new("StyleSheet")
Sheet.Parent = Gui
local Link = Instance.new("StyleLink")
Link.StyleSheet = Sheet
Link.Parent = Gui
local Rule = Instance.new("StyleRule")
Rule.Name = "TextRule"
Rule.Selector = "TextLabel"
Rule.Parent = Sheet
local Label = Instance.new("TextLabel")
Label.Parent = Gui
Gui.Parent = Container
Settle()
print("unstyled", "'" .. Label:GetStyled("Text") .. "'")
for _, Case in {
	{ "string", "abc" },
	{ "number", 1.1 },
	{ "boolean", true },
	{ "Color3", Color3.new(0.1, 0.5, 1) },
	{ "EnumItem", Enum.Material.Wood },
	{ "Vector2", Vector2.new(0.1, 2) },
	{ "Vector3", Vector3.new(0.1, 2, 3) },
	{ "UDim", UDim.new(0.1, 2) },
	{ "UDim2", UDim2.new(0.1, 2, 0.3, 4) },
	{ "Rect", Rect.new(0.1, 2, 3, 4) },
	{ "NumberRange", NumberRange.new(0.1, 2) },
	{ "NumberSequence", NumberSequence.new(0.1, 1) },
	{ "ColorSequence", ColorSequence.new(Color3.new(0.1, 0, 0), Color3.new(0, 1, 0)) },
	{ "Font", Font.fromEnum(Enum.Font.Arial) },
	{ "BrickColor", BrickColor.new("Bright red") },
	{ "CFrame", CFrame.new(0.1, 2, 3) },
	{ "Ray", Ray.new(Vector3.new(0.1, 2, 3), Vector3.new(0, 1, 0)) },
	{ "Region3", Region3.new(Vector3.new(1, 2, 3), Vector3.new(5, 8, 13)) },
	{ "Region3int16", Region3int16.new(Vector3int16.new(1, -2, 3), Vector3int16.new(4, 5, 6)) },
	{ "Vector2int16", Vector2int16.new(1, -2) },
	{ "Vector3int16", Vector3int16.new(1, -2, 3) },
	{ "PhysicalProperties", PhysicalProperties.new(2, 0.25, 0.1, 3, 4) },
	{ "Faces", Faces.new(Enum.NormalId.Right, Enum.NormalId.Front) },
	{ "Axes", Axes.new(Enum.Axis.Z) },
	{ "buffer", buffer.fromstring("abc") },
	{ "TweenInfo", TweenInfo.new(1.5, Enum.EasingStyle.Bounce, Enum.EasingDirection.InOut, 3, true, 0.25) },
} do
	Rule:SetProperties({})
	Settle()
	table.clear(Warned)
	Rule:SetProperties({ Text = Case[2] })
	Settle()
	print(Case[1], "'" .. Label:GetStyled("Text") .. "'", "|", table.concat(Warned, " / "))
end
Listener:Disconnect()
Gui:Destroy()
