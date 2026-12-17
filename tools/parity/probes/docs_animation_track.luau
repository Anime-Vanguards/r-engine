-- AnimationTrack as Roblox's reference states it (expected/docs_animation_track.txt names the pages), on a track an
-- Animator in the Workspace loads from a KeyframeSequence registered locally (KeyframeSequenceProvider's temporary id
-- for testing in Studio): Animation is the loading Animation, the read-only properties refuse writes, WeightTarget
-- defaults to 1, Length is the last keyframe's time once loaded, Looped and Priority default to the clip's, Play's
-- defaults (weight 1, speed 1) and arguments, AdjustSpeed and AdjustWeight (defaults 1), TimePosition set while
-- playing at speed 0, GetTimeOfKeyframe's earliest keyframe and its error for an unknown name, the marker signal
-- passing the marker's Value, DidLoop on a looped track, Stop moving WeightTarget to 0 and clearing IsPlaying,
-- Stopped then Ended once the fade is over, the track leaving GetPlayingAnimationTracks, and the animation-graph
-- parameter methods on a clip that isn't a graph
-- (a new track's WeightTarget: docs_animation_track_conflict.luau)
-- members: AnimationTrack.Animation, AnimationTrack.IsPlaying, AnimationTrack.Length, AnimationTrack.Looped
-- members: AnimationTrack.Priority, AnimationTrack.Speed, AnimationTrack.TimePosition, AnimationTrack.WeightCurrent
-- members: AnimationTrack:AdjustSpeed, AnimationTrack:AdjustWeight
-- members: AnimationTrack:GetMarkerReachedSignal, AnimationTrack:GetParameter, AnimationTrack:GetParameterDefaults
-- members: AnimationTrack:GetTimeOfKeyframe, AnimationTrack:Play, AnimationTrack:SetParameter, AnimationTrack:Stop
-- members: AnimationTrack.DidLoop, AnimationTrack.Ended, AnimationTrack.Stopped, Animator:GetPlayingAnimationTracks
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local function F5(Value)
	return string.format("%.5f", Value)
end
local function Outcome(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end
local function Refuses(Object, Name, Value)
	return Outcome(function()
		Object[Name] = Value
	end)
end

-- the clip: keyframes at 0, 0.1 ("Mid", with a "Hit" marker), 0.15 (also "Mid") and 0.25, looped, at Action
local Sequence = Instance.new("KeyframeSequence")
Sequence.Loop = true
Sequence.Priority = Enum.AnimationPriority.Action
for _, Spec in { { "Start", 0 }, { "Mid", 0.1 }, { "Mid", 0.15 }, { "End", 0.25 } } do
	local Keyframe = Instance.new("Keyframe")
	Keyframe.Name = Spec[1]
	Keyframe.Time = Spec[2]
	local Pose = Instance.new("Pose")
	Pose.Name = "HumanoidRootPart"
	local Moved = Instance.new("Pose")
	Moved.Name = "Torso"
	Pose:AddSubPose(Moved)
	Keyframe:AddPose(Pose)
	Keyframe.Parent = Sequence
end
local Marker = Instance.new("KeyframeMarker")
Marker.Name = "Hit"
Marker.Value = "spark"
for _, Keyframe in Sequence:GetKeyframes() do
	if Keyframe.Name == "Mid" and Keyframe.Time < 0.12 then
		Keyframe:AddMarker(Marker)
	end
end

local Model = Instance.new("Model")
local Controller = Instance.new("AnimationController")
Controller.Parent = Model
local Animator = Instance.new("Animator")
Animator.Parent = Controller
-- two parts and the joint the clip moves
local Root, Torso, Joint = Instance.new("Part"), Instance.new("Part"), Instance.new("Motor6D")
Root.Name = "HumanoidRootPart"
Root.Anchored = true
Root.Parent = Model
Torso.Name = "Torso"
Torso.Parent = Model
Joint.Part0 = Root
Joint.Part1 = Torso
Joint.Parent = Root
Model.Parent = workspace
local Animation = Instance.new("Animation")
Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
local Track = Animator:LoadAnimation(Animation)

print("animation " .. tostring(Track.Animation == Animation))
print("is-playing-new " .. tostring(Track.IsPlaying))
-- "This will return 0 until the animation has fully loaded"
for _ = 1, 300 do
	if Track.Length > 0 then
		break
	end
	task.wait()
end
print("length " .. F5(Track.Length))
-- Looped and Priority "default to the original AnimationClip value"
print("looped-from-clip " .. tostring(Track.Looped))
print("priority-from-clip " .. Track.Priority.Name)

-- the read-only properties
print("write-animation " .. Refuses(Track, "Animation", Instance.new("Animation")))
print("write-is-playing " .. Refuses(Track, "IsPlaying", true))
print("write-length " .. Refuses(Track, "Length", 3))
print("write-speed " .. Refuses(Track, "Speed", 3))
print("write-weight-current " .. Refuses(Track, "WeightCurrent", 0.5))
print("write-weight-target " .. Refuses(Track, "WeightTarget", 0.5))

-- "If multiple Keyframes share the same name, it will return the earliest one"; an unknown name errors
print("time-of-keyframe " .. F5(Track:GetTimeOfKeyframe("Mid")))
print("time-of-keyframe-end " .. F5(Track:GetTimeOfKeyframe("End")))
print("time-of-keyframe-unknown " .. Outcome(Track.GetTimeOfKeyframe, Track, "Nowhere"))

-- not an animation graph: no defaults, nothing set yet
local Defaults = Track:GetParameterDefaults()
local DefaultCount = 0
for _ in Defaults do
	DefaultCount += 1
end
print("parameter-defaults " .. typeof(Defaults) .. " " .. P.num(DefaultCount))
print("parameter-unset " .. tostring(Track:GetParameter("Blend")))
Track:SetParameter("Blend", 0.5)
print("parameter-set " .. tostring(Track:GetParameter("Blend")))
-- "Non-finite numeric values (NaN, Inf) are sanitized to 0"
Track:SetParameter("Broken", 0 / 0)
print("parameter-nan " .. tostring(Track:GetParameter("Broken")))
Track:SetParameter("Huge", math.huge)
print("parameter-inf " .. tostring(Track:GetParameter("Huge")))

local Signal = Track:GetMarkerReachedSignal("Hit")
print("marker-signal " .. typeof(Signal))
local MarkerValue = nil
Signal:Connect(function(Value)
	MarkerValue = MarkerValue or Value
end)
local Loops = 0
Track.DidLoop:Connect(function()
	Loops += 1
end)
local Events = {}
Track.Stopped:Connect(function()
	table.insert(Events, "stopped")
end)
Track.Ended:Connect(function()
	table.insert(Events, "ended")
end)

-- Play's defaults: weight 1, speed 1
Track:Play()
print("play-is-playing " .. tostring(Track.IsPlaying))
print("play-speed " .. F5(Track.Speed))
print("play-weight-target " .. F5(Track.WeightTarget))
print("playing-tracks " .. P.num(#Animator:GetPlayingAnimationTracks()))
task.wait(0.7)
-- the weight reaches the target once the 0.1 s fade is over
print("weight-current " .. F5(Track.WeightCurrent))
print("marker-value " .. tostring(MarkerValue))
print("did-loop " .. tostring(Loops > 0))
print("still-playing " .. tostring(Track.IsPlaying))

-- "freeze the animation at a desired point by setting speed to 0"
Track:AdjustSpeed(0)
print("adjust-speed-zero " .. F5(Track.Speed))
Track.TimePosition = 0.2
print("time-position " .. F5(Track.TimePosition))
task.wait(0.1)
print("time-position-frozen " .. F5(Track.TimePosition))
Track:AdjustSpeed(-1)
print("adjust-speed-negative " .. F5(Track.Speed))
Track:AdjustSpeed(2.5)
print("adjust-speed " .. F5(Track.Speed))
Track:AdjustSpeed()
print("adjust-speed-default " .. F5(Track.Speed))
Track:AdjustWeight(0.5)
print("adjust-weight " .. F5(Track.WeightTarget))
Track:AdjustWeight()
print("adjust-weight-default " .. F5(Track.WeightTarget))
Track:AdjustWeight(0.25, 0)
task.wait(0.2)
print("adjust-weight-current " .. F5(Track.WeightCurrent))

Track.Looped = false
print("looped-write " .. tostring(Track.Looped))
Track.Looped = true
Track.Priority = Enum.AnimationPriority.Action4
print("priority-write " .. Track.Priority.Name)

-- Stop moves the weight towards 0; IsPlaying is false until Play is called again
Track:Stop(0.05)
print("stop-is-playing " .. tostring(Track.IsPlaying))
print("stop-weight-target " .. F5(Track.WeightTarget))
task.wait(0.5)
-- Stopped when the track finishes playing, Ended once the fade out is over
print("events " .. table.concat(Events, " "))
-- "Fading tracks are automatically stopped and removed from this list once their blend weight reaches zero."
print("playing-tracks-after-stop " .. P.num(#Animator:GetPlayingAnimationTracks()))

-- Play with a weight and a speed
Track:Play(0, 0.5, 2)
print("play-args " .. F5(Track.WeightTarget) .. " " .. F5(Track.Speed) .. " " .. tostring(Track.IsPlaying))
task.wait(0.2)
print("play-args-weight-current " .. F5(Track.WeightCurrent))
Track:Stop(0)
Model:Destroy()
