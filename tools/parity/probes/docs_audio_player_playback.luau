-- parity: clips
-- An AudioPlayer's playback as Roblox's reference states it (expected/docs_audio_player_playback.txt names the pages), on two own
-- tones, one of 2 seconds and one of half a second (clips/7000000000000101.ogg, 7000000000000102.ogg): AutoLoad on and off, TimeLength,
-- AutoPlay, the playhead and PlaybackSpeed, Ended and Looped, the PlaybackRegion and the LoopRegion, Stop keeping the place, and Stop
-- at a mixer time (Play at one: docs_audio_player_playback_conflict.luau)
-- members: AudioPlayer.Asset, AudioPlayer.AudioContent, AudioPlayer.AutoLoad, AudioPlayer.AutoPlay, AudioPlayer.PlaybackSpeed
-- members: AudioPlayer.TimePosition, AudioPlayer.Looping, AudioPlayer.Ended, AudioPlayer.Looped, AudioPlayer.PlaybackRegion
-- members: AudioPlayer.LoopRegion, SoundService:GetMixerTime
local LONG, SHORT = "rbxassetid://7000000000000101", "rbxassetid://7000000000000102"
local SoundService = game:GetService("SoundService")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function Near(Value, Wanted, Within)
	return if math.abs(Value - Wanted) <= (Within or 0.1) then "true" else `false ({Value})`
end
local function Ready(Player)
	local From = os.clock()
	while not Player.IsReady and os.clock() - From < 10 do
		task.wait()
	end
	return Player.IsReady
end
local function New(Id)
	local Player = Instance.new("AudioPlayer")
	Player.Asset = Id
	Player.Parent = workspace
	Ready(Player)
	return Player
end
local function Counted(Player)
	local Log = {}
	Player.Ended:Connect(function()
		table.insert(Log, "ended")
	end)
	Player.Looped:Connect(function()
		table.insert(Log, "looped")
	end)
	return Log
end

-- "If AudioPlayer.AutoLoad is true, the asset loads immediately once this property is assigned. When loading is complete,
-- AudioPlayer.IsReady becomes true"
Show("asset", function()
	local Player = New(LONG)
	local Line = `ready {Player.IsReady}, two seconds {Near(Player.TimeLength, 2)}, playing {Player.IsPlaying}`
	Player:Destroy()
	return Line
end)
Show("audio-content", function()
	local Player = Instance.new("AudioPlayer")
	Player.AudioContent = Content.fromUri(SHORT)
	Player.Parent = workspace
	local Line = `ready {Ready(Player)}, half a second {Near(Player.TimeLength, 0.5)}`
	Player:Destroy()
	return Line
end)
-- "If false, the asset will load upon the first attempt to play"
Show("auto-load-off", function()
	local Player = Instance.new("AudioPlayer")
	Player.AutoLoad = false
	Player.Asset = LONG
	Player.Parent = workspace
	task.wait(0.5)
	local Before = Player.IsReady
	Player:Play()
	local Line = `before {Before}, played {Ready(Player)}`
	Player:Destroy()
	return Line
end)
-- "Denotes whether this AudioPlayer starts playing as soon as it enters the DataModel for the first time"
Show("auto-play", function()
	local Player = Instance.new("AudioPlayer")
	Player.AutoPlay = true
	Player.Asset = LONG
	local Before = Player.IsPlaying
	Player.Parent = workspace
	Ready(Player)
	task.wait(0.3)
	local Line = `before {Before}, entered {Player.IsPlaying}, its playhead moves {Player.TimePosition > 0}`
	Player:Destroy()
	return Line
end)
-- "the current position of the playhead within the AudioPlayer.Asset, in seconds"; "how quickly the asset will be played"; Play
-- starts "from wherever its TimePosition is" and Stop stops "wherever its TimePosition is"
for _, Speed in { 1, 2 } do
	Show(`speed-{Speed}`, function()
		local Player = New(LONG)
		Player.PlaybackSpeed = Speed
		Player.TimePosition = 0.5
		Player:Play()
		task.wait(0.5)
		Player:Stop()
		local At = Player.TimePosition
		task.wait(0.2)
		local Line = `half a second on from 0.5 {Near(At, 0.5 + 0.5 * Speed, 0.1 * Speed)}, stopped there {Near(Player.TimePosition, At, 0.05)} {Player.IsPlaying}`
		Player:Destroy()
		return Line
	end)
end
-- Ended "Fires after the AudioPlayer has completed playback and stopped"; it "will also not fire when the audio is stopped before
-- playback has completed"
Show("ended", function()
	local Player = New(SHORT)
	local Log = Counted(Player)
	Player:Play()
	task.wait(0.3)
	local Early = #Log
	task.wait(0.5)
	local Line = `early {Early}; {table.concat(Log, ", ")}; playing {Player.IsPlaying}`
	Player:Destroy()
	return Line
end)
Show("stopped-early", function()
	local Player = New(SHORT)
	local Log = Counted(Player)
	Player:Play()
	task.wait(0.2)
	Player:Stop()
	task.wait(0.6)
	local Line = `events {#Log}`
	Player:Destroy()
	return Line
end)
-- "Event that fires after the AudioPlayer loops. This happens when the audio reaches the end of its content ... and Looping is true";
-- Ended "will not fire for audio with Looping set to true"
Show("looped", function()
	local Player = New(SHORT)
	Player.Looping = true
	local Log = Counted(Player)
	Player:Play()
	task.wait(1.25)
	local Line = `{table.concat(Log, ", ")}; playing {Player.IsPlaying}`
	Player:Destroy()
	return Line
end)
-- "This event does not fire if the audio is looped manually by changing its AudioPlayer.TimePosition"
Show("looped-by-hand", function()
	local Player = New(LONG)
	Player.Looping = true
	local Log = Counted(Player)
	Player:Play()
	task.wait(0.4)
	Player.TimePosition = 0
	task.wait(0.4)
	local Line = `events {#Log}`
	Player:Destroy()
	return Line
end)
-- "If the PlaybackRegion minimum is greater than 0, the sound begins playing from the PlaybackRegion minimum time"; "If the
-- PlaybackRegion maximum is less than the TimeLength, the sound stops at exactly the PlaybackRegion maximum"
Show("playback-region", function()
	local Player = New(LONG)
	Player.PlaybackRegion = NumberRange.new(1, 1.5)
	local Log = Counted(Player)
	Player:Play()
	task.wait(0.2)
	local Line = `starts at 1 {Near(Player.TimePosition, 1.2)}`
	task.wait(0.5)
	Line ..= `; stopped by 1.5 {table.concat(Log, ", ")} {Player.IsPlaying}`
	Player:Destroy()
	return Line
end)
-- "the loop starts from the AudioPlayer.LoopRegion minimum"; "the loop ends at exactly the AudioPlayer.LoopRegion maximum"
Show("loop-region", function()
	local Player = New(LONG)
	Player.Looping = true
	Player.LoopRegion = NumberRange.new(0.5, 1)
	Player.TimePosition = 0.5
	local Log = Counted(Player)
	Player:Play()
	task.wait(0.75)
	local Line = `back in it {Near(Player.TimePosition, 0.75)} {table.concat(Log, ", ")}`
	Player:Destroy()
	return Line
end)
-- GetMixerTime "increases as the audio engine produces output"; Stop given an atTime "is scheduled against
-- SoundService:GetMixerTime()"
Show("mixer-time", function()
	local From = SoundService:GetMixerTime()
	task.wait(0.5)
	return `half a second on {Near(SoundService:GetMixerTime() - From, 0.5)}`
end)
Show("stop-at", function()
	local Player = New(LONG)
	Player:Play()
	Player:Stop(SoundService:GetMixerTime() + 0.5)
	task.wait(0.25)
	local Going = Player.IsPlaying
	task.wait(0.5)
	local Line = `going {Going}, then {Player.IsPlaying}, half a second on {Near(Player.TimePosition, 0.5)}`
	Player:Destroy()
	return Line
end)
