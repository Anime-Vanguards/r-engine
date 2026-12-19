-- KeyframeSequenceProvider as Roblox's reference states it (expected/docs_keyframe_sequence_provider.txt names the
-- page): RegisterActiveKeyframeSequence generates an active:// URL and RegisterKeyframeSequence a temporary content id,
-- both usable as an Animation's AnimationId
-- members: KeyframeSequenceProvider:RegisterActiveKeyframeSequence, KeyframeSequenceProvider:RegisterKeyframeSequence
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")

local Sequence = Instance.new("KeyframeSequence")
local Keyframe = Instance.new("Keyframe")
Keyframe.Time = 1
Keyframe.Parent = Sequence

-- one line a step: what it gives, or the error it raises (a refused step ends its own line, not the probe)
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then Value else "error " .. P.err(Value)))
end

-- "this function generates an active:// URL instead of a hash"
local function Active()
	return KeyframeSequenceProvider:RegisterActiveKeyframeSequence(Sequence)
end
Show("active-type", function()
	return typeof(Active())
end)
Show("active-scheme", function()
	return string.sub(Active(), 1, 9)
end)
-- "The ID generated can be used in an Animation.AnimationId property for testing."
local Animation = Instance.new("Animation")
local function AsAnimationId(Id)
	Animation.AnimationId = Id
	return tostring(Animation.AnimationId == Id)
end
Show("active-as-animation-id", function()
	return AsAnimationId(Active())
end)

-- "this function generates a hash instead of an active:// URL"
local function Hashed()
	return KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
end
Show("hash-type", function()
	return typeof(Hashed())
end)
Show("hash-not-active", function()
	return tostring(string.sub(Hashed(), 1, 9) ~= "active://")
end)
Show("hash-as-animation-id", function()
	return AsAnimationId(Hashed())
end)
