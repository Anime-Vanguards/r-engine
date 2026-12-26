-- Animator:StepAnimations on an Animator that is destroyed (alone, with its controller or its model), whose model was taken out or whose
-- rig has no joint that holds its parts together: no time, fade, pose or Ended comes of it, only a Stop's Stopped. Another Animator is
-- stepped before the second try. Runs unchanged in Studio (the command bar or a plugin, in an edit session) and here in edit mode;
-- unstepped.txt is what Studio 0.751 returned (2026-12-26).
local Provider = game:GetService("KeyframeSequenceProvider")
local Out = {}
local Clip = Instance.new("KeyframeSequence")
Clip.Loop = true
for _, Time in { 0, 5 } do
	local Keyframe, Base, Arm = Instance.new("Keyframe"), Instance.new("Pose"), Instance.new("Pose")
	Keyframe.Time, Base.Name, Base.Weight, Arm.Name, Arm.CFrame = Time, "Base", 0, "Arm", CFrame.new(3, 0, 0)
	Arm.Parent, Base.Parent, Keyframe.Parent = Base, Keyframe, Clip
end
local Id = Provider:RegisterKeyframeSequence(Clip)
local function Rig()
	local One = { Model = Instance.new("Model"), Fired = {} } :: any
	for _, Name in { "Base", "Arm" } do
		local Part = Instance.new("Part")
		Part.Name, Part.Anchored, Part.Parent = Name, Name == "Base", One.Model
		One[Name] = Part
	end
	One.Joint, One.Controller, One.Animator = Instance.new("Motor6D"), Instance.new("AnimationController"), Instance.new("Animator")
	One.Joint.Part0, One.Joint.Part1, One.Joint.Parent = One.Base, One.Arm, One.Base
	One.Animator.Parent, One.Controller.Parent, One.Model.Parent = One.Controller, One.Model, workspace
	local Animation = Instance.new("Animation")
	Animation.AnimationId = Id
	One.Track = One.Animator:LoadAnimation(Animation)
	for _, Name in { "Stopped", "Ended" } do
		One.Track[Name]:Connect(function() table.insert(One.Fired, Name) end)
	end
	One.Track:Play(0)
	One.Animator:StepAnimations(0.1)
	return One
end
local function Say(What, One)
	task.wait()
	local Track = One.Track
	table.insert(Out, string.format("%s: playing %s weight %.3f time %.3f listed %d x %.3f fired %s", What, tostring(Track.IsPlaying), Track.WeightCurrent, Track.TimePosition,
		#One.Animator:GetPlayingAnimationTracks(), One.Joint.Transform.X, if #One.Fired == 0 then "nothing" else table.concat(One.Fired, " ")))
end
-- (the first track waits for the clip)
local First = Rig()
repeat
	task.wait()
until First.Track.Length > 0
First.Model:Destroy()
for _, Way in {
	{ "as it is", function() end },
	{ "Animator destroyed", function(One) One.Animator:Destroy() end },
	{ "controller destroyed", function(One) One.Controller:Destroy() end },
	{ "model destroyed", function(One) One.Model:Destroy() end },
	{ "model taken out", function(One) One.Model.Parent = nil end },
	{ "joint disabled", function(One) One.Joint.Enabled = false end },
	{ "arm destroyed", function(One) One.Arm:Destroy() end },
} do
	local Name, Change = Way[1] :: string, Way[2] :: any
	local One, Other = Rig(), Rig()
	Change(One)
	One.Animator:StepAnimations(0.1)
	Say(`{Name}, stepped`, One)
	Other.Animator:StepAnimations(0.1)
	One.Animator:StepAnimations(0.1)
	Say(`{Name}, stepped after another`, One)
	One.Track:Stop(0.2)
	One.Animator:StepAnimations(0.1)
	Say(`{Name}, stopped and stepped`, One)
	One.Animator:StepAnimations(0.15)
	One.Animator:StepAnimations(0.05)
	Say(`{Name}, stepped past the fade`, One)
	One.Model:Destroy()
	Other.Model:Destroy()
end
return table.concat(Out, "\n")
