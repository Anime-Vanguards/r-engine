-- Where two rules of a playing clip change over, and inputs that take apart the digits the other studio_anim probes leave open. Every
-- input was chosen before the recording. Roblox's reference gives no limit and no precision for any of it: a RotationCurve's Linear
-- keys go "using spherical linear interpolation" (RotationCurveKey.Interpolation), FaceControls values are "always clamped"
-- (NumberPose), Poses go "linearly between keyframes" (PoseEasingStyle.Linear). What each block decides:
--   straight: 120 pairs of turns about one skew axis, the cosine of half the angle between them from 0.9996 to 0.99999 in even steps:
--     from which on is a turn a straight mix (its result has length 1) and no longer spherical (its length is a little off)
--   face: controls moved once by 0.0019 to 0.00405 in steps of 0.00005, up and down, from 0, 0.3, 0.5 and 1: which moves show, and is
--     the limit a size or a step of the value; creep: controls moved by less than that again and again: against what is a move measured
--   euler: EulerRotationCurves of constant angles about one, two and three axes in the six orders, read at 0 (how the turns multiply)
--   sample: RotationCurves in a playing clip, on and between the clip's samples
--   far: keys in an unevenly keyed sequence whose turn vectors (axis times angle) are more than half a turn apart, 12 pairs whose
--     quaternions' dot is negative and 12 whose isn't: which of the two sends a turn the other way round; half: keys of half a turn
--   share: the easing curves between keys one thirtieth of a second apart; packed: evenly keyed turns, on a key and between
-- (every third input of a block, by its number, was set aside before the recording: a formula has to give those too)
-- members: RotationCurve:GetValueAtTime, NumberPose.Value, Pose.CFrame
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local AnimationClipProvider = game:GetService("AnimationClipProvider")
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
-- a sequence of the keys {Time, {Name = CFrame or {CFrame, Style, Direction}}}, each pose under the root's (Weight 0)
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
			if typeof(Spec) == "CFrame" then
				Spec = { Spec }
			end
			local Pose = Instance.new("Pose")
			Pose.Name = Name
			Pose.CFrame = Spec[1]
			Pose.EasingStyle = Spec[2] or Enum.PoseEasingStyle.Linear
			Pose.EasingDirection = Spec[3] or Enum.PoseEasingDirection.In
			Base:AddSubPose(Pose)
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
-- plays a clip stopped (speed 0) at 0 with no fade, once it is loaded and its weight is there
local function Play(Animator, Id)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = Id
	local Track = Animator:LoadAnimation(Animation)
	local Start = os.clock()
	while Track.Length == 0 and os.clock() - Start < 10 do
		task.wait()
	end
	Track:Play(0, 1, 0)
	Start = os.clock()
	repeat
		Settle()
	until Track.WeightCurrent == Track.WeightTarget or os.clock() - Start > 5
	return Track
end
-- plays a clip on a rig of these joints and prints each joint's turn at each time
local function Read(Label, Id, Names, Times)
	local Body = Rig(Names)
	local Track = Play(Body.Animator, Id)
	for _, Time in Times do
		Track.TimePosition = Time
		Settle()
		for _, Name in Names do
			print(string.format("%s %s at %g ", Label, Name, Time) .. Turn(Body.Joints[Name].Transform))
		end
	end
	Track:Stop(0)
	Body.Model:Destroy()
end
local Rng = P.rng(20261221)
local function Any(Most)
	local X, Y, Z = Rng.real(-Most, Most), Rng.real(-Most, Most), Rng.real(-Most, Most)
	return CFrame.Angles(X, Y, Z)
end
local Linear, Cubic = Enum.KeyInterpolationMode.Linear, Enum.KeyInterpolationMode.Cubic

Step("straight", function()
	local First = CFrame.Angles(0.7, -1.1, 0.4)
	for Index = 1, 120 do
		local Angle = math.sqrt(8 * (0.0004 - (Index - 1) * 0.00039 / 119))
		local Made = Instance.new("RotationCurve")
		Made:InsertKey(RotationCurveKey.new(0, First, Linear))
		Made:InsertKey(RotationCurveKey.new(1, First * CFrame.Angles(0.48 * Angle, -0.6 * Angle, 0.64 * Angle), Linear))
		print(string.format("straight %03d ", Index) .. Turn(Made:GetValueAtTime(0.4)))
	end
end)

local Controls = {
	"ChinRaiser", "ChinRaiserUpperLip", "Corrugator", "EyesLookDown", "EyesLookLeft", "EyesLookRight", "EyesLookUp", "FlatPucker", "Funneler",
	"JawDrop", "JawLeft", "JawRight", "LeftBrowLowerer", "LeftCheekPuff", "LeftCheekRaiser", "LeftDimpler", "LeftEyeClosed",
	"LeftEyeUpperLidRaiser", "LeftInnerBrowRaiser", "LeftLipCornerDown", "LeftLipCornerPuller", "LeftLipStretcher", "LeftLowerLipDepressor",
	"LeftNoseWrinkler", "LeftOuterBrowRaiser", "LeftUpperLipRaiser", "LipPresser", "LipsTogether", "LowerLipSuck", "MouthLeft", "MouthRight",
	"Pucker", "RightBrowLowerer", "RightCheekPuff", "RightCheekRaiser", "RightDimpler", "RightEyeClosed", "RightEyeUpperLidRaiser",
	"RightInnerBrowRaiser", "RightLipCornerDown", "RightLipCornerPuller", "RightLipStretcher", "RightLowerLipDepressor", "RightNoseWrinkler",
}
-- keys {Time, {value per control, in order}} as a sequence of NumberPoses alone, on a rig with a face
local function Faces(Keys, Use)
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
		for Index, Value in Key[2] do
			local Pose = Instance.new("NumberPose")
			Pose.Name = Controls[Index]
			Pose.Value = Value
			Pose.Parent = Folder
		end
		Folder.Parent = Head
		Base:AddSubPose(Head)
		Keyframe:AddPose(Base)
		Keyframe.Parent = Clip
	end
	local Body = Rig({ "Head" })
	local Face = Instance.new("FaceControls")
	Face.Parent = Body.Joints.Head.Part1
	local Track = Play(Body.Animator, KeyframeSequenceProvider:RegisterKeyframeSequence(Clip))
	Use(Track, Face :: any)
	Track:Stop(0)
	Body.Model:Destroy()
end
for _, Case in { { "up", 0, 1 }, { "up", 0.3, 1 }, { "up", 0.5, 1 }, { "down", 0.5, -1 }, { "down", 1, -1 } } do
	Step(`face {Case[1]} {Case[2]}`, function()
		local First, Last = {}, {}
		for Index = 1, 44 do
			First[Index] = Case[2]
			Last[Index] = Case[2] + Case[3] * (0.0019 + (Index - 1) * 0.00005)
		end
		Faces({ { 0, First }, { 1, Last }, { 2, Last } }, function(Track, Face)
			local Before = {}
			for Index = 1, 44 do
				Before[Index] = Face[Controls[Index]]
			end
			Track.TimePosition = 1
			Settle()
			for Index = 1, 44 do
				print(string.format("face %s %g by %.5f ", Case[1], Case[2], 0.0019 + (Index - 1) * 0.00005) .. P.nums(Before[Index], Face[Controls[Index]]))
			end
		end)
	end)
end
Step("creep", function()
	Faces({ { 0, { 0.4, 0.4, 0.4 } }, { 1, { 0.6, 0.5, 0.425 } } }, function(Track, Face)
		for Index = 0, 40 do
			Track.TimePosition = Index * 0.005
			Settle()
			print(string.format("creep %02d ", Index) .. P.nums(Face[Controls[1]], Face[Controls[2]], Face[Controls[3]]))
		end
	end)
end)

-- a CurveAnimation of {Name = the curve that turns it}
local function Curves(Order, Turns)
	local Clip, Base = Instance.new("CurveAnimation"), Instance.new("Folder")
	Clip.Loop = false
	Base.Name = "Base"
	for _, Name in Order do
		local Folder = Instance.new("Folder")
		Folder.Name = Name
		Turns[Name].Name = "Rotation"
		Turns[Name].Parent = Folder
		Folder.Parent = Base
	end
	Base.Parent = Clip
	return AnimationClipProvider:RegisterAnimationClip(Clip)
end
Step("euler", function()
	local Angles = { { 0.9, 0, 0 }, { 0, 2, 0 }, { 0, 0, -1.3 }, { 0.9, 2, 0 }, { 0, 2, -1.3 }, { 0.9, 0, -1.3 }, { 0.2, -0.7, 2 } }
	for Index = 8, 14 do
		local X, Y, Z = Rng.real(-3, 3), Rng.real(-3, 3), Rng.real(-3, 3)
		Angles[Index] = { X, Y, Z }
	end
	local Order, Turns = {}, {}
	for _, Axes in { "XYZ", "XZY", "YZX", "YXZ", "ZXY", "ZYX" } do
		for Index, Given in Angles do
			local Made, Name = Instance.new("EulerRotationCurve"), string.format("%s-%02d", Axes, Index)
			Made.RotationOrder = Enum.RotationOrder[Axes]
			for Place, Channel in { Made:X(), Made:Y(), Made:Z() } do
				Channel:SetKeys({ FloatCurveKey.new(0, Given[Place], Linear), FloatCurveKey.new(1, Given[Place], Linear) })
			end
			table.insert(Order, Name)
			Turns[Name] = Made
		end
	end
	Read("euler", Curves(Order, Turns), Order, { 0 })
end)
Step("sample", function()
	local Order, Turns = {}, {}
	for Index = 1, 24 do
		local Made, Name = Instance.new("RotationCurve"), string.format("%s-%02d", if Index % 2 == 0 then "cubic" else "linear", Index)
		local First = Any(3)
		local Last = if Index <= 8 then First * Any(0.3) else Any(3)
		for At, Value in { First, Last } do
			Made:InsertKey(RotationCurveKey.new(At - 1, Value, if Index % 2 == 0 then Cubic else Linear))
		end
		table.insert(Order, Name)
		Turns[Name] = Made
	end
	Read("sample", Curves(Order, Turns), Order, { 0, 0.1, 0.35, 0.5, 0.7 })
end)

-- the turn as axis times angle, and half the angle's quaternion, for picking pairs (with room, so every engine picks alike)
local function Parts(Value)
	local Axis, Angle = Value:ToAxisAngle()
	return Axis * Angle, Axis * math.sin(Angle / 2), math.cos(Angle / 2)
end
Step("far", function()
	local Wanted, Order = { both = 12, apart = 12 }, {}
	local Keys = { { 0, {} }, { 0.3, {} }, { 1, {} } }
	while Wanted.both + Wanted.apart > 0 do
		local First, Last = Any(3), Any(3)
		local A, AX, AW = Parts(First)
		local B, BX, BW = Parts(Last)
		local Dot, Apart = AX:Dot(BX) + AW * BW, (A - B).Magnitude - math.pi
		local Kind = if Apart < 0.05 then nil elseif Dot < -0.02 then "both" elseif Dot > 0.02 then "apart" else nil
		if Kind and Wanted[Kind] > 0 then
			Wanted[Kind] -= 1
			local Name = string.format("%s-%02d", Kind, #Order + 1)
			table.insert(Order, Name)
			Keys[1][2][Name], Keys[2][2][Name], Keys[3][2][Name] = First, Last, First
		end
	end
	print("far picked " .. table.concat(Order, " "))
	Read("far", KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence(Keys, Order)), Order, { 0.1, 0.3, 0.65 })
end)
Step("half", function()
	local Given = {
		x = CFrame.Angles(math.pi, 0, 0),
		y = CFrame.Angles(0, math.pi, 0),
		z = CFrame.Angles(0, 0, math.pi),
		exact = CFrame.new(0, 0, 0, -1, 0, 0, 0, 1, 0, 0, 0, -1),
		skew = CFrame.new(0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, -1),
		near = CFrame.fromAxisAngle(Vector3.new(2, -1, 2) / 3, 3.1413),
		close = CFrame.fromAxisAngle(Vector3.new(2, -1, 2) / 3, 3.135),
	}
	local Order = { "x", "y", "z", "exact", "skew", "near", "close" }
	Read("half", KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence({ { 0, Given }, { 0.3, Given }, { 1, Given } }, Order)), Order, { 0, 0.6 })
end)
Step("share", function()
	local Order, Keys = {}, { { 0, {} }, { 14 / 30, {} }, { 0.5, {} }, { 29 / 30, {} }, { 1, {} } }
	for _, Style in { "Linear", "Constant", "Elastic", "Cubic", "Bounce", "CubicV2" } do
		for _, Direction in { "In", "Out", "InOut" } do
			local Name = Style .. "-" .. Direction
			table.insert(Order, Name)
			for Index, Key in Keys do
				Key[2][Name] = { CFrame.new(Index % 2, 0, 0), Enum.PoseEasingStyle[Style], Enum.PoseEasingDirection[Direction] }
			end
		end
	end
	local Body = Rig(Order)
	local Track = Play(Body.Animator, KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence(Keys, Order)))
	for _, Time in { 0.47, 0.475, 0.483, 0.491, 0.97, 0.977, 0.985, 0.994 } do
		Track.TimePosition = Time
		Settle()
		for _, Name in Order do
			print(string.format("share %s at %g ", Name, Time) .. P.num(Body.Joints[Name].Transform.X))
		end
	end
	Track:Stop(0)
	Body.Model:Destroy()
end)
Step("packed", function()
	local Order, Keys = {}, { { 0, {} }, { 1, {} } }
	for Index = 1, 40 do
		local Name = string.format("%02d", Index)
		table.insert(Order, Name)
		Keys[1][2][Name], Keys[2][2][Name] = Any(3), Any(3)
	end
	Read("packed", KeyframeSequenceProvider:RegisterKeyframeSequence(Sequence(Keys, Order)), Order, { 0, 0.4 })
end)
