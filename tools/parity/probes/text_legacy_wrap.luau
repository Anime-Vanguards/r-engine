-- Enum.Font.Legacy wrapping: a TextLabel's TextBounds with TextWrapped on and off in a box wide enough for one line, in boxes of
-- several widths, with explicit line breaks, and TextService:GetTextSize with a narrow frame, at TextSize 14, 18 and 24; the
-- same for Enum.Font.Arial at 1.5 times the size. A ScreenGui in StarterGui on a server, PlayerGui on a client.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local TextService = game:GetService("TextService")
local Parent = if RunService:IsServer() then game:GetService("StarterGui") else Players.LocalPlayer:WaitForChild("PlayerGui")
local Gui = Instance.new("ScreenGui")
Gui.Parent = Parent
local Label = Instance.new("TextLabel")
Label.TextXAlignment = Enum.TextXAlignment.Left
Label.TextYAlignment = Enum.TextYAlignment.Top
Label.Parent = Gui
local Pangram = "The quick brown fox jumps over the lazy dog"
local function Bounds(Font, Size, Text, Wrapped, Width)
	Label.Font = Font
	Label.TextSize = Size
	Label.Text = Text
	Label.TextWrapped = Wrapped
	Label.Size = UDim2.fromOffset(Width, 1000)
	task.wait()
	task.wait()
	return `{Label.TextBounds.X} {Label.TextBounds.Y}`
end
for _, Case in { { Enum.Font.Legacy, 1 }, { Enum.Font.Arial, 1.5 } } do
	local Font, Scale = Case[1], Case[2]
	for _, Base in { 14, 18, 24 } do
		local Size = Base * Scale
		local Tag = `{Font.Name} {Size}`
		for _, Text in { "the lazy dog", "jumps over", Pangram, "The quick\nbrown fox", "the lazy dog\nThe" } do
			local Shown = string.gsub(Text, "\n", "|")
			print(`{Tag} "{Shown}" wide: unwrapped {Bounds(Font, Size, Text, false, 2000)} wrapped {Bounds(Font, Size, Text, true, 2000)}`)
		end
		for _, Width in { 60, 80, 100, 112, 120, 140, 160, 200, 260, 320 } do
			local Sized = TextService:GetTextSize(Pangram, Size, Font, Vector2.new(Width, 1000))
			print(`{Tag} pangram width {Width}: wrapped {Bounds(Font, Size, Pangram, true, Width)} GetTextSize {Sized.X} {Sized.Y}`)
		end
	end
end
