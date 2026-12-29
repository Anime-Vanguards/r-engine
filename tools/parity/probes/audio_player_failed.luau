-- An AudioPlayer that plays when its Asset fails to load or is emptied (expected/audio_player_failed.txt names the recording): IsPlaying,
-- IsReady and TimeLength, whether the playhead moves, and what plays on once a good asset is back. The sounds are files
-- every install has, one of 2.48 seconds and one of 0.34; rbxasset://sounds/not-there.wav is none.
-- members: AudioPlayer.Asset, AudioPlayer.TimePosition, AudioPlayer.IsPlaying, AudioPlayer.IsReady, AudioPlayer.TimeLength
local LONG, SHORT, MISSING = "rbxasset://sounds/action_footsteps_plastic.mp3", "rbxasset://sounds/action_jump.mp3", "rbxasset://sounds/not-there.wav"
local Log = {}
local function New(Asset)
	local Player = Instance.new("AudioPlayer")
	Player.Asset = Asset
	Player.Ended:Connect(function()
		table.insert(Log, "ended")
	end)
	Player.Parent = workspace
	return Player
end
local function Wait(Player)
	local From = os.clock()
	while not Player.IsReady and os.clock() - From < 10 do
		task.wait()
	end
end
-- the playhead: at 0, at the place given or past it, and whether it moves
local function Say(Label, Player, Place)
	local At = Player.TimePosition
	task.wait(0.25)
	local Later = Player.TimePosition
	local Where = if At == 0 then "0" elseif Place and math.abs(At - Place) < 0.0005 then "the place" else "past it"
	local Moves = if Later == At then "still" elseif Later > At then "moves on" else "goes back"
	print(Label .. ": playing " .. tostring(Player.IsPlaying) .. ", ready " .. tostring(Player.IsReady) .. ", length " .. P.num(math.round(Player.TimeLength * 100) / 100) .. ", playhead " .. Where .. ", " .. Moves .. (if #Log > 0 then ", " .. table.concat(Log, " ") else ""))
	table.clear(Log)
end
for _, Case in { { "a missing asset", MISSING }, { "no asset", "" } } do
	local Name, Asset = Case[1], Case[2]
	-- never a good one
	local Player = New(Asset)
	task.wait(1)
	Say(Name .. ", new", Player)
	Player.TimePosition = 0.25
	Say(Name .. ", placed at 0.25", Player, 0.25)
	Player:Play()
	Say(Name .. ", played", Player, 0.25)
	task.wait(0.5)
	Say(Name .. ", later", Player, 0.25)
	Player:Stop()
	Say(Name .. ", stopped", Player, 0.25)
	Player:Destroy()
	-- while a good one plays
	Player = New(LONG)
	Wait(Player)
	Player.TimePosition = 0.25
	Player:Play()
	task.wait(0.25)
	Say("the long sound, before " .. Name, Player, 0.25)
	local Before = Player.TimePosition
	Player.Asset = Asset
	print(Name .. " at once: playing " .. tostring(Player.IsPlaying) .. ", ready " .. tostring(Player.IsReady) .. ", playhead kept " .. tostring(Player.TimePosition == Before))
	task.wait(1)
	Say(Name .. " in the long one's place", Player, Before)
	Player.Asset = LONG
	Wait(Player)
	Say("the long one again after " .. Name, Player, Before)
	Player.TimePosition = 0.1
	Player.Asset = Asset
	task.wait(0.5)
	Say(Name .. " again", Player, 0.1)
	Player.Asset = SHORT
	Wait(Player)
	task.wait(1)
	Say("a second into the short sound after " .. Name, Player, 0.1)
	Player:Destroy()
	-- while a good one is stopped at a place
	Player = New(LONG)
	Wait(Player)
	Player.TimePosition = 1.25
	Player.Asset = Asset
	task.wait(1)
	Say(Name .. " in the stopped one's place", Player, 1.25)
	Player.Asset = LONG
	Wait(Player)
	Say("the long one back after " .. Name, Player, 1.25)
	Player:Play()
	task.wait(0.1)
	Say("then played", Player, 1.25)
	Player:Destroy()
end
