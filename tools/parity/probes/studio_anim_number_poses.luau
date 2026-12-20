-- What a NumberPose gives the FaceControls property it is named after, with the track stopped at a TimePosition. Roblox's
-- reference (NumberPose): they lie in a Folder named FaceControls under the Head's Pose, their values go to "the corresponding
-- FACS controls", and "the values calculated by the animation system are always clamped" to 0 to 1; no page gives a formula or
-- a precision. What each block decides:
--   ease: a control from 0 to 1 in the six PoseEasingStyles and three directions (the same curves as a Pose's?)
--   value: values that are no round numbers, below 0 and above 1, at a key and between two
--   weight: PoseBase.Weight 0, 0.25 and 0.5, and a track played at half weight
-- members: NumberPose.Value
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
local Controls = {
	"JawDrop", "ChinRaiser", "Pucker", "Funneler", "LipsTogether", "JawLeft", "JawRight", "MouthLeft", "MouthRight", "LeftCheekPuff",
	"RightCheekPuff", "LeftDimpler", "RightDimpler", "LeftEyeClosed", "RightEyeClosed", "LeftLipStretcher", "RightLipStretcher",
	"ChinRaiserUpperLip",
}
-- keys of {Time, {Control = {Value, Style, Direction, Weight}}}; the head's own Pose stays where it is
local function Faces(Keys)
	local Clip = Instance.new("KeyframeSequence")
	Clip.Loop = false
	for _, Key in Keys do
		local Keyframe, Base, Head = Instance.new("Keyframe"), Instance.new("Pose"), Instance.new("Pose")
		local Folder = Instance.new("Folder")
		Keyframe.Time = Key[1]
		Base.Name = "Base"
		Base.Weight = 0
		Head.Name = "Head"
		Folder.Name = "FaceControls"
		for _, Control in Controls do
			local Spec = Key[2][Control]
			if Spec then
				local Pose = Instance.new("NumberPose")
				Pose.Name = Control
				Pose.Value = Spec[1]
				Pose.EasingStyle = Spec[2] or Enum.PoseEasingStyle.Linear
				Pose.EasingDirection = Spec[3] or Enum.PoseEasingDirection.In
				Pose.Weight = Spec[4] or 1
				Pose.Parent = Folder
			end
		end
		Folder.Parent = Head
		Base:AddSubPose(Head)
		Keyframe:AddPose(Base)
		Keyframe.Parent = Clip
	end
	return Clip
end
local function Run(Label, Keys, Names, Times, Weight)
	local Body = Rig({ "Head" })
	local Face = Instance.new("FaceControls")
	Face.Parent = Body.Joints.Head.Part1
	local Track = Load(Body.Animator, Faces(Keys))
	Hold(Track, Weight)
	for _, Time in Times do
		Track.TimePosition = Time
		Settle()
		for _, Name in Names do
			print(string.format("%s %s at %g ", Label, Name[1], Time) .. P.num((Face :: any)[Name[2]]))
		end
	end
	Track:Stop(0)
	Body.Model:Destroy()
end
Step("ease", function()
	local Keys, Names = { { 0, {} }, { 1, {} } }, {}
	for _, Style in { "Linear", "Constant", "Elastic", "Cubic", "Bounce", "CubicV2" } do
		for _, Direction in { "In", "Out", "InOut" } do
			local Control = Controls[#Names + 1]
			Keys[1][2][Control] = { 0, Enum.PoseEasingStyle[Style], Enum.PoseEasingDirection[Direction] }
			Keys[2][2][Control] = { 1 }
			table.insert(Names, { Style .. "-" .. Direction, Control })
		end
	end
	Run("ease", Keys, Names, { 0, 0.1, 0.25, 0.3, 0.5, 0.6, 0.75, 0.9, 0.99 })
end)
Step("value", function()
	local Keys, Names = { { 0, {} }, { 0.4, {} }, { 1.1, {} } }, {}
	local Rng = P.rng(812)
	local A, B, C, D = Rng.real(0, 1), Rng.real(0, 1), Rng.real(0, 1), Rng.real(0, 1)
	for Index, Pair in { { 0.1, 0.7 }, { -0.5, 0.5 }, { 0.5, 1.5 }, { -1, 2 }, { 0.337, 0.338 }, { 1, 0 }, { A, B }, { C, D } } do
		Keys[1][2][Controls[Index]] = { Pair[1] }
		Keys[2][2][Controls[Index]] = { Pair[2] }
		Keys[3][2][Controls[Index]] = { Pair[1] }
		table.insert(Names, { tostring(Index), Controls[Index] })
	end
	Run("value", Keys, Names, { 0, 0.1, 0.3, 0.4, 0.6, 1 })
end)
Step("weight", function()
	local Keys, Names = { { 0, {} }, { 1, {} } }, {}
	for Index, Weight in { 1, 0.5, 0.25, 0 } do
		Keys[1][2][Controls[Index]] = { 0.2, nil, nil, Weight }
		Keys[2][2][Controls[Index]] = { 0.8, nil, nil, Weight }
		table.insert(Names, { "pose-" .. Weight, Controls[Index] })
	end
	Run("weight-full", Keys, Names, { 0, 0.3 })
	Run("weight-half", Keys, Names, { 0, 0.3 }, 0.5)
end)
