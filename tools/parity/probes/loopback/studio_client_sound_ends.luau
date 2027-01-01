-- parity: loopback
-- parity-page: networking group="Replication"
-- members: Sound:Play, Sound:Pause, Sound:Resume, Sound.Playing, Sound.SoundId, Sound.TimePosition, Sound.TimeLength, Sound.Ended, SoundService.RespectFilteringEnabled
-- When a client's Sound ends, beside a wait of its TimeLength that began as it did, and what comes of it: a loaded Sound of the server's that
-- the server or the client plays once, plays again after each wait of its TimeLength, or gives another asset and plays from Ended; the
-- client's copy destroyed or paused after such a wait; and one the client made, and two with RespectFilteringEnabled on. Each case has 30
-- Sounds, each played two frames after the one before: a client's mostly ends after the wait, but some end in its frame or before it.
-- Each side notes what each fired, "(its length)" where the wait was over, and whether it plays and where (in lengths of the first
-- asset), and prints what more than half of the 30 did alike.
local RunService, Storage, Service = game:GetService("RunService"), game:GetService("ReplicatedStorage"), game:GetService("SoundService")
local SHORT, LONG, SHORTER = "rbxasset://sounds/electronicpingshort.wav", "rbxasset://sounds/impact_water.mp3", "rbxasset://sounds/action_get_up.mp3" -- 0.72, 2.38 and 0.57 seconds
local LENGTH, COUNT = 0.72, 30
local function Next(Id)
	return function(S)
		S.Ended:Once(function()
			S.SoundId = Id
			S:Play()
		end)
		S:Play()
	end
end
local function Waits(Again)
	return function(S)
		S:Play()
		for _ = 2, 4 do
			task.wait(S.TimeLength)
			Again(S)
		end
	end
end
local function Once(S)
	S:Play()
end
local function Delayed(Call)
	return function(S)
		task.delay(S.TimeLength, Call, S)
		S:Play()
	end
end
local TWO, PASSES = { 0.5, 1.5 }, { 0.5, 1.5, 2.5 }
-- { name, whose script plays it, how, when each side looks (in lengths of the first asset since it first played here), whose Sound it is (the
-- server's, but for "client"; "respected": with RespectFilteringEnabled on), and whether to leave "(its length)" out }
local CASES = {
	{ "a longer asset next, the server's", "server", Next(LONG), { 0.5, 1.53, 5 }, "server", "no length" },
	{ "a shorter asset next, the server's", "server", Next(SHORTER), { 0.5, 1.3, 2.5 }, "server", "no length" },
	{ "a longer asset next, the client's", "client", Next(LONG), { 0.5, 1.53, 5 }, "server", "no length" },
	{ "the client's Play each TimeLength", "client", Waits(function(S) S:Play() end), TWO },
	{ "the client's Resume each TimeLength", "client", Waits(function(S) S:Resume() end), PASSES },
	{ "the client's Playing each TimeLength", "client", Waits(function(S) S.Playing = true end), PASSES },
	{ "the server's Play each TimeLength", "server", Waits(function(S) S:Play() end), PASSES, "server", "no length" },
	{ "played once by the server", "server", Once, { 0.5, 2 } },
	{ "played once by the client", "client", Once, { 0.5, 2 } },
	{ "the client's own, played once", "client", Once, { 0.5, 2 }, "client" },
	{ "the client's copy destroyed after its TimeLength", "client", Delayed(function(S) S:Destroy() end), { 0.5, 2 } },
	{ "the client's own destroyed after its TimeLength", "client", Delayed(function(S) S:Destroy() end), { 0.5, 2 }, "client" },
	{ "the client's Pause after its TimeLength, then Resume", "client", Delayed(function(S) S:Pause() task.wait(0.4) S:Resume() end), { 0.5, 1.25, 2, 4 }, "server", "no length" },
	{ "respected, played once by the client", "client", Once, { 0.5, 2 }, "respected" },
	{ "respected, the client's Play each TimeLength", "client", Waits(function(S) S:Play() end), TWO, "respected" },
}
local function New(Name)
	local S = Instance.new("Sound")
	S.Name, S.SoundId, S.Volume, S.Parent = Name, SHORT, 0.05, workspace
	return S
end
-- (one Sound of a case on this side, its moments counted from when it first plays here)
local function FollowOne(Case, Name)
	local S = if Case[5] == "client" then New(Name) else workspace:WaitForChild(Name)
	if not S.IsLoaded then
		S.Loaded:Wait()
	end
	local Log, Began = {}, nil
	local function Note(Name)
		table.insert(Log, Name)
	end
	for _, Name in { "Played", "Paused", "Resumed", "Stopped", "Ended" } do
		S[Name]:Connect(function()
			Note(Name)
		end)
	end
	S:GetPropertyChangedSignal("Playing"):Connect(function()
		Note(`Playing={if S.Playing then 1 else 0}`)
		if not Began then
			Began = os.clock()
			if Case[6] ~= "no length" then
				task.delay(S.TimeLength, Note, "(its length)")
			end
		end
	end)
	return function()
		-- (a Sound that never plays here is looked at all the same)
		local Called = os.clock()
		while not Began do
			task.wait()
			Began = Began or (if os.clock() > Called + 1 then Called else nil)
		end
		local Seen = {}
		for _, At in Case[4] do
			while os.clock() < Began + At * LENGTH do
				task.wait()
			end
			-- (where it is, in lengths of the first asset, to a quarter)
			table.insert(Seen, `{if #Log == 0 then "nothing" else table.concat(Log, " ")} | {if S.IsPlaying then "plays" else "silent"} {P.num(math.round(S.TimePosition / LENGTH * 4) / 4)}`)
			table.clear(Log)
		end
		return Seen
	end
end
local function Follow(Case)
	if Case[5] == "client" and P.side == "server" then
		return function() end
	end
	local Each = {}
	for Number = 1, COUNT do
		Each[Number] = FollowOne(Case, `{Case[1]} {Number}`)
	end
	return function()
		local All, Done = {}, 0
		for Number, One in Each do
			task.spawn(function()
				All[Number] = One()
				Done += 1
			end)
		end
		while Done < COUNT do
			task.wait()
		end
		for Look, At in Case[4] do
			local Alike, Most = {}, nil
			for _, Seen in All do
				Alike[Seen[Look]] = (Alike[Seen[Look]] or 0) + 1
				if Alike[Seen[Look]] > COUNT / 2 then
					Most = Seen[Look]
				end
			end
			print(`{Case[1]}, at {At}: {Most or "not alike"}`)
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
	if Case[5] ~= "client" then
		for Number = 1, COUNT do
			New(`{Case[1]} {Number}`)
		end
	end
end
-- (every asset stays loaded on both sides)
for Index, Id in { SHORT, LONG, SHORTER } do
	New(`Holder {Index}`).SoundId = Id
end
Go.Parent = Storage
P.meet("made")
for Index, Case in CASES do
	Service.RespectFilteringEnabled = Case[5] == "respected"
	local Run = Follow(Case)
	Settle()
	P.meet(`{Index} ready`)
	task.spawn(function()
		for Number = 1, COUNT do
			if Case[2] == "client" then
				Go:FireAllClients(Index, Number)
			else
				task.spawn(Case[3], workspace[`{Case[1]} {Number}`])
			end
			task.wait()
			task.wait()
		end
	end)
	Run()
	P.meet(`{Index} done`)
end
--- client
local Go = Storage:WaitForChild("Go")
for Index = 1, 3 do
	local Holder = workspace:WaitForChild(`Holder {Index}`)
	if not Holder.IsLoaded then
		Holder.Loaded:Wait()
	end
end
P.meet("made")
Go.OnClientEvent:Connect(function(Index, Number)
	CASES[Index][3](workspace[`{CASES[Index][1]} {Number}`])
end)
for Index, Case in CASES do
	local Run = Follow(Case)
	Settle()
	P.meet(`{Index} ready`)
	Run()
	P.meet(`{Index} done`)
end
