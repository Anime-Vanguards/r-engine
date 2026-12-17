-- KeyframeSequence and AnimationClip as Roblox's reference states them (expected/docs_keyframe_sequence.txt names the
-- pages): AddKeyframe parents a keyframe (and any other instance, without an error), GetKeyframes lists the added
-- keyframes, RemoveKeyframe parents to nil without destroying (the keyframe can be re-parented, and another instance
-- gives no error), the keyframe with the highest Time sets the clip's Length (read-only), and Loop and Priority hold
-- what is written
-- members: KeyframeSequence:AddKeyframe, KeyframeSequence:GetKeyframes, KeyframeSequence:RemoveKeyframe
-- members: AnimationClip.Length
-- not counted (only type, existence, no-error or a read-back): AnimationClip.Loop, AnimationClip.Priority
local function Outcome(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end
local function NewKeyframe(Time)
	local Keyframe = Instance.new("Keyframe")
	Keyframe.Time = Time
	return Keyframe
end

local Sequence = Instance.new("KeyframeSequence")
print("keyframes-new " .. P.num(#Sequence:GetKeyframes()))
local Start = NewKeyframe(0)
local Late = NewKeyframe(2)
local Middle = NewKeyframe(0.5)
-- "functionally identical to setting the keyframe's Instance.Parent to the KeyframeSequence"
Sequence:AddKeyframe(Start)
Sequence:AddKeyframe(Late)
Sequence:AddKeyframe(Middle)
print("add-parent " .. tostring(Start.Parent == Sequence) .. " " .. tostring(Late.Parent == Sequence))
print("keyframes-three " .. P.num(#Sequence:GetKeyframes()))
local Listed = {}
for _, Keyframe in Sequence:GetKeyframes() do
	Listed[Keyframe] = true
end
print("keyframes-members " .. tostring(Listed[Start] == true and Listed[Late] == true and Listed[Middle] == true))
print("keyframes-class " .. Sequence:GetKeyframes()[1].ClassName)

-- "The last Keyframe in the sequence, meaning the Keyframe with the highest Time property, determines the length"
print("length " .. P.num(Sequence.Length))
print("length-write " .. Outcome(function()
	(Sequence :: any).Length = 5
end))

-- "sets the keyframe's parent to nil, it does not destroy it ... it can be re-parented later"
Sequence:RemoveKeyframe(Late)
print("remove-parent " .. tostring(Late.Parent))
print("keyframes-after-remove " .. P.num(#Sequence:GetKeyframes()))
Late.Parent = Sequence
print("reparent " .. tostring(Late.Parent == Sequence) .. " " .. P.num(#Sequence:GetKeyframes()))

-- "this method will not error when called with an instance other than a Keyframe ... and will parent it successfully"
local Other = Instance.new("Folder")
print("add-other " .. Outcome(Sequence.AddKeyframe, Sequence, Other) .. " " .. tostring(Other.Parent == Sequence))
print("remove-other " .. Outcome(Sequence.RemoveKeyframe, Sequence, Other) .. " " .. tostring(Other.Parent))

-- Loop and Priority save the sequence's settings
Sequence.Loop = true
print("loop-true " .. tostring(Sequence.Loop))
Sequence.Loop = false
print("loop-false " .. tostring(Sequence.Loop))
Sequence.Priority = Enum.AnimationPriority.Action2
print("priority " .. Sequence.Priority.Name)
Sequence.Priority = Enum.AnimationPriority.Idle
print("priority-idle " .. Sequence.Priority.Name)
local Curves = Instance.new("CurveAnimation")
Curves.Loop = true
Curves.Priority = Enum.AnimationPriority.Movement
print("curve-animation " .. tostring(Curves.Loop) .. " " .. Curves.Priority.Name)
