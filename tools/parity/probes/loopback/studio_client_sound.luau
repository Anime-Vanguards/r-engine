-- parity: loopback
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound:Pause, Sound:Resume, Sound:Stop, Sound.Playing, Sound.TimePosition, SoundService.RespectFilteringEnabled
-- A Sound of the server's that a client plays: what of it reaches the server (no asset: an empty SoundId). Both sides note what
-- their own Sound fires and reads after each step; what the server's fired at a RemoteEvent sent before and after
local SoundService = game:GetService("SoundService")
local WRITTEN = {
	{ "Playing on", function(S) S.Playing = true end },
	{ "Playing off", function(S) S.Playing = false end },
	{ "on and off in a frame", function(S) S.Playing = true S.Playing = false end },
	{ "TimePosition 3", function(S) S.TimePosition = 3 end },
	{ "TimePosition 4 and 5 in a frame", function(S) S.TimePosition = 4 S.TimePosition = 5 end },
	{ "TimePosition 5 again", function(S) S.TimePosition = 5 end },
	{ "Stop where it stands", function(S) S:Stop() end },
}
local CALLED = {
	{ "Play", function(S) S:Play() end },
	{ "TimePosition 2", function(S) S.TimePosition = 2 end },
	{ "Play again", function(S) S:Play() end },
	{ "Pause", function(S) S:Pause() end },
	{ "Pause again", function(S) S:Pause() end },
	{ "Resume", function(S) S:Resume() end },
	{ "Stop", function(S) S:Stop() end },
	{ "Play and Stop in a frame", function(S) S:Play() S:Stop() end },
	{ "Play and TimePosition 6 in a frame", function(S) S:Play() S.TimePosition = 6 end },
	{ "PlayLocalSound", function(S) SoundService:PlayLocalSound(S) end },
}
local OTHERS = {
	{ "Volume, PlaybackSpeed, Looped", function(S) S.Volume, S.PlaybackSpeed, S.Looped = 2, 3, true end },
	{ "Play with a RespectFilteringEnabled of its own", function(S) SoundService.RespectFilteringEnabled = true S:Play() end },
	{ "Stop with it", function(S) S:Stop() end },
	{ "and without it", function(S) SoundService.RespectFilteringEnabled = false S:Play() end },
	{ "Stop", function(S) S:Stop() end },
}
local RESPECTED = {
	{ "Play", function(S) S:Play() end },
	{ "Pause", function(S) S:Pause() end },
	{ "Play with none of its own", function(S) SoundService.RespectFilteringEnabled = false S:Play() end },
	{ "Stop", function(S) S:Stop() end },
	{ "Playing on", function(S) S.Playing = true end },
}
-- what still reaches the server's Sound once the client took its own copy elsewhere
local function Away(What, Move)
	return {
		{ What, Move },
		{ "Playing on", function(S) S.Playing = true end },
		{ "TimePosition 4", function(S) S.TimePosition = 4 end },
		{ "Playing off", function(S) S.Playing = false end },
		{ "Play", function(S) S:Play() end },
		{ "Stop", function(S) S:Stop() end },
	}
end
local function Into(S, Parent)
	local Folder = Instance.new("Folder")
	Folder.Parent = Parent
	S.Parent = Folder
end
local PARTS = {
	{ "written", WRITTEN },
	{ "called", CALLED },
	{ "other", OTHERS },
	{ "in a folder", Away("into a Folder of the client's in the Workspace", function(S) Into(S, workspace) end) },
	{ "out", Away("into a Folder of the client's with no parent", function(S) Into(S, nil) end) },
	{ "alone", Away("no parent", function(S) S.Parent = nil end) },
	{ "destroyed", Away("destroyed", function(S) S:Destroy() end) },
	{ "respected", RESPECTED },
}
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
		print(`{S.Name}, {What}: {if #Log == 0 then "nothing" else table.concat(Log, " ")} | {S.Playing} {S.IsPaused} {P.num(S.TimePosition)} {S.Volume} {S.PlaybackSpeed} {S.Looped}`)
		table.clear(Log)
	end
end
--- server
local Remote = Instance.new("RemoteEvent")
Remote.Name = "Said"
Remote.Parent = game:GetService("ReplicatedStorage")
local Sounds = {}
for _, Part in PARTS do
	local S = Instance.new("Sound")
	S.Name = Part[1]
	S.Parent = workspace
	Sounds[Part[1]] = S
end
local Ordered = Instance.new("Sound")
Ordered.Name = "ordered"
Ordered.Parent = workspace
Remote.OnServerEvent:Connect(function(_, What)
	print(`a RemoteEvent {What}: {Ordered.Playing} {P.num(Ordered.TimePosition)}`)
end)
P.meet("made")
for _, Part in PARTS do
	if Part[1] == "respected" then
		SoundService.RespectFilteringEnabled = true
		task.wait(0.3)
	end
	local Say = Hear(Sounds[Part[1]])
	for Index, Step in Part[2] do
		P.meet(`{Part[1]} {Index}`)
		P.meet(`{Part[1]} {Index} done`)
		task.wait(0.15)
		Say(Step[1])
		P.meet(`{Part[1]} {Index} said`)
	end
end
SoundService.RespectFilteringEnabled = false
task.wait(0.3)
P.meet("ordered")
P.meet("ordered done")
task.wait(0.3)
--- client
local Remote = game:GetService("ReplicatedStorage"):WaitForChild("Said")
P.meet("made")
task.wait(0.2)
for _, Part in PARTS do
	local S = workspace:WaitForChild(Part[1])
	local Say = Hear(S)
	for Index, Step in Part[2] do
		P.meet(`{Part[1]} {Index}`)
		Step[2](S)
		P.meet(`{Part[1]} {Index} done`)
		P.meet(`{Part[1]} {Index} said`)
		Say(Step[1])
	end
end
P.meet("ordered")
SoundService.RespectFilteringEnabled = false
local Ordered = workspace:WaitForChild("ordered")
Remote:FireServer("before Play")
Ordered:Play()
Remote:FireServer("after Play")
task.wait(0.2)
Remote:FireServer("before Playing off and TimePosition 4")
Ordered.Playing = false
Ordered.TimePosition = 4
Remote:FireServer("after them")
task.wait(0.2)
P.meet("ordered done")
