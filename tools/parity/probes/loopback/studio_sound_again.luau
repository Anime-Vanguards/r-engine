-- parity: loopback
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound:Stop, Sound:Pause
-- A loaded Sound that the server stops or pauses and plays again in one frame: what each side's fires, and where it plays 0.7 seconds
-- later (halves of a second, rounded down)
local STEPS = {
	{ "Play", function(S) S:Play() end },
	{ "Stop and Play", function(S) S:Stop() S:Play() end },
	{ "Stop and Play again", function(S) S:Stop() S:Play() end },
	{ "Pause and Play", function(S) S:Pause() S:Play() end },
	{ "Stop, Play, Stop and Play", function(S) S:Stop() S:Play() S:Stop() S:Play() end },
	{ "Play and Stop", function(S) S:Play() S:Stop() end },
	{ "Play, Stop and Play", function(S) S:Play() S:Stop() S:Play() end },
	{ "Stop", function(S) S:Stop() end },
}
local function Follow(Act)
	local S = workspace:WaitForChild("Tone")
	if not S.IsLoaded then
		S.Loaded:Wait()
	end
	local Log, Now = {}, nil
	for _, Name in { "Played", "Paused", "Resumed", "Stopped", "Ended" } do
		S[Name]:Connect(function()
			table.insert(Log, Name)
		end)
	end
	P.meet("loaded")
	for Index = 1, #STEPS + 1 do
		while not Act and S:GetAttribute("Step") ~= Index do
			S.AttributeChanged:Wait()
		end
		if Now then
			print(`{STEPS[Index - 1][1]}: {if #Log == 0 then "nothing" else table.concat(Log, " ")} | {Now}`)
			table.clear(Log)
		end
		if Act then
			S:SetAttribute("Step", Index)
		end
		if Index > #STEPS then
			break
		end
		if Act then
			STEPS[Index][2](S)
		end
		task.wait(0.7)
		Now = `{S.Playing} {P.num(math.floor(S.TimePosition * 2) / 2)}`
		task.wait(if Act then 0.3 else 0.1)
	end
	P.meet("done")
end
--- server
local S = Instance.new("Sound")
S.Name, S.SoundId, S.Volume = "Tone", "rbxasset://sounds/action_falling.ogg", 0.05
S.Parent = workspace
P.meet("made")
Follow(true)
--- client
P.meet("made")
Follow(false)
