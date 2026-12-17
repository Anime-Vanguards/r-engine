-- parity: clips
-- Where Roblox's reference and r-engine's older measurement of AudioPlayer differ (docs_audio_player_playback.luau has the rest):
-- Play given an atTime "is scheduled against SoundService:GetMixerTime()", its time one "that this AudioPlayer should begin playing
-- at"; the measurement has the playhead move from the call. r-engine keeps the measurement until a Studio recording decides.
-- members: AudioPlayer:Play
local SoundService = game:GetService("SoundService")
local Player = Instance.new("AudioPlayer")
Player.Asset = "rbxassetid://7000000000000101"
Player.Parent = workspace
local From = os.clock()
while not Player.IsReady and os.clock() - From < 10 do
	task.wait()
end
Player:Play(SoundService:GetMixerTime() + 0.5)
task.wait(0.25)
local Before = Player.TimePosition
task.wait(0.5)
print(`play-at not yet {Before == 0}, then {math.abs(Player.TimePosition - 0.25) <= 0.1}`)
Player:Destroy()
