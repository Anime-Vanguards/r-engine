-- What a clip gives the track made of it, as Roblox's reference states it (expected/docs_animation_clip_track.txt names the
-- pages): AnimationTrack.Looped and Priority "default to the original AnimationClip value"; a Keyframe's Time is when it shows, the
-- highest one the animation's length; a KeyframeMarker's Value is passed to GetMarkerReachedSignal's function; and the providers
-- return the clip registered under a temporary id
-- members: AnimationClip.Loop, AnimationClip.Priority, Keyframe.Time, KeyframeMarker.Value
-- members: KeyframeSequenceProvider:GetKeyframeSequenceAsync, AnimationClipProvider:GetAnimationClipAsync
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local AnimationClipProvider = game:GetService("AnimationClipProvider")

local function Clip(Loop, Priority, End)
	local Sequence = Instance.new("KeyframeSequence")
	Sequence.Name = "DocsClip"
	Sequence.Loop = Loop
	Sequence.Priority = Priority
	for _, Spec in { { "Start", 0 }, { "Hit", End / 2 }, { "End", End } } do
		local Keyframe = Instance.new("Keyframe")
		Keyframe.Name = Spec[1]
		Keyframe.Time = Spec[2]
		local Pose, Moved = Instance.new("Pose"), Instance.new("Pose")
		Pose.Name = "HumanoidRootPart"
		Moved.Name = "Torso"
		Pose:AddSubPose(Moved)
		Keyframe:AddPose(Pose)
		if Spec[1] == "Hit" then
			local Marker = Instance.new("KeyframeMarker")
			Marker.Name = "Strike"
			Marker.Value = "spark"
			Keyframe:AddMarker(Marker)
		end
		Keyframe.Parent = Sequence
	end
	return Sequence
end

local Model = Instance.new("Model")
local Controller = Instance.new("AnimationController")
Controller.Parent = Model
local Animator = Instance.new("Animator")
Animator.Parent = Controller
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

local function Track(Sequence)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
	local Made = Animator:LoadAnimation(Animation)
	local Start = os.clock()
	while Made.Length == 0 and os.clock() - Start < 5 do
		task.wait()
	end
	return Made
end
local Looped = Track(Clip(true, Enum.AnimationPriority.Movement, 0.5))
local Once = Track(Clip(false, Enum.AnimationPriority.Action2, 0.25))
Show("loop", function()
	return `{Looped.Looped} {Once.Looped}`
end)
Show("priority", function()
	return `{Looped.Priority.Name} {Once.Priority.Name}`
end)
-- "the Keyframe with the highest time value in a KeyframeSequence is used to determine the length of the animation"
Show("length", function()
	return string.format("%.3f %.3f", Looped.Length, Once.Length)
end)
Show("time-of-keyframe", function()
	return string.format("%.3f %.3f %.3f", Looped:GetTimeOfKeyframe("Start"), Looped:GetTimeOfKeyframe("Hit"), Looped:GetTimeOfKeyframe("End"))
end)
-- "this value will be passed into the connected function"
Show("marker-value", function()
	local Given = {}
	Once:GetMarkerReachedSignal("Strike"):Connect(function(Value)
		table.insert(Given, Value)
	end)
	Once:Play()
	task.wait(0.6)
	return table.concat(Given, " ")
end)
Looped:Stop()
Once:Stop()

-- "Returns a KeyframeSequence based on the specified assetId"; "Fetches an AnimationClip based on the specified assetId"
Show("get-keyframe-sequence", function()
	local Id = KeyframeSequenceProvider:RegisterKeyframeSequence(Clip(true, Enum.AnimationPriority.Idle, 0.75))
	local Sequence = KeyframeSequenceProvider:GetKeyframeSequenceAsync(Id)
	return `{Sequence.ClassName} {#Sequence:GetKeyframes()} keyframes loop {Sequence.Loop} {Sequence.Priority.Name}`
end)
Show("get-animation-clip", function()
	local Id = AnimationClipProvider:RegisterAnimationClip(Clip(false, Enum.AnimationPriority.Core, 1))
	local Sequence = AnimationClipProvider:GetAnimationClipAsync(Id)
	return `{Sequence.ClassName} {#Sequence:GetKeyframes()} keyframes loop {Sequence.Loop} {Sequence.Priority.Name}`
end)
Model:Destroy()
