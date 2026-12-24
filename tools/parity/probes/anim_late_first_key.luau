-- A joint whose first key comes late in a KeyframeSequence that isn't evenly keyed, read before that key: every easing, with first keys
-- from 0.5 to 10 s and a second key 1/60 to 1/2 s after them (studio_anim_sequence_edges read one, 0.2 s in). The first gap measured
-- from the first key back to the time read is up to 600 gaps long, so an easing that is carried on along it shows here.
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local RunService = game:GetService("RunService")
local Rng = P.rng(20261224)
local Style, Direction = Enum.PoseEasingStyle, Enum.PoseEasingDirection
local Eases = {
	{ Style.Linear, Direction.In },
	{ Style.Constant, Direction.In },
	{ Style.Constant, Direction.Out },
	{ Style.Constant, Direction.InOut },
	{ Style.Cubic, Direction.In },
	{ Style.Cubic, Direction.Out },
	{ Style.Cubic, Direction.InOut },
	{ Style.CubicV2, Direction.In },
	{ Style.CubicV2, Direction.Out },
	{ Style.CubicV2, Direction.InOut },
	{ Style.Bounce, Direction.In },
	{ Style.Bounce, Direction.Out },
	{ Style.Bounce, Direction.InOut },
	{ Style.Elastic, Direction.In },
	{ Style.Elastic, Direction.Out },
	{ Style.Elastic, Direction.InOut },
}
local Starts = {
	{ "0.5 s, gap 1/2", 0.5, 1 / 2 },
	{ "1 s, gap 1/30", 1, 1 / 30 },
	{ "3 s, gap 1/30", 3, 1 / 30 },
	{ "3 s, gap 1/60", 3, 1 / 60 },
	{ "10 s, gap 1/30", 10, 1 / 30 },
	{ "10 s, gap 1/60", 10, 1 / 60 },
}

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
	return Model, Animator, Joint
end
local function Clip(First, Gap, Ease)
	local Sequence = Instance.new("KeyframeSequence")
	Sequence.Loop = false
	for Index, Time in { First, First + Gap, First + Gap + 0.7 } do
		local Keyframe, Base, Pose = Instance.new("Keyframe"), Instance.new("Pose"), Instance.new("Pose")
		Keyframe.Time = Time
		Base.Name, Pose.Name = "Base", "Arm"
		Base.Weight, Pose.Weight = 0, 1
		Pose.CFrame = CFrame.new(10 * Index, 0, 0) * CFrame.Angles(Rng.real(-3, 3), Rng.real(-3, 3), Rng.real(-3, 3))
		Pose.EasingStyle, Pose.EasingDirection = Ease[1], Ease[2]
		Base:AddSubPose(Pose)
		Keyframe:AddPose(Base)
		Keyframe.Parent = Sequence
	end
	local Animation = Instance.new("Animation")
	Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
	return Animation
end
local function Settle()
	for _ = 1, 4 do
		RunService.Heartbeat:Wait()
	end
	task.wait(0.05)
end

for _, Start in Starts do
	local Label, First, Gap = table.unpack(Start)
	local Set = {}
	for _, Ease in Eases do
		local Model, Animator, Joint = Rig()
		local Track = Animator:LoadAnimation(Clip(First, Gap, Ease))
		Track.Priority = Enum.AnimationPriority.Action
		table.insert(Set, { Name = `{Ease[1].Name} {Ease[2].Name}`, Model = Model, Track = Track, Joint = Joint })
	end
	local Began = os.clock()
	while os.clock() - Began < 1 do
		local Waiting = false
		for _, Entry in Set do
			Waiting = Waiting or Entry.Track.Length == 0
		end
		if not Waiting then
			break
		end
		task.wait()
	end
	for _, Entry in Set do
		Entry.Track:Play(0, 1, 0)
	end
	Settle()
	for _, Read in { { "at 0", 0 }, { "at a third", First / 3 }, { "just before", First - 0.01 }, { "at the key", First } } do
		for _, Entry in Set do
			Entry.Track.TimePosition = Read[2]
		end
		Settle()
		for _, Entry in Set do
			local Value = Entry.Joint.Transform
			print(`{Label}, {Entry.Name}, {Read[1]}`, P.nums(Value.X, select(4, Value:GetComponents())))
		end
	end
	for _, Entry in Set do
		Entry.Track:Stop(0)
		Entry.Model:Destroy()
	end
end
