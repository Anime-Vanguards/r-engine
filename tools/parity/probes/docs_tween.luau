-- A Tween's playback as Roblox's reference states it (expected/docs_tween.txt names the pages): PlaybackState's lifecycle
-- (Begin, then Delayed when DelayTime > 0 or Playing, then Paused, Cancelled or Completed, never Begin again), Pause doing
-- nothing outside Playing, Play doing nothing while playing, Cancel keeping the properties where they are, Completed
-- firing with the state on a natural end and on Cancel but not on Pause, a second tween of the same property cancelling
-- the first, the tween ending on its targets, and Tween.Instance / Tween.TweenInfo reading back what Create was given
-- members: TweenBase.PlaybackState, TweenBase:Play, TweenBase:Pause, TweenBase:Cancel, TweenBase.Completed
-- members: Tween.Instance, Tween.TweenInfo
local TweenService = game:GetService("TweenService")
P.sync()
local function Holder()
	local Value = Instance.new("NumberValue")
	Value.Value = 0
	Value.Parent = workspace
	return Value
end
local function Watch(Tween)
	local Fired = {}
	Tween.Completed:Connect(function(State)
		table.insert(Fired, State.Name)
	end)
	return Fired
end
local function List(Fired)
	return if #Fired == 0 then "none" else table.concat(Fired, ",")
end

-- configuration reads back
local Info = TweenInfo.new(0.25, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, false, 0)
local Target = Holder()
local Tween = TweenService:Create(Target, Info, { Value = 100 })
print("instance " .. tostring(Tween.Instance == Target))
print("info " .. P.num(Tween.TweenInfo.Time) .. " " .. Tween.TweenInfo.EasingStyle.Name .. " " .. Tween.TweenInfo.EasingDirection.Name
	.. " " .. P.num(Tween.TweenInfo.RepeatCount) .. " " .. tostring(Tween.TweenInfo.Reverses) .. " " .. P.num(Tween.TweenInfo.DelayTime))
-- the three are read-only
print("write-instance-ok " .. tostring((pcall(function()
	Tween.Instance = Holder()
end))))
print("write-info-ok " .. tostring((pcall(function()
	Tween.TweenInfo = TweenInfo.new(5)
end))))
print("write-state-ok " .. tostring((pcall(function()
	Tween.PlaybackState = Enum.PlaybackState.Playing
end))))

-- "a newly created tween begins in Begin"; Play with no delay goes "directly to Playing"
local Fired = Watch(Tween)
print("created " .. Tween.PlaybackState.Name)
Tween:Play()
print("played " .. Tween.PlaybackState.Name)
task.wait(0.1)
print("midway " .. Tween.PlaybackState.Name .. " " .. tostring(Target.Value > 0 and Target.Value < 100))
-- "if playback has already started, calling Play() has no effect"
Tween:Play()
print("play-again " .. Tween.PlaybackState.Name)
task.wait(0.6)
-- the natural end: Completed, with the property on its target
print("ended " .. Tween.PlaybackState.Name .. " " .. P.num(Target.Value) .. " fired " .. List(Fired))

-- Pause halts playback without firing Completed and keeps progress; Play resumes it
local PauseTarget = Holder()
local PauseTween = TweenService:Create(PauseTarget, TweenInfo.new(0.4, Enum.EasingStyle.Linear), { Value = 100 })
local PauseFired = Watch(PauseTween)
PauseTween:Play()
task.wait(0.1)
PauseTween:Pause()
local Held = PauseTarget.Value
print("paused " .. PauseTween.PlaybackState.Name .. " " .. tostring(Held > 0 and Held < 100))
task.wait(0.2)
print("paused-held " .. PauseTween.PlaybackState.Name .. " " .. tostring(PauseTarget.Value == Held) .. " fired " .. List(PauseFired))
PauseTween:Play()
print("resumed " .. PauseTween.PlaybackState.Name)
task.wait(0.7)
print("resumed-ended " .. PauseTween.PlaybackState.Name .. " " .. P.num(PauseTarget.Value) .. " fired " .. List(PauseFired))

-- Cancel: Cancelled, Completed fires with it, and the property stays where the tween left it
local CancelTarget = Holder()
local CancelTween = TweenService:Create(CancelTarget, TweenInfo.new(0.4, Enum.EasingStyle.Linear), { Value = 100 })
local CancelFired = Watch(CancelTween)
CancelTween:Play()
task.wait(0.1)
CancelTween:Cancel()
local Left = CancelTarget.Value
print("cancelled " .. CancelTween.PlaybackState.Name .. " " .. tostring(Left > 0 and Left < 100))
task.wait(0.2)
print("cancelled-kept " .. tostring(CancelTarget.Value == Left) .. " fired " .. List(CancelFired))
-- Play after Cancel plays again to the target, taking the full duration ("never enters Begin again")
CancelTween:Play()
print("cancel-replay " .. CancelTween.PlaybackState.Name)
task.wait(0.8)
print("cancel-replay-ended " .. CancelTween.PlaybackState.Name .. " " .. P.num(CancelTarget.Value) .. " fired " .. List(CancelFired))
-- Play after the tween has finished plays it again
Tween:Play()
print("replay-after-end " .. Tween.PlaybackState.Name)
Tween:Cancel()

-- a delay: Play goes to Delayed; Pause in Delayed "will fail and the tween will play following its specified delay time"
local DelayTarget = Holder()
local DelayTween = TweenService:Create(DelayTarget, TweenInfo.new(0.2, Enum.EasingStyle.Linear, Enum.EasingDirection.In, 0, false, 0.4), { Value = 100 })
local DelayFired = Watch(DelayTween)
DelayTween:Play()
print("delayed " .. DelayTween.PlaybackState.Name)
DelayTween:Pause()
print("delayed-pause " .. DelayTween.PlaybackState.Name)
task.wait(0.1)
print("delayed-waiting " .. DelayTween.PlaybackState.Name .. " " .. P.num(DelayTarget.Value))
task.wait(1)
print("delayed-ended " .. DelayTween.PlaybackState.Name .. " " .. P.num(DelayTarget.Value) .. " fired " .. List(DelayFired))

-- Pause before playing does nothing (only Playing tweens pause)
local Idle = TweenService:Create(Holder(), TweenInfo.new(0.2), { Value = 1 })
Idle:Pause()
print("pause-begin " .. Idle.PlaybackState.Name)

-- two tweens of one property: "the initial tween will be cancelled and overwritten by the most recent tween"
local SharedTarget = Holder()
local First = TweenService:Create(SharedTarget, TweenInfo.new(0.5, Enum.EasingStyle.Linear), { Value = 100 })
local Second = TweenService:Create(SharedTarget, TweenInfo.new(0.2, Enum.EasingStyle.Linear), { Value = -50 })
local FirstFired = Watch(First)
local SecondFired = Watch(Second)
First:Play()
task.wait(0.1)
Second:Play()
task.wait(0.6)
print("conflict-first " .. First.PlaybackState.Name .. " fired " .. List(FirstFired))
print("conflict-second " .. Second.PlaybackState.Name .. " fired " .. List(SecondFired) .. " value " .. P.num(SharedTarget.Value))
