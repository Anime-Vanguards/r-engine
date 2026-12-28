-- The audio mixer's clock (E15): SoundService:GetMixerTime (seconds less 2^32, in 1,024-sample blocks at 48 kHz, moving on between
-- and within frames), and AudioPlayer's scheduled Play(t) / Stop(t) with their action ids (one count a session, from 0) and Cancel; a
-- server raises for a time. A client's mixer runs in real time: the lines print ranges, and every wait is in seconds, so that no line
-- depends on how many frames a second the session steps.
P.sync()
local function Wait(Seconds)
	local From = os.clock()
	while os.clock() - From < Seconds do
		task.wait()
	end
end
local SoundService = game:GetService("SoundService")
local Offset = 4294967296
local Mixer = SoundService:GetMixerTime()
print("type", typeof(Mixer), "seconds in 0..1e6", Mixer + Offset > 0 and Mixer + Offset < 1e6)
local function Block(Value)
	local Samples = (Value + Offset) * 48000
	return math.abs(Samples / 1024 - math.round(Samples / 1024)) < 1e-3, math.abs(Samples / 128 - math.round(Samples / 128)) < 1e-3
end
local Steps = {}
local Last = Mixer
local From = os.clock()
while os.clock() - From < 0.4 or Last == Mixer and os.clock() - From < 5 do
	task.wait()
	local Now = SoundService:GetMixerTime()
	if Now > Last then
		table.insert(Steps, math.round((Now - Last) * 48000 / 1024 * 1000) / 1000)
	end
	Last = Now
end
local Whole = true
for _, Step in Steps do
	Whole = Whole and Step == math.floor(Step)
end
-- (how often it was seen to move, and how far, follow how busy the computer is)
print("moves on", Last > Mixer, "by whole blocks", Whole)
local Before = SoundService:GetMixerTime()
local C0 = os.clock()
while os.clock() - C0 < 1 and SoundService:GetMixerTime() == Before do
end
print("moves within a frame", SoundService:GetMixerTime() > Before)
-- scheduled plays and stops
local A = Instance.new("AudioPlayer")
A.Asset = "rbxasset://sounds/action_falling.ogg"
A.Parent = workspace
while not A.IsReady do
	task.wait()
end
A.Changed:Connect(function(Property)
	if Property == "IsPlaying" then
		print(`  Changed IsPlaying {A.IsPlaying}`)
	end
end)
local Ok, Play = pcall(A.Play, A, SoundService:GetMixerTime() + 0.3)
print("play ahead", Ok, if Ok then "an id" else P.err(Play), A.IsPlaying)
if not Ok then
	print("stop ahead", P.try(A.Stop, A, SoundService:GetMixerTime() + 0.3))
	print("play now", P.try(A.Play, A), A.IsPlaying)
	print("cancel", A:Cancel(0), A:Cancel(-1))
	task.wait()
	A:Stop()
	task.wait()
	A:Destroy()
	return
end
print("id type", typeof(Play), "cancel it", A:Cancel(Play), A:Cancel(Play))
Wait(0.1)
print("played from the call", A.IsPlaying, A.TimePosition > 0.03)
local Asked = SoundService:GetMixerTime()
local From = os.clock()
local Stop = A:Stop(Asked + 0.3)
print("stop ahead", Stop == Play + 1, A.IsPlaying)
-- (until it stops; 5 seconds is a limit for an engine that never does)
local Playing = Asked
while A.IsPlaying and os.clock() - From < 5 do
	Playing = SoundService:GetMixerTime()
	task.wait()
end
-- (by the mixer's clock, which it stops on: after the last frame that saw it play and before this one, however long the frame between
-- them was; its Changed comes in the same frame, later)
local Stopped = SoundService:GetMixerTime()
Wait(0.1)
print("stopped a quarter to half a second on", Stopped - Asked >= 0.25 and Playing - Asked <= 0.5, "cancel after", A:Cancel(Stop))
local Kept = A.TimePosition
print("position kept", Kept > 0.3, A.TimePosition == Kept)
local Third = A:Stop(SoundService:GetMixerTime() + 10)
print("stop far ahead", Third == Stop + 1, "cancelled", A:Cancel(Third), A:Cancel(Third))
print("play past", P.try(A.Play, A, SoundService:GetMixerTime() - 1), A.IsPlaying)
print("stop past", P.try(A.Stop, A, SoundService:GetMixerTime() - 1), A.IsPlaying)
local B = Instance.new("AudioPlayer")
local Fourth = B:Stop(SoundService:GetMixerTime() + 5)
print("another player counts on", Fourth == Third + 1, B:Cancel(Fourth))
B:Destroy()
task.wait()
A:Destroy()
