-- TextBounds of a wrapped TextLabel (Legacy, size 18, 120 wide) whose text wraps over several lines, in boxes 24, 27, 54, 60 and
-- 200 tall, with the label's ClipsDescendants off and on: whether TextBounds counts only the lines that fit the box (at least
-- one) or every line. A client lays it out in PlayerGui, a server in a ScreenGui in StarterGui.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
P.sync()
local Parent = if RunService:IsServer() then game:GetService("StarterGui") else Players.LocalPlayer:WaitForChild("PlayerGui")
local Gui = Instance.new("ScreenGui")
Gui.Parent = Parent
local Label = Instance.new("TextLabel")
Label.Font = Enum.Font.Legacy
Label.TextSize = 18
Label.TextWrapped = true
Label.TextXAlignment = Enum.TextXAlignment.Left
Label.TextYAlignment = Enum.TextYAlignment.Top
Label.Text = "The quick brown fox jumps over the lazy dog"
Label.Size = UDim2.fromOffset(120, 24)
Label.Parent = Gui
local function V(Value)
	return P.f32s(Value.X, Value.Y)
end
for _, Clips in { false, true } do
	Label.ClipsDescendants = Clips
	for _, Height in { 24, 27, 54, 60, 200 } do
		Label.Size = UDim2.fromOffset(120, Height)
		task.wait()
		task.wait()
		print(`clips {Clips} height {Height}: TextBounds {V(Label.TextBounds)} TextFits {Label.TextFits} AbsoluteSize {V(Label.AbsoluteSize)}`)
	end
end
