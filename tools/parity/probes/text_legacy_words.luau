-- Enum.Font.Legacy widths: each word of the pangram text_wrap_bounds wraps, the pangram itself and a space, at TextSize 14,
-- 18 and 24, as an unwrapped TextLabel's TextBounds (a ScreenGui in StarterGui on a server, PlayerGui on a client) and as
-- TextService:GetTextSize gives them.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local TextService = game:GetService("TextService")
local Parent = if RunService:IsServer() then game:GetService("StarterGui") else Players.LocalPlayer:WaitForChild("PlayerGui")
local Gui = Instance.new("ScreenGui")
Gui.Parent = Parent
local Label = Instance.new("TextLabel")
Label.Font = Enum.Font.Legacy
Label.Size = UDim2.fromOffset(2000, 200)
Label.Parent = Gui
local Texts = { "The", "quick", "brown", "fox", "jumps", "over", "the", "lazy", "dog", " ", "a b", "The quick brown fox jumps over the lazy dog" }
for _, Size in { 14, 18, 24 } do
	Label.TextSize = Size
	for _, Text in Texts do
		Label.Text = Text
		task.wait()
		local Bounds = Label.TextBounds
		local Sized = TextService:GetTextSize(Text, Size, Enum.Font.Legacy, Vector2.new(1e6, 1e6))
		print(`size {Size} "{Text}": label {Bounds.X} {Bounds.Y} GetTextSize {Sized.X} {Sized.Y}`)
	end
end
