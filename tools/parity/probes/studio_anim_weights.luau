-- What weights do to a joint's Transform: a Pose's own Weight (deprecated, still kept), and the weights of tracks that play together.
-- Roblox's reference: "The pose that is shown at any point in time is determined by the weighted average of all the Poses and the
-- WeightCurrent of each AnimationTrack" at the same priority, and "no movement will be visible on an AnimationTrack with a weight of 0"
-- (AnimationTrack:AdjustWeight); no page says what a lone track of part weight shows, nor what a Pose's Weight does. Every joint
-- starts with a Transform of X -1. What each block decides:
--   pose: poses of Weight 1 to 0, one per joint; change: a Weight that differs between the two keys; parent: the Weight of the pose above
--   track: one track at weights 1 to 0; adjust: one brought to a weight by AdjustWeight
--   two, three: tracks of one priority at once, moving and turning the joint; mix: one of them with a pose of Weight 0.5 or 0
--   over: a track of a higher priority at weights 1, 0.5 and 0 over a lower one, and one whose pose has Weight 0.5 or 0
-- members: AnimationTrack:AdjustWeight, AnimationTrack.WeightCurrent, AnimationTrack.WeightTarget
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local RunService = game:GetService("RunService")
-- one guard per step: what the engine lacks prints an error on its own line and the rest still runs
local function Step(Label, Function)
	local Ok, Message = pcall(Function)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end
local function Turn(Value)
	return P.nums(select(4, Value:GetComponents()))
end
local function Whole(Value)
	return P.nums(Value:GetComponents())
end
-- an Animator in a model of its own whose anchored root holds one part per name, each by a Motor6D; Joints is by name
local Made = 0
local function Rig(Names)
	local Model, Controller, Animator = Instance.new("Model"), Instance.new("AnimationController"), Instance.new("Animator")
	Controller.Parent = Model
	Animator.Parent = Controller
	pcall(function()
		Animator.PreferLodEnabled = false
	end)
	Made += 1
	local Root = Instance.new("Part")
	Root.Name = "Base"
	Root.Anchored = true
	Root.CFrame = CFrame.new(Made * 8, 20, 0)
	Root.Parent = Model
	local Joints = {}
	for _, Name in Names do
		local Part, Joint = Instance.new("Part"), Instance.new("Motor6D")
		Part.Name = Name
		Part.CanCollide = false
		Part.CFrame = Root.CFrame
		Part.Parent = Model
		Joint.Name = Name
		Joint.Part0 = Root
		Joint.Part1 = Part
		Joint.Parent = Root
		Joints[Name] = Joint
	end
	Model.Parent = workspace
	return { Model = Model, Animator = Animator, Root = Root, Joints = Joints }
end
-- a sequence of the keys {Time, {Name = CFrame or {CFrame, Style, Direction, Weight}}}, each pose under the root's (Weight 0)
local function Sequence(Keys, Order)
	local Clip = Instance.new("KeyframeSequence")
	Clip.Loop = false
	for _, Key in Keys do
		local Keyframe, Base = Instance.new("Keyframe"), Instance.new("Pose")
		Keyframe.Time = Key[1]
		Base.Name = "Base"
		Base.Weight = 0
		for _, Name in Order do
			local Spec = Key[2][Name]
			if Spec then
				if typeof(Spec) == "CFrame" then
					Spec = { Spec }
				end
				local Pose = Instance.new("Pose")
				Pose.Name = Name
				Pose.CFrame = Spec[1]
				Pose.EasingStyle = Spec[2] or Enum.PoseEasingStyle.Linear
				Pose.EasingDirection = Spec[3] or Enum.PoseEasingDirection.In
				Pose.Weight = Spec[4] or 1
				Base:AddSubPose(Pose)
			end
		end
		Keyframe:AddPose(Base)
		Keyframe.Parent = Clip
	end
	return Clip
end
-- a few frames and a little time, so the Animator has shown what was set
local function Settle()
	for _ = 1, 4 do
		RunService.Heartbeat:Wait()
	end
	task.wait(0.05)
end
local function Load(Animator, Clip)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Clip)
	local Track = Animator:LoadAnimation(Animation)
	local Start = os.clock()
	while Track.Length == 0 and os.clock() - Start < 10 do
		task.wait()
	end
	return Track
end
-- plays a track stopped (speed 0), with no fade, and waits until its weight is there
local function Hold(Track, Weight)
	Track:Play(0, Weight or 1, 0)
	local Start = os.clock()
	repeat
		Settle()
	until Track.WeightCurrent == Track.WeightTarget or os.clock() - Start > 5
end
local A = CFrame.new(4, 1, -2) * CFrame.Angles(0, 1, 0)
local B = CFrame.new(2, -3, 0.5) * CFrame.Angles(0.9, 0, 0.4)
local C = CFrame.new(-1, 0.3, 6) * CFrame.Angles(-0.5, 2, 1)
print("given A " .. Whole(A))
print("given B " .. Whole(B))
print("given C " .. Whole(C))
-- the joint "Arm" held at one pose of this weight
local function Still(Value, Weight)
	local Spec = { Value, nil, nil, Weight }
	return Sequence({ { 0, { Arm = Spec } }, { 1, { Arm = Spec } } }, { "Arm" })
end
local function Start(Names)
	local Body = Rig(Names)
	for _, Joint in Body.Joints do
		Joint.Transform = CFrame.new(-1, 0, 0)
	end
	return Body
end
Step("pose", function()
	local Names, Keys = {}, { { 0, {} }, { 1, {} } }
	for _, Weight in { 1, 0.75, 0.5, 0.25, 0.01, 0 } do
		local Name = "weight-" .. Weight
		table.insert(Names, Name)
		Keys[1][2][Name] = { A, nil, nil, Weight }
		Keys[2][2][Name] = { B, nil, nil, Weight }
	end
	for _, Ends in { { 1, 0 }, { 0, 1 }, { 0.25, 0.75 }, { 1, 0.5 } } do
		local Name = `change-{Ends[1]}-{Ends[2]}`
		table.insert(Names, Name)
		Keys[1][2][Name] = { A, nil, nil, Ends[1] }
		Keys[2][2][Name] = { B, nil, nil, Ends[2] }
	end
	local Body = Start(Names)
	local Track = Load(Body.Animator, Sequence(Keys, Names))
	Hold(Track)
	for _, Time in { 0, 0.25, 0.5, 0.75 } do
		Track.TimePosition = Time
		Settle()
		for _, Name in Names do
			print(`{Name} at {Time} ` .. Whole(Body.Joints[Name].Transform))
		end
	end
	Track:Stop(0)
	Body.Model:Destroy()
end)
for _, Weight in { 0, 0.5, 1 } do
	Step("parent", function()
		local Clip = Still(A)
		for _, Keyframe in Clip:GetKeyframes() do
			Keyframe:GetPoses()[1].Weight = Weight
		end
		local Body = Start({ "Arm" })
		local Track = Load(Body.Animator, Clip)
		Hold(Track)
		Track.TimePosition = 0.5
		Settle()
		print(`parent-{Weight} ` .. Whole(Body.Joints.Arm.Transform))
		Track:Stop(0)
		Body.Model:Destroy()
	end)
end
for _, Weight in { 1, 0.75, 0.5, 0.1, 0 } do
	Step("track", function()
		local Body = Start({ "Arm" })
		local Track = Load(Body.Animator, Still(A))
		Hold(Track, Weight)
		print(`track-{Weight} ` .. P.nums(Track.WeightCurrent, Track.WeightTarget) .. " " .. Whole(Body.Joints.Arm.Transform))
		Track:Stop(0)
		Body.Model:Destroy()
	end)
end
Step("adjust", function()
	local Body = Start({ "Arm" })
	local Track = Load(Body.Animator, Still(A))
	Hold(Track)
	for _, Weight in { 0.3, 0, 2 } do
		Track:AdjustWeight(Weight, 0)
		Settle()
		Settle()
		print(`adjust-{Weight} ` .. P.nums(Track.WeightCurrent, Track.WeightTarget) .. " " .. Whole(Body.Joints.Arm.Transform))
	end
	Track:Stop(0)
	Body.Model:Destroy()
end)
-- plays the given {CFrame, track weight, pose weight, priority} at once, in order
local function Blend(Label, Specs)
	Step(Label, function()
		local Body = Start({ "Arm" })
		local Tracks = {}
		for Index, Spec in Specs do
			local Track = Load(Body.Animator, Still(Spec[1], Spec[3]))
			Track.Priority = Spec[4] or Enum.AnimationPriority.Action
			Tracks[Index] = Track
		end
		for Index, Spec in Specs do
			Hold(Tracks[Index], Spec[2])
		end
		Settle()
		print(Label .. " " .. Whole(Body.Joints.Arm.Transform))
		for _, Track in Tracks do
			Track:Stop(0)
		end
		Body.Model:Destroy()
	end)
end
Blend("two-1-1", { { A, 1 }, { B, 1 } })
Blend("two-1-1-turned", { { B, 1 }, { A, 1 } })
Blend("two-half-half", { { A, 0.5 }, { B, 0.5 } })
Blend("two-quarter-rest", { { A, 0.25 }, { B, 0.75 } })
Blend("two-1-quarter", { { A, 1 }, { B, 0.25 } })
Blend("two-small", { { A, 0.1 }, { B, 0.2 } })
Blend("two-far", { { A, 1 }, { C, 1 } })
Blend("three", { { A, 1 }, { B, 0.5 }, { C, 0.25 } })
Blend("three-turned", { { C, 0.25 }, { B, 0.5 }, { A, 1 } })
Blend("mix-half", { { A, 1, 0.5 }, { B, 1 } })
Blend("mix-none", { { A, 1, 0 }, { B, 1 } })
local Core, Action = Enum.AnimationPriority.Core, Enum.AnimationPriority.Action
for _, Weight in { 1, 0.5, 0.2, 0 } do
	Blend(`over-{Weight}`, { { A, 1, 1, Core }, { B, Weight, 1, Action } })
end
Blend("over-pose-half", { { A, 1, 1, Core }, { B, 1, 0.5, Action } })
Blend("over-pose-none", { { A, 1, 1, Core }, { B, 1, 0, Action } })
Blend("over-part-both", { { A, 0.5, 1, Core }, { B, 0.5, 1, Action } })
Blend("over-three", { { C, 1, 1, Core }, { A, 0.5, 1, Enum.AnimationPriority.Movement }, { B, 0.5, 1, Action } })
