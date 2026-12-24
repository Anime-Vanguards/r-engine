-- An Elastic Out key that is read long before its time (anim_late_first_key: the easing is carried on past the key and overflows, and the
-- joint reads as if nothing posed it): what is left of the joint's other tracks then, and how far before the key that starts.
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local RunService = game:GetService("RunService")
local Rng = P.rng(12242026)
local Elastic, Linear = Enum.PoseEasingStyle.Elastic, Enum.PoseEasingStyle.Linear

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
	Joint.Transform = CFrame.new(-1, 0, 0)
	Joint.Parent = Base
	Base.Parent, Arm.Parent = Model, Model
	Model.Parent = workspace
	return Animator, Joint
end
local function Any()
	return CFrame.Angles(Rng.real(-3, 3), Rng.real(-3, 3), Rng.real(-3, 3))
end
-- keys at each of Times, 10 studs further each
local function Clip(Times, Style)
	local Sequence = Instance.new("KeyframeSequence")
	Sequence.Loop = false
	for Index, Time in Times do
		local Keyframe, Base, Pose = Instance.new("Keyframe"), Instance.new("Pose"), Instance.new("Pose")
		Keyframe.Time = Time
		Base.Name, Pose.Name = "Base", "Arm"
		Base.Weight, Pose.Weight = 0, 1
		Pose.CFrame = CFrame.new(10 * Index, 0, 0) * Any()
		Pose.EasingStyle, Pose.EasingDirection = Style, Enum.PoseEasingDirection.Out
		Base:AddSubPose(Pose)
		Keyframe:AddPose(Base)
		Keyframe.Parent = Sequence
	end
	local Animation = Instance.new("Animation")
	Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
	return Animation
end
local Late, Held = { 1, 1 + 1 / 30, 1.8 }, { 0, 1, 1.7 }
local Core, Action = Enum.AnimationPriority.Core, Enum.AnimationPriority.Action
local Cases = {}
-- {clip's times, style, weight, priority} of each track, played in this order
local function Add(Label, ...)
	local Animator, Joint = Rig()
	local Tracks = {}
	for _, Spec in { ... } do
		local Track = Animator:LoadAnimation(Clip(Spec[1], Spec[2]))
		Track.Priority = Spec[4]
		table.insert(Tracks, { Track = Track, Weight = Spec[3] })
	end
	table.insert(Cases, { Label = Label, Joint = Joint, Tracks = Tracks })
end
Add("alone", { Late, Elastic, 1, Action })
Add("alone at half weight", { Late, Elastic, 0.5, Action })
Add("over a lower track", { Held, Linear, 1, Core }, { Late, Elastic, 1, Action })
Add("at half weight over a lower track", { Held, Linear, 1, Core }, { Late, Elastic, 0.5, Action })
Add("under a higher track", { Late, Elastic, 1, Core }, { Held, Linear, 1, Action })
Add("under a higher track at half weight", { Late, Elastic, 1, Core }, { Held, Linear, 0.5, Action })
Add("before an equal track", { Late, Elastic, 1, Action }, { Held, Linear, 1, Action })
Add("after an equal track", { Held, Linear, 1, Action }, { Late, Elastic, 1, Action })
for _, Gaps in { 2, 3, 4, 5, 6, 8, 10, 11, 12, 12.5, 13, 14 } do
	Add(`{Gaps} gaps before`, { { Gaps / 32, (Gaps + 1) / 32, 1.8 }, Elastic, 1, Action })
end
local Began = os.clock()
while os.clock() - Began < 1 do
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
local function Settle()
	for _ = 1, 4 do
		RunService.Heartbeat:Wait()
	end
	task.wait(0.05)
end
for _, Case in Cases do
	for _, Entry in Case.Tracks do
		Entry.Track:Play(0, Entry.Weight, 0)
	end
end
Settle()
for _, Time in { 0, 1.5 } do
	for _, Case in Cases do
		for _, Entry in Case.Tracks do
			Entry.Track.TimePosition = Time
		end
	end
	Settle()
	for _, Case in Cases do
		local Value = Case.Joint.Transform
		print(`{Case.Label}, at {Time}`, P.nums(Value.X, select(4, Value:GetComponents())))
	end
end
