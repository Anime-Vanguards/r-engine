-- Which way round a joint's tracks are mixed where their turns point apart: a turn has two quaternions, q and -q, and a sum of two
-- turns goes the short way between them only when the signs agree (anim_late_first_key_blend, under a higher track at half weight at
-- 1.5 s, is one such mix). Tracks of one priority, of two and three, over each other at part weights, and with no turn for the weight
-- that is left; each case has random poses of its own.
-- members: AnimationTrack:Play, AnimationTrack.Priority
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local RunService = game:GetService("RunService")
local Rng = P.rng(12262026)

local Made = 0
local function Rig()
	Made += 1
	local Model, Controller, Animator = Instance.new("Model"), Instance.new("AnimationController"), Instance.new("Animator")
	Controller.Parent = Model
	Animator.Parent = Controller
	pcall(function()
		Animator.PreferLodEnabled = false
	end)
	local Base, Arm = Instance.new("Part"), Instance.new("Part")
	Base.Name, Arm.Name = "Base", "Arm"
	Base.Anchored, Arm.CanCollide = true, false
	Base.CFrame = CFrame.new(Made * 8, 60, 0)
	Arm.CFrame = Base.CFrame
	local Joint = Instance.new("Motor6D")
	Joint.Name = "Arm"
	Joint.Part0, Joint.Part1 = Base, Arm
	Joint.Parent = Base
	Base.Parent, Arm.Parent = Model, Model
	Model.Parent = workspace
	return Animator, Joint
end
-- a clip that holds one random pose, 10 studs further each
local function Clip(Index)
	local Value = CFrame.new(10 * Index, 0, 0) * CFrame.Angles(Rng.real(-3, 3), Rng.real(-3, 3), Rng.real(-3, 3))
	local Sequence = Instance.new("KeyframeSequence")
	Sequence.Loop = false
	for Time = 0, 1 do
		local Keyframe, Base, Pose = Instance.new("Keyframe"), Instance.new("Pose"), Instance.new("Pose")
		Keyframe.Time = Time
		Base.Name, Pose.Name = "Base", "Arm"
		Base.Weight, Pose.Weight = 0, 1
		Pose.CFrame = Value
		Pose.EasingStyle = Enum.PoseEasingStyle.Linear
		Base:AddSubPose(Pose)
		Keyframe:AddPose(Base)
		Keyframe.Parent = Sequence
	end
	local Animation = Instance.new("Animation")
	Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
	return Animation
end
local Core, Movement, Action = Enum.AnimationPriority.Core, Enum.AnimationPriority.Movement, Enum.AnimationPriority.Action
local Cases = {}
-- Count cases of the tracks {weight, priority}, loaded and played in this order (Turned: played in the other)
local function Add(Label, Count, Specs, Turned)
	for Number = 1, Count do
		local Animator, Joint = Rig()
		local Tracks = {}
		for Index, Spec in Specs do
			local Track = Animator:LoadAnimation(Clip(Index))
			Track.Priority = Spec[2]
			Tracks[if Turned then #Specs + 1 - Index else Index] = { Track = Track, Weight = Spec[1] }
		end
		table.insert(Cases, { Label = `{Label} {Number}`, Joint = Joint, Tracks = Tracks })
	end
end
Add("one at half weight", 4, { { 0.5, Action } })
Add("two alike", 12, { { 1, Action }, { 1, Action } })
Add("two at a quarter and the rest", 8, { { 0.25, Action }, { 0.75, Action } })
Add("two alike, a rest left", 8, { { 0.3, Action }, { 0.3, Action } })
Add("three", 12, { { 1, Action }, { 0.5, Action }, { 0.25, Action } })
Add("three played in the other order", 8, { { 1, Action }, { 0.5, Action }, { 0.25, Action } }, true)
Add("half over one", 12, { { 1, Core }, { 0.5, Action } })
Add("half over one, played in the other order", 4, { { 1, Core }, { 0.5, Action } }, true)
Add("over one, a rest left", 10, { { 0.3, Core }, { 0.3, Action } })
Add("three priorities", 10, { { 1, Core }, { 0.4, Movement }, { 0.3, Action } })
Add("three priorities, a rest left", 10, { { 0.2, Core }, { 0.3, Movement }, { 0.3, Action } })
Add("two over two", 10, { { 0.5, Core }, { 0.5, Core }, { 0.2, Action }, { 0.3, Action } })
Add("three alike", 12, { { 1, Action }, { 1, Action }, { 1, Action } })
Add("a light one first", 12, { { 0.25, Action }, { 0.5, Action }, { 1, Action } })
Add("a light one over a heavy one, a rest left", 16, { { 0.6, Core }, { 0.1, Action } })
local Began = os.clock()
while os.clock() - Began < 5 do
	local Waiting = false
	for _, Case in Cases do
		for _, Entry in Case.Tracks do
			Waiting = Waiting or Entry.Track.Length == 0
		end
	end
	if not Waiting then
		break
	end
	task.wait()
end
for _, Case in Cases do
	for _, Entry in Case.Tracks do
		Entry.Track:Play(0, Entry.Weight, 0)
	end
end
for _ = 1, 4 do
	RunService.Heartbeat:Wait()
end
task.wait(0.05)
for _, Case in Cases do
	local Value = Case.Joint.Transform
	print(Case.Label, P.nums(Value.X, select(4, Value:GetComponents())))
end
