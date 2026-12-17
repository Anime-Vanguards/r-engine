-- AnimationClipProvider as Roblox's reference states it (expected/docs_animation_clip_provider.txt names the page):
-- RegisterActiveAnimationClip generates an active:// URL and RegisterAnimationClip a temporary content id (not an
-- active:// URL), for a KeyframeSequence and a CurveAnimation alike, both usable as an Animation's AnimationId; and
-- GetAnimationsAsync errors for a user id that isn't positive (the deprecated GetAnimations' page: "The userId must
-- be a positive number; otherwise the call errors", and GetAnimationsAsync "behaves identically")
-- members: AnimationClipProvider:RegisterActiveAnimationClip, AnimationClipProvider:RegisterAnimationClip
-- members: AnimationClipProvider:GetAnimationsAsync
local AnimationClipProvider = game:GetService("AnimationClipProvider")

local Sequence = Instance.new("KeyframeSequence")
local Keyframe = Instance.new("Keyframe")
Keyframe.Time = 1
Keyframe.Parent = Sequence
local Curves = Instance.new("CurveAnimation")

local Active = AnimationClipProvider:RegisterActiveAnimationClip(Sequence)
print("active-type " .. typeof(Active))
print("active-scheme " .. string.sub(Active, 1, 9))
print("active-curves-scheme " .. string.sub(AnimationClipProvider:RegisterActiveAnimationClip(Curves), 1, 9))
local Animation = Instance.new("Animation")
Animation.AnimationId = Active
print("active-as-animation-id " .. tostring(Animation.AnimationId == Active))

local Hashed = AnimationClipProvider:RegisterAnimationClip(Sequence)
print("hash-type " .. typeof(Hashed))
print("hash-not-active " .. tostring(string.sub(Hashed, 1, 9) ~= "active://"))
print("hash-curves-type " .. typeof(AnimationClipProvider:RegisterAnimationClip(Curves)))
Animation.AnimationId = Hashed
print("hash-as-animation-id " .. tostring(Animation.AnimationId == Hashed))

print("get-animations-negative " .. (if pcall(AnimationClipProvider.GetAnimationsAsync, AnimationClipProvider, -1) then "ok" else "error"))
print("get-animations-zero " .. (if pcall(AnimationClipProvider.GetAnimationsAsync, AnimationClipProvider, 0) then "ok" else "error"))
