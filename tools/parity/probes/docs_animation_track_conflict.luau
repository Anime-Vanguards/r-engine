-- What Roblox's reference states of a new track's WeightTarget, and of DidLoop where steps land exactly on the clip's end
-- (expected/docs_animation_track_conflict.txt names the page), kept apart from docs_animation_track.luau: an older measurement
-- kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: AnimationTrack.WeightTarget, AnimationTrack.DidLoop
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local function F5(Value)
	return string.format("%.5f", Value)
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

-- WeightTarget "has a default value of 1"
print("weight-target-new " .. F5(Track.WeightTarget))

-- DidLoop "fires whenever a looped AnimationTrack completes a loop, on the next update" (0.25 s is 15 frames at 60 a second)
local Loops = 0
Track.DidLoop:Connect(function()
	Loops += 1
end)
Track:Play()
task.wait(0.7)
print("did-loop " .. tostring(Loops > 0))
Track:Stop(0)
Model:Destroy()
