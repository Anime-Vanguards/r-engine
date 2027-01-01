-- parity: loopback clients=2 seconds=60
-- parity-page: networking group="Replication"
-- members: Sound.TimePosition, Sound.Playing
-- The first player asks the server with InvokeServer and writes one of the server's Sounds right after, in the same frame. The server's
-- OnServerInvoke writes the same property before those writes come, and in some cases asks both players at once what their copies read. 12
-- Sounds a case, without an asset (an empty SoundId), so no playhead moves. Each line has how many of the 12 read the same.
local TIMES = 12
local function Seek(S) S.TimePosition = 2 S.TimePosition = 3 end
local function Switch(S) S.Playing = true S.Playing = false end
-- (what the player writes after the call, what the server writes in it, whether it asks the players then, what the player writes before)
local CASES = {
	{ "TimePosition on both sides", Seek, function(S) S.TimePosition = 5 end },
	{ "TimePosition on both sides, asked", Seek, function(S) S.TimePosition = 5 end, true },
	{ "TimePosition on both sides, asked, and the player's before the call", Seek, function(S) S.TimePosition = 5 end, true, function(S) S.TimePosition = 1 end },
	{ "Playing on both sides", Switch, function(S) S.Playing = true end },
	{ "Playing on both sides, asked", Switch, function(S) S.Playing = true end, true },
	{ "the player's alone, asked", Seek, nil, true },
	{ "the server's alone, asked", nil, function(S) S.TimePosition = 5 end, true },
}
local function Name(Case, Index) return `Sound{Case}_{Index}` end
local function Read(S) return `{P.num(S.TimePosition)} {S.Playing}` end
local function Count(List)
	local Seen, Out = {}, {}
	for _, What in List do
		if not Seen[What] then
			table.insert(Out, What)
		end
		Seen[What] = (Seen[What] or 0) + 1
	end
	table.sort(Out)
	for Index, What in Out do
		Out[Index] = `{What} x{Seen[What]}`
	end
	return if #Out == 0 then "-" else table.concat(Out, ", ")
end
local function Ends(Case)
	local List = {}
	for Index = 1, TIMES do
		table.insert(List, Read(workspace:WaitForChild(Name(Case, Index))))
	end
	return Count(List)
end
--- server
P.players()
for Case in CASES do
	for Index = 1, TIMES do
		local S = Instance.new("Sound")
		S.Name = Name(Case, Index)
		S.Parent = workspace
	end
end
local Ask, Look = Instance.new("RemoteFunction"), Instance.new("RemoteFunction")
Ask.Name, Look.Name = "Ask", "Look"
local Found, Writers, Others = {}, {}, {}
for Case in CASES do
	Found[Case], Writers[Case], Others[Case] = {}, {}, {}
end
Ask.OnServerInvoke = function(Player, Case, Index)
	local S = workspace[Name(Case, Index)]
	table.insert(Found[Case], Read(S))
	if CASES[Case][3] then
		CASES[Case][3](S)
	end
	if CASES[Case][4] then
		for _, Other in game:GetService("Players"):GetPlayers() do
			local List = (if Other == Player then Writers else Others)[Case]
			task.spawn(function()
				table.insert(List, Look:InvokeClient(Other, S.Name))
			end)
		end
	end
end
Ask.Parent, Look.Parent = workspace, workspace
P.meet("made")
for Case, Step in CASES do
	P.meet(`case {Case}`)
	P.meet(`done {Case}`)
	print(`{Step[1]}: the call finds {Count(Found[Case])} | in it the first player reads {Count(Writers[Case])}, the second {Count(Others[Case])} | at the end {Ends(Case)}`)
end
P.meet("end")
--- client
P.players()
P.meet("made")
local Ask, Look = workspace:WaitForChild("Ask"), workspace:WaitForChild("Look")
Look.OnClientInvoke = function(Which)
	return Read(workspace:WaitForChild(Which))
end
task.wait(0.5)
for Case, Step in CASES do
	P.meet(`case {Case}`)
	if P.client == 1 then
		for Index = 1, TIMES do
			local S = workspace:WaitForChild(Name(Case, Index))
			if Step[5] then
				Step[5](S)
			end
			task.spawn(Ask.InvokeServer, Ask, Case, Index)
			if Step[2] then
				Step[2](S)
			end
			task.wait(0.1)
		end
	end
	task.wait(0.5)
	P.meet(`done {Case}`)
	print(`{Step[1]}: at the end {Ends(Case)}`)
end
P.meet("end")
