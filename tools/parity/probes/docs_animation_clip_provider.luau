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

-- one line a step: what it gives, or the error it raises (a refused step ends its own line, not the probe)
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then Value else "error " .. P.err(Value)))
end

local Animation = Instance.new("Animation")
local function AsAnimationId(Id)
	Animation.AnimationId = Id
	return tostring(Animation.AnimationId == Id)
end
local function Active(Clip)
	return AnimationClipProvider:RegisterActiveAnimationClip(Clip)
end
Show("active-type", function()
	return typeof(Active(Sequence))
end)
Show("active-scheme", function()
	return string.sub(Active(Sequence), 1, 9)
end)
Show("active-curves-scheme", function()
	return string.sub(Active(Curves), 1, 9)
end)
Show("active-as-animation-id", function()
	return AsAnimationId(Active(Sequence))
end)

local function Hashed(Clip)
	return AnimationClipProvider:RegisterAnimationClip(Clip)
end
Show("hash-type", function()
	return typeof(Hashed(Sequence))
end)
Show("hash-not-active", function()
	return tostring(string.sub(Hashed(Sequence), 1, 9) ~= "active://")
end)
Show("hash-curves-type", function()
	return typeof(Hashed(Curves))
end)
Show("hash-as-animation-id", function()
	return AsAnimationId(Hashed(Sequence))
end)

print("get-animations-negative " .. (if pcall(AnimationClipProvider.GetAnimationsAsync, AnimationClipProvider, -1) then "ok" else "error"))
print("get-animations-zero " .. (if pcall(AnimationClipProvider.GetAnimationsAsync, AnimationClipProvider, 0) then "ok" else "error"))
