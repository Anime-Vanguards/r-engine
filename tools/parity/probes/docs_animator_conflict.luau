-- What Roblox's reference states of LoadAnimation outside the Workspace, and GetTrackByAnimationId of a track loaded
-- and never played (expected/docs_animator_conflict.txt names the page), kept apart from docs_animator.luau: an older
-- measurement kept by r-engine's tests disagrees, so r-engine stays as it is until Studio is recorded.
-- members: Animator:LoadAnimation, Animator:GetTrackByAnimationId
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local function Outcome(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end
local Model = Instance.new("Model")
local Controller = Instance.new("AnimationController")
Controller.Parent = Model
local Animator = Instance.new("Animator")
Animator.Parent = Controller
local Sequence = Instance.new("KeyframeSequence")
Sequence.Loop = true
for _, Time in { 0, 0.5 } do
	local Keyframe = Instance.new("Keyframe")
	Keyframe.Time = Time
	local Pose = Instance.new("Pose")
	Pose.Name = "HumanoidRootPart"
	Keyframe:AddPose(Pose)
	Keyframe.Parent = Sequence
end
local Registered = Instance.new("Animation")
Registered.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
-- "the Animator must be in the Workspace before making a call to LoadAnimation() or else it will be unable to retrieve
-- the AnimationClipProvider service and throw an error"
print("load-outside-workspace " .. Outcome(Animator.LoadAnimation, Animator, Registered))
Model.Parent = workspace
local First = Animator:LoadAnimation(Registered)
-- "If multiple tracks have been loaded for the same animation ID, this method returns the first match."
print("track-by-id " .. tostring(Animator:GetTrackByAnimationId(Registered.AnimationId) == First))
