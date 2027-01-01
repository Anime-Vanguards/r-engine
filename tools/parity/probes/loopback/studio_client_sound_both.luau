-- parity: loopback
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound:Pause, Sound:Resume, Sound:Stop, Sound.TimePosition
-- One loaded Sound of the server's (10 seconds long) that both sides call, one after the other: what a side's call does once the other has
-- played, moved or stopped it. Both note what their own Sound fired after each step, and where it plays then (halves of a second,
-- rounded down). Then another with SoundService.RespectFilteringEnabled on, so that the client's calls stay with it: a server's Play from
-- rest of a Sound its client plays.
-- (each step is told well between two halves of a second on both sides: after 0.75 s, or the time it names)
local BOTH = {
	{ "the client's Play", "client", function(S) S:Play() end },
	{ "the server's Play", "server", function(S) S:Play() end },
	{ "the client's TimePosition 3", "client", function(S) S.TimePosition = 3 end },
	{ "the server's Play from there", "server", function(S) S:Play() end },
	{ "the server's TimePosition 5", "server", function(S) S.TimePosition = 5 end },
	{ "the client's Play from there", "client", function(S) S:Play() end, 0.6 },
	{ "the client's Pause", "client", function(S) S:Pause() end },
	{ "the server's Pause", "server", function(S) S:Pause() end },
	{ "the server's Resume", "server", function(S) S:Resume() end, 0.3 },
	{ "the client's Stop", "client", function(S) S:Stop() end },
	{ "the server's Stop", "server", function(S) S:Stop() end },
	{ "the server's Play after it", "server", function(S) S:Play() end },
	{ "the client's Play after it", "client", function(S) S:Play() end },
	{ "the server's last Stop", "server", function(S) S:Stop() end },
}
local RESPECTED = {
	{ "the client's Play", "client", function(S) S:Play() end },
	{ "the server's Play", "server", function(S) S:Play() end, 0.9 },
	{ "the server's TimePosition 1", "server", function(S) S.TimePosition = 1 end },
	{ "the client's Stop", "client", function(S) S:Stop() end, 0.3 },
	{ "the server's Play again", "server", function(S) S:Play() end },
	{ "the server's Stop", "server", function(S) S:Stop() end },
}
local SOUNDS = { { "both", BOTH }, { "respected", RESPECTED } }
local function Hear(S)
	local Log = {}
	for _, Name in { "Played", "Paused", "Resumed", "Stopped", "Ended" } do
		S[Name]:Connect(function()
			table.insert(Log, Name)
		end)
	end
	S.Changed:Connect(function(Name)
		-- (halves: a place taken from the other side's playhead isn't the same in every session)
		local Value = if Name == "TimePosition" then math.floor(S.TimePosition * 2) / 2 else tonumber(S[Name]) or (if S[Name] then 1 else 0)
		table.insert(Log, `{Name}={P.num(Value)}`)
	end)
	return function(What)
		print(`{S.Name}, {What}: {if #Log == 0 then "nothing" else table.concat(Log, " ")} | {S.Playing} {P.num(math.floor(S.TimePosition * 2) / 2)}`)
		table.clear(Log)
	end
end
local function Follow(Side)
	for _, Each in SOUNDS do
		local S = workspace:WaitForChild(Each[1])
		if not S.IsLoaded then
			S.Loaded:Wait()
		end
		if Side == "server" and Each[1] == "respected" then
			game:GetService("SoundService").RespectFilteringEnabled = true
			task.wait(0.3)
		end
		P.meet(`{Each[1]} loaded`)
		local Say = Hear(S)
		for Index, Step in Each[2] do
			P.meet(`{Each[1]} {Index}`)
			if Step[2] == Side then
				Step[3](S)
			end
			task.wait(Step[4] or 0.75)
			Say(Step[1])
			P.meet(`{Each[1]} {Index} said`)
		end
	end
end
--- server
for _, Each in SOUNDS do
	local S = Instance.new("Sound")
	S.Name, S.SoundId, S.Volume = Each[1], "rbxasset://sounds/action_falling.ogg", 0.05
	S.Parent = workspace
end
P.meet("made")
Follow("server")
P.meet("end")
--- client
P.meet("made")
Follow("client")
P.meet("end")
