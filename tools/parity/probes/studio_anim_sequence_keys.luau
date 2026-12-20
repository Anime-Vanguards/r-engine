-- How precisely a playing KeyframeSequence gives back the poses it was made of, by how many keys it has, how they are spaced and
-- what else is in it: a joint's Transform with the track stopped on a key and between two. Roblox's reference: a Keyframe's Time
-- is when its poses "will be shown", and between two they go linearly; it gives no precision. Every sequence has four joints:
--   any: moves and turns at random at every key; slow: small steps; still: one pose in every key; line: the same step at every key
-- What each block decides:
--   given-N: the poses given on the key that is read
--   plain-N: N evenly spaced keys (1/30 s) of Poses alone; face-N: the same poses with NumberPoses beside them (does either
--     change how the poses are kept, and from how many keys on)
--   step-S: 31 keys every S seconds; uneven: 31 keys at uneven times; gap: 31 even keys with one left out; some: two joints keyed
--     only in every third Keyframe; eased: CubicV2 and Constant poses among them; long: 301 keys
-- members: Keyframe.Time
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
local Names = { "any", "slow", "still", "line" }
local function Poses(Count, Seed)
	local Rng = P.rng(Seed)
	local function Any(Turns, Studs)
		local X, Y, Z = Rng.real(-Studs, Studs), Rng.real(-Studs, Studs), Rng.real(-Studs, Studs)
		local A, B, C = Rng.real(-Turns, Turns), Rng.real(-Turns, Turns), Rng.real(-Turns, Turns)
		return CFrame.new(X, Y, Z) * CFrame.Angles(A, B, C)
	end
	local List, Slow, Still = {}, Any(3, 2), Any(3, 2)
	for Index = 1, Count do
		local Line = CFrame.new(0.1 * Index, -0.07 * Index, 0) * CFrame.Angles(0, 0.03 * Index, 0)
		List[Index] = { any = Any(3, 4), slow = Slow, still = Still, line = Line }
		Slow *= Any(0.02, 0.01)
	end
	return List
end
local function WithFaces(Clip)
	for Index, Keyframe in Clip:GetKeyframes() do
		local Head, Folder, Jaw = Instance.new("Pose"), Instance.new("Folder"), Instance.new("NumberPose")
		Head.Name = "Head"
		Folder.Name = "FaceControls"
		Jaw.Name = "JawDrop"
		Jaw.Value = Index % 3 / 4
		Jaw.Parent = Folder
		Folder.Parent = Head
		Head.Parent = Keyframe:GetPoses()[1]
	end
	return Clip
end
-- plays the sequence and prints the joints on the first key, on the middle one, between it and the next, and near the end
local function Run(Label, Times, List, Faces, Change)
	Step(Label, function()
		local Keys = {}
		for Index, Time in Times do
			Keys[Index] = { Time, if Change then Change(List[Index], Index) else List[Index] }
		end
		local Clip = Sequence(Keys, Names)
		if Faces then
			WithFaces(Clip)
		end
		local Body = Rig({ "any", "slow", "still", "line", "Head" })
		if Faces then
			Instance.new("FaceControls").Parent = Body.Joints.Head.Part1
		end
		local Track = Load(Body.Animator, Clip)
		Hold(Track)
		local Middle = math.max(1, #Times // 2)
		local From, To = Times[Middle], Times[Middle + 1]
		local Late, End = Times[#Times - 1], Times[#Times]
		for _, At in {
			{ "first", 0 },
			{ "key", From },
			{ "quarter", From + (To - From) * 0.25 },
			{ "half", From + (To - From) * 0.5 },
			{ "late", Late + (End - Late) * 0.75 },
		} do
			Track.TimePosition = At[2]
			Settle()
			for _, Name in Names do
				print(`{Label} {At[1]} {Name} ` .. Whole(Body.Joints[Name].Transform))
			end
		end
		Track:Stop(0)
		Body.Model:Destroy()
	end)
end
local function Even(Count, Every)
	local Times = {}
	for Index = 1, Count do
		Times[Index] = (Index - 1) * Every
	end
	return Times
end
for _, Count in { 2, 3, 4, 6, 10, 15, 20, 31, 61 } do
	local List = Poses(Count, 100 + Count)
	for _, Name in Names do
		print(`given-{Count} key {Name} ` .. Whole(List[math.max(1, Count // 2)][Name]))
	end
	Run("plain-" .. Count, Even(Count, 1 / 30), List, false)
	Run("face-" .. Count, Even(Count, 1 / 30), List, true)
end
local List = Poses(31, 131)
for _, Every in { 1 / 60, 0.05, 0.1, 0.5 } do
	Run(string.format("step-%.3g", Every), Even(31, Every), List, false)
	Run(string.format("step-face-%.3g", Every), Even(31, Every), List, true)
end
local Uneven, Rng = {}, P.rng(77)
for Index = 1, 31 do
	Uneven[Index] = (Index - 1) / 30 + (if Index > 1 then Rng.real(-0.01, 0.01) else 0)
end
Run("uneven", Uneven, List, false)
Run("uneven-face", Uneven, List, true)
local Gap, GapList = Even(31, 1 / 30), table.clone(List)
table.remove(Gap, 12)
table.remove(GapList, 12)
Run("gap", Gap, GapList, false)
Run("some", Even(31, 1 / 30), List, false, function(Values, Index)
	local Third = Index % 3 == 1
	return { any = Values.any, slow = if Third then Values.slow else nil, still = Values.still, line = if Third then Values.line else nil }
end)
Run("eased", Even(31, 1 / 30), List, false, function(Values)
	return {
		any = { Values.any, Enum.PoseEasingStyle.CubicV2, Enum.PoseEasingDirection.Out },
		slow = { Values.slow, Enum.PoseEasingStyle.Constant },
		still = Values.still,
		line = Values.line,
	}
end)
Run("long", Even(301, 1 / 30), Poses(301, 301), false)
