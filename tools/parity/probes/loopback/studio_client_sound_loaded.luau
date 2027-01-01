-- parity: loopback
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound:Stop, Sound.TimePosition, Sound.DidLoop
-- A loaded Sound of the server's that a client moves while it plays: whether the server's goes there too, and what its loops count
-- from. Both sides note what their own Sound fired after each step, and where the long one plays then (halves of a second, rounded down).
-- The copies of the last two leave the client's DataModel as they play: what the server's do then. The server puts the last one at 0
-- before each step, which leaves its count of loops alone.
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
	{ "Stop", function(S) S:Stop() end },
	{ "Play after it", function(S) S:Play() end },
}
local AWAY = {
	{ "Play", function(S) S:Play() end },
	{ "the client's copy leaves", function(S) S.Parent = nil end },
	{ "Stop of that copy", function(S) S:Stop() end },
	{ "Play of that copy", function(S) S:Play() end },
	{ "Stop and Play of that copy", function(S) S:Stop() S:Play() end },
}
-- (seconds long: 10 and 0.34; each step is told halfway between two halves of a second, halfway through a looped one's fourth turn, or
-- halfway between two seconds)
local SOUNDS = {
	{ "long", "rbxasset://sounds/action_falling.ogg", LONG, 0.75 },
	{ "looped", "rbxasset://sounds/action_jump.mp3", LOOPED, 1.19 },
	{ "away", "rbxasset://sounds/action_falling.ogg", AWAY, 1, 0.5 },
	{ "looped and away", "rbxasset://sounds/action_jump.mp3", AWAY, 1.19 },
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
	return function(What, Parts)
		print(`{S.Name}, {What}: {if #Log == 0 then "nothing" else table.concat(Log, " ")} | {S.Playing}{if S.Looped then "" else ` {P.num(math.floor(S.TimePosition * Parts) / Parts)}`}`)
		table.clear(Log)
	end
end
local function Follow(Act)
	for _, Each in SOUNDS do
		local S = workspace:WaitForChild(Each[1])
		if not S.IsLoaded then
			S.Loaded:Wait()
		end
		P.meet(`{Each[1]} loaded`)
		local Say = Hear(S)
		for Index, Step in Each[3] do
			P.meet(`{Each[1]} {Index}`)
			if Act then
				Step[2](S)
			elseif Each[3] == AWAY and S.Looped and Index > 1 then
				S.TimePosition = 0
			end
			task.wait(if Index == 1 and Each[5] then Each[5] else Each[4])
			if not (Act and Each[3] == AWAY) then
				Say(Step[1], if Each[3] == AWAY then 1 else 2)
			end
			P.meet(`{Each[1]} {Index} said`)
		end
		P.meet(`{Each[1]} done`)
	end
end
--- server
for _, Each in SOUNDS do
	local S = Instance.new("Sound")
	S.Name, S.SoundId, S.Looped, S.Volume = Each[1], Each[2], string.find(Each[1], "looped") ~= nil, 0.05
	S.Parent = workspace
end
P.meet("made")
Follow(false)
--- client
P.meet("made")
Follow(true)
