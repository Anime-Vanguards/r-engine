-- KeyframeSequenceProvider as Roblox's reference states it (expected/docs_keyframe_sequence_provider.txt names the
-- page): RegisterActiveKeyframeSequence generates an active:// URL and RegisterKeyframeSequence a temporary content id,
-- both usable as an Animation's AnimationId
-- members: KeyframeSequenceProvider:RegisterActiveKeyframeSequence, KeyframeSequenceProvider:RegisterKeyframeSequence
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")

local Sequence = Instance.new("KeyframeSequence")
local Keyframe = Instance.new("Keyframe")
Keyframe.Time = 1
Keyframe.Parent = Sequence

-- "this function generates an active:// URL instead of a hash"
local Active = KeyframeSequenceProvider:RegisterActiveKeyframeSequence(Sequence)
print("active-type " .. typeof(Active))
print("active-scheme " .. string.sub(Active, 1, 9))
-- "The ID generated can be used in an Animation.AnimationId property for testing."
local Animation = Instance.new("Animation")
Animation.AnimationId = Active
print("active-as-animation-id " .. tostring(Animation.AnimationId == Active))

-- "this function generates a hash instead of an active:// URL"
local Hashed = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
print("hash-type " .. typeof(Hashed))
print("hash-not-active " .. tostring(string.sub(Hashed, 1, 9) ~= "active://"))
Animation.AnimationId = Hashed
print("hash-as-animation-id " .. tostring(Animation.AnimationId == Hashed))
