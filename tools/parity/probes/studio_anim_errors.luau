-- What the reference leaves open about Animator, AnimationTrack, Animation, CharacterMesh and HumanoidDescription, as
-- Studio records it: the messages of the documented errors (LoadAnimation outside the Workspace, StepAnimations from a
-- game script, GetTimeOfKeyframe for an unknown name, GetAnimationsAsync for a user id below 1), whether a game script
-- can read and write Animation.AnimationContent (its page says both "Requires Animation security" and security None)
-- and how it tracks AnimationId, a track's Speed and WeightCurrent before Play, the Uri a CharacterMesh id gives its
-- Content twin, and how a HumanoidDescription accessory list of several ids (with a duplicate) reads back: its ids sorted,
-- since Studio keeps no fixed order (three sessions of 2026-12-18 read the same two ids in either order)
-- members: Animator:LoadAnimation, Animator:StepAnimations, AnimationTrack:GetTimeOfKeyframe
-- members: AnimationClipProvider:GetAnimationsAsync, Animation.AnimationContent, Animation.AnimationId
-- members: AnimationTrack.Speed, AnimationTrack.WeightCurrent, CharacterMesh.MeshContent, CharacterMesh.MeshId
-- members: HumanoidDescription.HatAccessory, HumanoidDescription.BackAccessory
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local AnimationClipProvider = game:GetService("AnimationClipProvider")

local Sequence = Instance.new("KeyframeSequence")
for _, Time in { 0, 0.5 } do
	local Keyframe = Instance.new("Keyframe")
	Keyframe.Time = Time
	Keyframe.Parent = Sequence
end
local Animation = Instance.new("Animation")
Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
local Model = Instance.new("Model")
local Controller = Instance.new("AnimationController")
Controller.Parent = Model
local Animator = Instance.new("Animator")
Animator.Parent = Controller
print("load-outside-workspace " .. P.try(Animator.LoadAnimation, Animator, Animation))
Model.Parent = workspace
local Track = Animator:LoadAnimation(Animation)
print("speed-before-play " .. string.format("%.5f", Track.Speed))
print("weight-current-before-play " .. string.format("%.5f", Track.WeightCurrent))
for _ = 1, 300 do
	if Track.Length > 0 then
		break
	end
	task.wait()
end
print("time-of-keyframe-unknown " .. P.try(Track.GetTimeOfKeyframe, Track, "Nowhere"))
print("step-animations " .. P.try(Animator.StepAnimations, Animator, 0.1))
print("get-animations-negative " .. P.try(AnimationClipProvider.GetAnimationsAsync, AnimationClipProvider, -1))
Model:Destroy()

local Plain = Instance.new("Animation")
Plain.AnimationId = "rbxassetid://507766388"
print("animation-content-read " .. P.try(function()
	local Value = Plain.AnimationContent
	return Value.SourceType.Name, Value.Uri
end))
print("animation-content-write " .. P.try(function()
	Plain.AnimationContent = Content.fromAssetId(507777826)
	return Plain.AnimationId
end))

local Mesh = Instance.new("CharacterMesh")
Mesh.MeshId = 12345
print("mesh-id-to-content " .. tostring(Mesh.MeshContent.Uri))

local function Sorted(List)
	local Ids = string.split(List, ",")
	table.sort(Ids)
	return table.concat(Ids, ",")
end
local Description = Instance.new("HumanoidDescription")
Description.HatAccessory = "4819740796,4819740797"
print("hat-two [" .. Sorted(Description.HatAccessory) .. "]")
Description.BackAccessory = "4819740796, 4819740797,4819740796"
print("back-duplicate [" .. Sorted(Description.BackAccessory) .. "]")
