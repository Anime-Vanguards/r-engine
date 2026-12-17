-- What a Pose does to the joint it names, as Roblox's reference states it (expected/docs_pose_playback.txt names the pages): its CFrame
-- is the Motor6D's Transform when its keyframe shows, the C0 and C1 staying as they are; EasingStyle and EasingDirection are how the
-- next pose's value is reached; a NumberPose's Value goes to "the FACS control corresponding with the NumberPose"; and an Animation's
-- AnimationId is which clip a track of it plays
-- members: Pose.CFrame, PoseBase.EasingStyle, PoseBase.EasingDirection, NumberPose.Value, Animation.AnimationId
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local RunService = game:GetService("RunService")

local Model = Instance.new("Model")
local Controller = Instance.new("AnimationController")
Controller.Parent = Model
local Animator = Instance.new("Animator")
Animator.Parent = Controller
local Root, Head, Joint = Instance.new("Part"), Instance.new("Part"), Instance.new("Motor6D")
Root.Name = "HumanoidRootPart"
Root.Anchored = true
Root.Parent = Model
Head.Name = "Head"
Head.Parent = Model
Joint.Part0 = Root
Joint.Part1 = Head
Joint.C0 = CFrame.new(0, 1, 0)
Joint.C1 = CFrame.new(0, -1, 0)
Joint.Parent = Root
local Face = Instance.new("FaceControls")
Face.Parent = Head
Model.Parent = workspace

-- a clip of one second, the head's Pose from First to Last, the first eased by the style and direction given
local function Clip(First, Last, Style, Direction, Jaw)
	local Sequence = Instance.new("KeyframeSequence")
	Sequence.Loop = false
	for At, Value in { First, Last } do
		local Keyframe = Instance.new("Keyframe")
		Keyframe.Time = At - 1
		local Base, Moved = Instance.new("Pose"), Instance.new("Pose")
		Base.Name = "HumanoidRootPart"
		Base.Weight = 0
		Moved.Name = "Head"
		Moved.CFrame = Value
		Moved.EasingStyle = Style or Enum.PoseEasingStyle.Linear
		Moved.EasingDirection = Direction or Enum.PoseEasingDirection.In
		if Jaw then
			local Folder, Number = Instance.new("Folder"), Instance.new("NumberPose")
			Folder.Name = "FaceControls"
			Number.Name = "JawDrop"
			Number.Value = Jaw[At]
			Number.Parent = Folder
			Folder.Parent = Moved
		end
		Base:AddSubPose(Moved)
		Keyframe:AddPose(Base)
		Keyframe.Parent = Sequence
	end
	local Animation = Instance.new("Animation")
	Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence)
	return Animation
end
local function Frames()
	for _ = 1, 3 do
		RunService.Heartbeat:Wait()
	end
end
-- what Read gives with the clip stopped at each of the times
local function At(Animation, Times, Read)
	local Track = Animator:LoadAnimation(Animation)
	local Start = os.clock()
	while Track.Length == 0 and os.clock() - Start < 5 do
		task.wait()
	end
	Track:Play(0, 1, 0)
	-- (whatever the start fades in with is over)
	task.wait(0.5)
	local Values = {}
	for Index, Time in Times do
		Track.TimePosition = Time
		Frames()
		Values[Index] = Read()
	end
	Track:Stop(0)
	Frames()
	return Values
end
local function X()
	return Joint.Transform.X
end
local function Near(A, B)
	return math.abs(A - B) < 1e-3
end

-- (to a hundredth of a stud: a clip keeps its poses packed, and the page gives no precision)
local Turn = CFrame.new(1, 2, 3) * CFrame.Angles(0, 0.5, 0)
Show("pose-is-transform", function()
	local Values = At(Clip(Turn, CFrame.new(10, 0, 0)), { 0 }, function()
		return Joint.Transform
	end)
	return Values[1]:FuzzyEq(Turn, 0.01)
end)
Show("c0-c1-unchanged", function()
	local Values = At(Clip(Turn, Turn), { 0.5 }, function()
		return Joint.C0 == CFrame.new(0, 1, 0) and Joint.C1 == CFrame.new(0, -1, 0)
	end)
	return Values[1]
end)
local Zero, Ten = CFrame.identity, CFrame.new(10, 0, 0)
local Style, Direction = Enum.PoseEasingStyle, Enum.PoseEasingDirection
-- Linear: "Poses interpolate linearly between keyframes"
Show("linear", function()
	local Values = At(Clip(Zero, Ten, Style.Linear), { 0.25, 0.5, 0.75 }, X)
	return string.format("%.2f %.2f %.2f", Values[1], Values[2], Values[3])
end)
-- Constant: "Poses do not interpolate but snap to the keyframe indicated by the PoseEasingDirection"
Show("constant-snaps", function()
	for _, Which in { Direction.In, Direction.Out } do
		for _, Value in At(Clip(Zero, Ten, Style.Constant, Which), { 0.25, 0.5, 0.75 }, X) do
			if not (Near(Value, 0) or Near(Value, 10)) then
				return `{Which.Name} {Value}`
			end
		end
	end
	return true
end)
Show("constant-directions-differ", function()
	local In = At(Clip(Zero, Ten, Style.Constant, Direction.In), { 0.5 }, X)
	local Out = At(Clip(Zero, Ten, Style.Constant, Direction.Out), { 0.5 }, X)
	return not Near(In[1], Out[1])
end)
-- Elastic: "Pose interpolation overshoots like an elastic curve"
Show("elastic-overshoots", function()
	local Times = {}
	for Index = 1, 19 do
		Times[Index] = Index / 20
	end
	for _, Value in At(Clip(Zero, Ten, Style.Elastic, Direction.Out), Times, X) do
		if Value > 10.01 or Value < -0.01 then
			return true
		end
	end
	return false
end)
-- In: "The EasingStyle curve is reversed"; Out: "applied in the forward direction"; InOut: "Two easing curves are applied
-- back-to-back with the linear ends of the curves meeting in the middle"
Show("cubic-in-is-out-reversed", function()
	local In = At(Clip(Zero, Ten, Style.CubicV2, Direction.In), { 0.25, 0.5 }, X)
	local Out = At(Clip(Zero, Ten, Style.CubicV2, Direction.Out), { 0.75, 0.5 }, X)
	return `{Near(In[1], 10 - Out[1])} {Near(In[2], 10 - Out[2])} {Near(In[1], 2.5)}`
end)
Show("cubic-in-out-middle", function()
	local Values = At(Clip(Zero, Ten, Style.CubicV2, Direction.InOut), { 0.25, 0.5, 0.75 }, X)
	return `{Near(Values[1], 10 - Values[3])} {Near(Values[2], 5)}`
end)
-- (half way along a Linear one: half way between the two) NumberPose.Value: "applied to the FACS control corresponding with the NumberPose"
Show("number-pose", function()
	local Values = At(Clip(Zero, Zero, Style.Linear, Direction.In, { 0.25, 0.75 }), { 0, 0.5 }, function()
		return Face.JawDrop
	end)
	return string.format("%.2f %.2f", Values[1], Values[2])
end)
-- AnimationId: "the asset ID of the animation an Animation object is referencing"
Show("animation-id", function()
	local First, Second = Clip(CFrame.new(3, 0, 0), CFrame.new(3, 0, 0)), Clip(CFrame.new(7, 0, 0), CFrame.new(7, 0, 0))
	local Other = Instance.new("Animation")
	Other.AnimationId = Second.AnimationId
	return string.format("%.0f %.0f %.0f", At(First, { 0.5 }, X)[1], At(Second, { 0.5 }, X)[1], At(Other, { 0.5 }, X)[1])
end)
Model:Destroy()
