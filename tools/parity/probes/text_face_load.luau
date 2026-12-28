-- A TextLabel whose face the engine has not loaded yet, in a newly started Studio's play test: the label's TextBounds after
-- 1, 2, 5, 30 and 120 frames, after its text changes, then a second label, for Legacy (a face a session starts with) and
-- Michroma (one nothing has loaded). A server lays the Michroma label out in SourceSans until its text changes; the load
-- it starts is done for the second label (text_measure::laid_out_loading). A ScreenGui in StarterGui on a server,
-- PlayerGui on a client. A client loads the face while frames pass, at a moment of its own, and a label it hasn't laid out yet is 0
-- wide, so its lines say what does not depend on that moment: that each reading of a label laid out is the face's own bounds or
-- SourceSans's, and what a label, its changed text and a second label measure once the face is there.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local TextService = game:GetService("TextService")
local Parent = if RunService:IsServer() then game:GetService("StarterGui") else Players.LocalPlayer:WaitForChild("PlayerGui")
local Gui = Instance.new("ScreenGui")
if not RunService:IsServer() then
	-- (a character that spawns during the probe would take the screen away, and no label made after that is laid out)
	Gui.ResetOnSpawn = false
end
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
if not RunService:IsServer() then
	-- waits until the label is laid out and has read the same for a second and 20 frames (100 s at most for the whole probe)
	local From = os.clock()
	local function Settle(New)
		local Was, Since, Frames = "", os.clock(), 0
		while os.clock() - From < 100 do
			task.wait()
			local Now = Read(New)
			if Now ~= Was or New.TextBounds.X == 0 then
				Was, Since, Frames = Now, os.clock(), 0
			else
				Frames += 1
			end
			if Frames >= 20 and os.clock() - Since > 1 then
				return
			end
		end
	end
	local Plain = Label(Font.fromEnum(Enum.Font.SourceSans))
	Settle(Plain)
	local Stand = Read(Plain)
	print(`SourceSans label: {Stand}`)
	for _, Case in { { "Legacy", Font.fromEnum(Enum.Font.Legacy) }, { "Michroma", Font.new("rbxasset://fonts/families/Michroma.json") } } do
		local Name, Face = Case[1], Case[2]
		local New = Label(Face)
		local Seen = {}
		for _ = 1, 60 do
			task.wait()
			if New.TextBounds.X > 0 and New.TextBounds.Y > 0 then
				Seen[Read(New)] = true
			end
		end
		-- (it yields until the face is there)
		local Params = Instance.new("GetTextBoundsParams")
		Params.Font, Params.Size, Params.Width, Params.Text = Face, 18, 120, Pangram
		TextService:GetTextBoundsAsync(Params)
		Settle(New)
		New.Text = Pangram .. "."
		Settle(New)
		local Changed = Read(New)
		New.Text = Pangram
		Settle(New)
		local Own = Read(New)
		Seen[Own], Seen[Stand] = nil, nil
		print(`{Name} label: {Own}, text changed: {Changed}`)
		print(`{Name} readings of neither face: {next(Seen) ~= nil}`)
		local Second = Label(Face)
		Settle(Second)
		print(`{Name} second label: {Read(Second)}`)
	end
	return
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
