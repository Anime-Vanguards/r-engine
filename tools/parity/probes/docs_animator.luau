-- Animator and Animation as Roblox's reference states them (expected/docs_animator.txt names the pages):
-- PreferLodEnabled defaults to true, EvaluationThrottled is a read-only boolean, a new Animator has no playing tracks
-- and no track for an id, LoadAnimation throws outside the Workspace and returns a new AnimationTrack on every call,
-- GetTrackByAnimationId returns the first track loaded for an id (nil for an id never loaded), AnimationPlayed fires
-- with the track Play starts, GetPlayingAnimationTracks lists it, StepAnimations refuses a game script, and
-- AnimationId holds the content id written
-- members: Animator.EvaluationThrottled, Animator.PreferLodEnabled, Animator:GetPlayingAnimationTracks
-- members: Animator:GetTrackByAnimationId, Animator:LoadAnimation, Animator:StepAnimations, Animator.AnimationPlayed
-- not counted (only type, existence, no-error or a read-back): Animation.AnimationId
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local function Outcome(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end

-- Animation.AnimationId: the asset id the Animation references
local Animation = Instance.new("Animation")
Animation.AnimationId = "rbxassetid://507766388"
print("animation-id " .. Animation.AnimationId)

local Model = Instance.new("Model")
local Controller = Instance.new("AnimationController")
Controller.Parent = Model
local Animator = Instance.new("Animator")
Animator.Parent = Controller
-- "When true (the default)"
print("prefer-lod-default " .. tostring(Animator.PreferLodEnabled))
Animator.PreferLodEnabled = false
print("prefer-lod-write " .. tostring(Animator.PreferLodEnabled))
print("throttled-type " .. typeof(Animator.EvaluationThrottled))
print("throttled-write " .. Outcome(function()
	(Animator :: any).EvaluationThrottled = true
end))
print("playing-new " .. typeof(Animator:GetPlayingAnimationTracks()) .. " " .. P.num(#Animator:GetPlayingAnimationTracks()))
-- "If no matching track exists, it returns nil."
print("track-by-id-none " .. tostring(Animator:GetTrackByAnimationId("rbxassetid://507766388")))

-- a locally registered clip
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
print("load " .. First.ClassName)
-- "Calling LoadAnimation() always creates a new AnimationTrack instance"
local Second = Animator:LoadAnimation(Registered)
print("load-new-track " .. tostring(First ~= Second))
-- "If multiple tracks have been loaded for the same animation ID, this method returns the first match."
print("track-by-id " .. tostring(Animator:GetTrackByAnimationId(Registered.AnimationId) == First))
print("track-by-id-other " .. tostring(Animator:GetTrackByAnimationId("rbxassetid://507766388")))
-- loaded but not playing: not in the list
print("playing-loaded " .. P.num(#Animator:GetPlayingAnimationTracks()))

local Played = {}
Animator.AnimationPlayed:Connect(function(Track)
	table.insert(Played, Track)
end)
Second:Play()
task.wait(0.1)
print("animation-played " .. P.num(#Played) .. " " .. tostring(Played[1] == Second))
local Playing = Animator:GetPlayingAnimationTracks()
print("playing " .. P.num(#Playing) .. " " .. tostring(Playing[1] == Second))

-- "This method requires Plugin-level security ... Regular Script and LocalScript instances cannot call this method."
print("step-animations " .. Outcome(Animator.StepAnimations, Animator, 0.1))
Second:Stop(0)
Model:Destroy()
