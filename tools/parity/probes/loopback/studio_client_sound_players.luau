-- parity: loopback clients=2 seconds=60
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound:Pause, Sound:Resume, Sound:Stop, Sound.Playing, Sound.TimePosition
-- Three Sounds of the server's, one played by the first player, one by the second and one by the server: what each side's own copy fires
-- and reads after each step. No asset (an empty SoundId), so no playhead moves. Two writes of one property in a frame are the players'
-- alone: what a client hears of a server's own is another matter.
local STEPS = {
	{ "Playing on", function(S) S.Playing = true end },
	{ "Playing off", function(S) S.Playing = false end },
	{ "TimePosition 3", function(S) S.TimePosition = 3 end },
	{ "TimePosition 4 and 5 in a frame", function(S) S.TimePosition = 4 S.TimePosition = 5 end, "players" },
	{ "Play", function(S) S:Play() end },
	{ "TimePosition 2", function(S) S.TimePosition = 2 end },
	{ "Pause", function(S) S:Pause() end },
	{ "Resume", function(S) S:Resume() end },
	{ "Stop", function(S) S:Stop() end },
	{ "Play and Stop in a frame", function(S) S:Play() S:Stop() end, "players" },
	{ "Play and TimePosition 6 in a frame", function(S) S:Play() S.TimePosition = 6 end },
	{ "Volume 2", function(S) S.Volume = 2 end },
}
local WHO = { "first", "second", "server" }
local function Hear(S)
	local Log = {}
	for _, Name in { "Played", "Paused", "Resumed", "Stopped", "Ended" } do
		S[Name]:Connect(function()
			table.insert(Log, Name)
		end)
	end
	S.Changed:Connect(function(Name)
		table.insert(Log, `{Name}={P.num(tonumber(S[Name]) or (if S[Name] then 1 else 0))}`)
	end)
	return function(What)
		print(`the {S.Name}'s, {What}: {if #Log == 0 then "nothing" else table.concat(Log, " ")} | {S.Playing} {P.num(S.TimePosition)} {S.Volume}`)
		table.clear(Log)
	end
end
--- server
P.players()
local Sounds = {}
for _, Who in WHO do
	local S = Instance.new("Sound")
	S.Name = Who
	S.Parent = workspace
	Sounds[Who] = S
end
P.meet("made")
for _, Who in WHO do
	local S = Sounds[Who]
	local Say = Hear(S)
	for Index, Step in STEPS do
		if Who == "server" and Step[3] == "players" then
			continue
		end
		P.meet(`{Who} {Index}`)
		if Who == "server" then
			Step[2](S)
		end
		P.meet(`{Who} {Index} done`)
		task.wait(0.2)
		P.meet(`{Who} {Index} said`)
		Say(Step[1])
	end
end
P.meet("end")
--- client
P.players()
P.meet("made")
task.wait(0.3)
for _, Who in WHO do
	local S = workspace:WaitForChild(Who)
	local Say = Hear(S)
	for Index, Step in STEPS do
		if Who == "server" and Step[3] == "players" then
			continue
		end
		P.meet(`{Who} {Index}`)
		if WHO[P.client] == Who then
			Step[2](S)
		end
		P.meet(`{Who} {Index} done`)
		task.wait(0.2)
		P.meet(`{Who} {Index} said`)
		Say(Step[1])
	end
end
P.meet("end")
