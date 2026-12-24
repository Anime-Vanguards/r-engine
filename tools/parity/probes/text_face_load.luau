-- A TextLabel whose face the engine has not loaded yet, in a newly started Studio's play test: the label's TextBounds after
-- 1, 2, 5, 30 and 120 frames, after its text changes, then a second label, for Legacy (a face a session starts with) and
-- Michroma (one nothing has loaded). A server lays the Michroma label out in SourceSans until its text changes; the load
-- it starts is done for the second label (text_measure::laid_out_loading). A ScreenGui in StarterGui on a server,
-- PlayerGui on a client; only a server's run is recorded.
-- not measured (recording-unclear): A client stops laying out its labels at another moment in each recording, so only 6 of its 15 lines repeat.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local TextService = game:GetService("TextService")
local Parent = if RunService:IsServer() then game:GetService("StarterGui") else Players.LocalPlayer:WaitForChild("PlayerGui")
local Gui = Instance.new("ScreenGui")
Gui.Parent = Parent
local Pangram = "The quick brown fox jumps over the lazy dog"
local function Label(Face)
	local New = Instance.new("TextLabel")
	New.FontFace = Face
	New.TextSize = 18
	New.TextWrapped = true
	New.Text = Pangram
	New.Size = UDim2.fromOffset(120, 200)
	New.Parent = Gui
	return New
end
local function Read(New)
	return `{New.TextBounds.X} {New.TextBounds.Y} fits {New.TextFits}`
end
for _, Case in { { "Legacy", Font.fromEnum(Enum.Font.Legacy) }, { "Michroma", Font.new("rbxasset://fonts/families/Michroma.json") } } do
	local Name, Face = Case[1], Case[2]
	local New = Label(Face)
	local Done = 0
	for _, Frames in { 1, 2, 5, 30, 120 } do
		while Done < Frames do
			task.wait()
			Done += 1
		end
		print(`{Name} label after {Frames} frames: {Read(New)}`)
	end
	New.Text = Pangram .. "."
	task.wait()
	task.wait()
	print(`{Name} label, text changed: {Read(New)}`)
	if Name == "Legacy" then
		local Sized = TextService:GetTextSize(Pangram, 18, Enum.Font.Legacy, Vector2.new(120, 1000))
		print(`Legacy GetTextSize after: {Sized.X} {Sized.Y}`)
	end
	local Second = Label(Face)
	task.wait()
	task.wait()
	print(`{Name} second label: {Read(Second)}`)
end
