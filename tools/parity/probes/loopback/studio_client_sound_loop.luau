-- parity: loopback
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound.Playing, Sound.TimePosition, Sound.Played, Sound.Ended
-- A loaded Sound of the server's (2.4 seconds long) that a client plays, and plays again each time its own copy Ended: whether the
-- server's plays each pass too. The client starts it in the handler of a RemoteEvent and plays it again in three ways; then the first
-- Play is the server's; last, the server plays a Sound and plays it again by itself, and the client only listens. Both sides note what
-- their Sound fired around each pass, and at a quarter, half and three quarters of each whether it plays and where (in quarters of its
-- length, rounded).
local RunService, Storage = game:GetService("RunService"), game:GetService("ReplicatedStorage")
local PASSES, LENGTH = 3, 0
local CASES = {
	{ "Play", "client", function(S) S:Play() end },
	{ "TimePosition 0 and Play", "client", function(S) S.TimePosition = 0 S:Play() end },
	{ "Playing on", "client", function(S) S.Playing = true end },
	{ "Play after the server's first", "server first", function(S) S:Play() end },
	{ "the server alone", "server", function(S) S:Play() end },
}
-- (a case on this side, its passes counted from when the Sound first plays here)
local function Follow(Case)
	local S = workspace:WaitForChild(Case[1])
	if not S.IsLoaded then
		S.Loaded:Wait()
	end
	local Mine, Ends, Log, Began = P.side == "client" and Case[2] ~= "server" or P.side == "server" and Case[2] == "server", 0, {}, nil
	for _, Name in { "Played", "Paused", "Resumed", "Stopped", "Ended" } do
		S[Name]:Connect(function()
			table.insert(Log, Name)
			if Name == "Ended" and Mine then
				Ends += 1
				if Ends < PASSES then
					Case[3](S)
				end
			end
		end)
	end
	S:GetPropertyChangedSignal("Playing"):Connect(function()
		table.insert(Log, `Playing={if S.Playing then 1 else 0}`)
		Began = Began or os.clock()
	end)
	return function()
		-- (a Sound that never plays here is looked at all the same)
		local Called = os.clock()
		while not Began do
			task.wait()
			Began = Began or (if os.clock() > Called + 1 then Called else nil)
		end
		local Length = S.TimeLength
		for Pass = 1, PASSES + 1 do
			local Seen = {}
			for Quarter = 1, if Pass > PASSES then 1 else 3 do
				while os.clock() < Began + (Pass - 1 + Quarter / 4) * Length do
					task.wait()
				end
				if Quarter == 1 then
					print(`{Case[1]}, {if Pass == 1 then "at first" elseif Pass > PASSES then "at the end" else `into pass {Pass}`}: {if #Log == 0 then "nothing" else table.concat(Log, " ")}`)
					table.clear(Log)
				end
				table.insert(Seen, if S.IsPlaying then P.num(math.round(S.TimePosition / Length * 4)) else "silent")
			end
			print(`{Case[1]}, {if Pass > PASSES then "after it" else `pass {Pass}`}: {table.concat(Seen, " ")}`)
		end
	end
end
-- (wait for 60 short frames: the first ones of a session are long)
local function Settle()
	local Even = 0
	while Even < 60 do
		Even = if RunService.Heartbeat:Wait() < 0.03 then Even + 1 else 0
	end
end
--- server
local Go = Instance.new("RemoteEvent")
Go.Name = "Go"
for _, Case in CASES do
	local S = Instance.new("Sound")
	S.Name, S.SoundId, S.Volume = Case[1], "rbxasset://sounds/impact_water.mp3", 0.05
	S.Parent = workspace
end
Go.Parent = Storage
P.meet("made")
for Index, Case in CASES do
	local Run = Follow(Case)
	Settle()
	P.meet(`{Index} ready`)
	if Case[2] == "client" then
		Go:FireAllClients(Index)
	else
		workspace[Case[1]]:Play()
	end
	Run()
	P.meet(`{Index} done`)
end
--- client
local Go = Storage:WaitForChild("Go")
P.meet("made")
Go.OnClientEvent:Connect(function(Index)
	workspace[CASES[Index][1]]:Play()
end)
for Index, Case in CASES do
	local Run = Follow(Case)
	Settle()
	P.meet(`{Index} ready`)
	Run()
	P.meet(`{Index} done`)
end
