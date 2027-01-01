-- parity: loopback
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound.TimeLength, Sound.Played, Sound.Ended
-- How long a script has to wait before it plays a Sound again for the other side to hear it: a server that plays its own some frames after
-- each Ended (not 2 or 3, which differ from session to session), and a client that plays the server's some frames, or 0.02 seconds, after
-- each wait of its TimeLength. Each case has 90 Sounds of 0.72 seconds, played four times over, each begun two frames after the one
-- before. The side that doesn't play them looks half a length after each Play whether its Sound plays. That differs from Sound to Sound,
-- so a line says "most" for 76 or more of the 90, "few" for 10 or less and "some" between the two, and every number of Played that 15 or
-- more of them had. Both sides hold each frame to 16.3 ms, for a frame to be as long as at the usual 60 a second. Another length gives
-- other lines: 0.85-second Sounds that the client played 1 frame after the wait played on the server in some of the later passes only.
local RunService, Storage = game:GetService("RunService"), game:GetService("ReplicatedStorage")
local ASSET, LENGTH, COUNT, PASSES, FRAME = "rbxasset://sounds/electronicpingshort.wav", 0.72, 90, 4, 0.0163
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
-- (plays S four times, Tell called at each)
local function AfterEnded(Count)
	return function(S, Tell)
		S:Play()
		Tell(1)
		for Pass = 2, PASSES do
			S.Ended:Wait()
			Frames(Count)
			S:Play()
			Tell(Pass)
		end
	end
end
local function AfterLength(Count, Seconds)
	return function(S, Tell)
		S:Play()
		Tell(1)
		for Pass = 2, PASSES do
			task.wait(S.TimeLength + Seconds)
			Frames(Count)
			S:Play()
			Tell(Pass)
		end
	end
end
local CASES = {}
for _, Count in { 0, 1, 4, 5 } do
	table.insert(CASES, { `the server's Play, frames after Ended: {Count}`, "server", AfterEnded(Count) })
end
for Count = 0, 3 do
	table.insert(CASES, { `the client's Play, frames after its TimeLength: {Count}`, "client", AfterLength(Count, 0) })
end
table.insert(CASES, { "the client's Play, 0.02 s after its TimeLength", "client", AfterLength(0, 0.02) })
local Last = os.clock()
RunService.Heartbeat:Connect(function()
	while os.clock() < Last + FRAME do
	end
	Last = os.clock()
end)
-- (what this side's Sounds of a case do; Looks[Number](Pass) is called at each of the other side's Plays)
local Looks = {}
local function Follow(Case)
	local Played, Plays = table.create(COUNT, 0), table.create(PASSES, 0)
	table.clear(Looks)
	for Number = 1, COUNT do
		local S = workspace:WaitForChild(`{Case[1]} {Number}`)
		if not S.IsLoaded then
			S.Loaded:Wait()
		end
		S.Played:Connect(function()
			Played[Number] += 1
		end)
		Looks[Number] = function(Pass)
			task.wait(LENGTH / 2)
			if S.IsPlaying then
				Plays[Pass] += 1
			end
		end
	end
	return function()
		local Alike, Counts, Passes = {}, {}, {}
		for _, Count in Played do
			Alike[Count] = (Alike[Count] or 0) + 1
		end
		for Count = 0, PASSES do
			if (Alike[Count] or 0) >= 15 then
				table.insert(Counts, Count)
			end
		end
		for Pass, Count in Plays do
			Passes[Pass] = if Count >= 76 then "most" elseif Count <= 10 then "few" else "some"
		end
		print(`{Case[1]}: Played {table.concat(Counts, " or ")}; plays after each: {table.concat(Passes, ", ")}`)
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
local Go, Again = Instance.new("RemoteEvent"), Instance.new("RemoteEvent")
Go.Name, Again.Name = "Go", "Again"
for _, Case in CASES do
	for Number = 1, COUNT do
		local S = Instance.new("Sound")
		S.Name, S.SoundId, S.Volume, S.Parent = `{Case[1]} {Number}`, ASSET, 0.05, workspace
	end
end
Again.OnServerEvent:Connect(function(_, Number, Pass)
	Looks[Number](Pass)
end)
Again.Parent, Go.Parent = Storage, Storage
P.meet("made")
for Index, Case in CASES do
	local Report = Follow(Case)
	Settle()
	P.meet(`{Index} ready`)
	for Number = 1, COUNT do
		if Case[2] == "client" then
			Go:FireAllClients(Index, Number)
		else
			task.spawn(Case[3], workspace[`{Case[1]} {Number}`], function(Pass)
				Again:FireAllClients(Number, Pass)
			end)
		end
		Frames(2)
	end
	task.wait(PASSES * (LENGTH + 0.12) + 0.3)
	if Case[2] == "client" then
		Report()
	end
	P.meet(`{Index} done`)
end
--- client
local Go, Again = Storage:WaitForChild("Go"), Storage:WaitForChild("Again")
P.meet("made")
Go.OnClientEvent:Connect(function(Index, Number)
	CASES[Index][3](workspace[`{CASES[Index][1]} {Number}`], function(Pass)
		Again:FireServer(Number, Pass)
	end)
end)
Again.OnClientEvent:Connect(function(Number, Pass)
	Looks[Number](Pass)
end)
for Index, Case in CASES do
	local Report = Follow(Case)
	Settle()
	P.meet(`{Index} ready`)
	P.meet(`{Index} done`)
	if Case[2] == "server" then
		Report()
	end
end
