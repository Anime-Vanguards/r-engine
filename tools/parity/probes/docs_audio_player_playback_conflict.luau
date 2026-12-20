-- Where Roblox's reference and r-engine's older measurement of AudioPlayer differ (docs_audio_player_playback.luau has the rest):
-- Play given an atTime "is scheduled against SoundService:GetMixerTime()", its time one "that this AudioPlayer should begin playing
-- at"; the measurement has the playhead move from the call, and so does Studio (the expected file). On one of Studio's own sound files (10 seconds long), which a play test
-- loads: our own test tones are no asset there.
-- members: AudioPlayer:Play
local SoundService = game:GetService("SoundService")
local Player = Instance.new("AudioPlayer")
Player.Asset = "rbxasset://sounds/action_falling.ogg"
Player.Parent = workspace
local From = os.clock()
while not Player.IsReady and os.clock() - From < 10 do
	task.wait()
end
print(`ready {Player.IsReady}, {math.round(Player.TimeLength)} seconds long`)
local Answer = Player:Play(SoundService:GetMixerTime() + 0.5)
print(`play-at answers a {typeof(Answer)}, playing at the call {Player.IsPlaying}`)
task.wait(0.25)
local Before = Player.TimePosition
print(`half way there: playing {Player.IsPlaying}, at the start {Before == 0}, a quarter second in {math.abs(Before - 0.25) <= 0.1}`)
task.wait(0.5)
local After = Player.TimePosition
print(`play-at not yet {Before == 0}, then {math.abs(After - 0.25) <= 0.1}`)
print(`a quarter second past it: playing {Player.IsPlaying}, {if math.abs(After - 0.25) <= 0.1 then "a quarter second in" elseif math.abs(After - 0.75) <= 0.1 then "three quarters in" else "elsewhere"}`)
Player:Destroy()
