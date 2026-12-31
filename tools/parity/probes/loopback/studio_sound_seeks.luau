-- parity: loopback
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound:Stop, Sound:Pause, Sound:Resume, Sound.Playing, Sound.TimePosition, Sound.DidLoop
-- A loaded Sound that the server moves while it plays: whether the client's copy goes there too, and what its loops count from. Both
-- sides note what their own Sound fired after each step, and where the long one plays then (halves of a second, rounded down)
local LONG = {
	{ "Play", function(S) S:Play() end },
	{ "Play again", function(S) S:Play() end },
	{ "TimePosition 3", function(S) S.TimePosition = 3 end },
	{ "TimePosition 3 again", function(S) S.TimePosition = 3 end },
	{ "Play from there", function(S) S:Play() end },
	{ "Stop", function(S) S:Stop() end },
	{ "Play after it", function(S) S:Play() end },
}
local LOOPED = {
	{ "Play", function(S) S:Play() end },
	{ "Play again", function(S) S:Play() end },
	{ "TimePosition 0", function(S) S.TimePosition = 0 end },
	{ "Pause", function(S) S:Pause() end },
	{ "Resume from 0", function(S) S.TimePosition = 0 S:Resume() end },
	{ "Pause again", function(S) S:Pause() end },
	{ "Play from 0", function(S) S.TimePosition = 0 S:Play() end },
	{ "Stop", function(S) S:Stop() end },
	{ "Playing on after it", function(S) S.Playing = true end },
	{ "Stop again", function(S) S:Stop() end },
	{ "Play after it", function(S) S:Play() end },
}
-- (seconds long: 10, and 0.68 at half speed. The last number is a step's length: the looped one's ends halfway through its third turn.
-- An attribute written before each step tells the client where the last one ends. A place is read 0.75 seconds in, between two halves
-- of a second)
local SOUNDS = {
	{ "long", "rbxasset://sounds/action_falling.ogg", LONG, 1 },
	{ "looped", "rbxasset://sounds/action_jump.mp3", LOOPED, 1.7 },
}
local function Hear(S)
	local Log = {}
	for _, Name in { "Played", "Paused", "Resumed", "Stopped", "Ended" } do
		S[Name]:Connect(function()
			table.insert(Log, Name)
		end)
	end
	S.DidLoop:Connect(function(_, Count)
		table.insert(Log, `DidLoop {Count}`)
	end)
	S.Changed:Connect(function(Name)
		table.insert(Log, `{Name}={P.num(tonumber(S[Name]) or (if S[Name] then 1 else 0))}`)
	end)
	return Log
end
local function Follow(Act)
	for _, Each in SOUNDS do
		local S = workspace:WaitForChild(Each[1])
		if not S.IsLoaded then
			S.Loaded:Wait()
		end
		local Log, Now = Hear(S), nil
		P.meet(`{Each[1]} loaded`)
		for Index = 1, #Each[3] + 1 do
			while not Act and S:GetAttribute("Step") ~= Index do
				S.AttributeChanged:Wait()
			end
			if Now then
				print(`{Each[1]}, {Each[3][Index - 1][1]}: {if #Log == 0 then "nothing" else table.concat(Log, " ")} | {Now}`)
				table.clear(Log)
			end
			if Act then
				S:SetAttribute("Step", Index)
			end
			if Index > #Each[3] then
				break
			end
			if Act then
				Each[3][Index][2](S)
			end
			task.wait(0.75)
			Now = if S.Looped then tostring(S.Playing) else `{S.Playing} {P.num(math.floor(S.TimePosition * 2) / 2)}`
			if Act then
				task.wait(Each[4] - 0.75)
			end
		end
		P.meet(`{Each[1]} done`)
	end
end
--- server
for _, Each in SOUNDS do
	local S = Instance.new("Sound")
	S.Name, S.SoundId, S.Looped, S.PlaybackSpeed, S.Volume = Each[1], Each[2], Each[1] == "looped", if Each[1] == "looped" then 0.5 else 1, 0.05
	S.Parent = workspace
end
P.meet("made")
Follow(true)
--- client
P.meet("made")
Follow(false)
