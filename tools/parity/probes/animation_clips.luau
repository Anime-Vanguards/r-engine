-- Clips the script makes and registers (RegisterKeyframeSequence, RegisterAnimationClip), played by a running engine: which
-- KeyframeSequences are packed (NumberPoses, keyframes at one time, keys before 0 s, one keyframe), the poses of
-- rotations and easings without Studio's edit-session axis and angle, what a sequence poses before its first key and
-- what one of Length 0 fires, every Motor6D and Bone a Pose names, FaceControls on a server, a stopped looped track's
-- drift, and the copies KeyframeSequenceProvider and AnimationClipProvider keep of a registered clip.
P.sync()
local RunService = game:GetService("RunService")
local Sequences = game:GetService("KeyframeSequenceProvider")
local Curves = game:GetService("AnimationClipProvider")
-- a sequence: its name, whether it loops, and its keyframes: name, time, the Pose "Arm" under the Pose "Root" (X, Y, turn about X, turn
-- about Y, easing style and direction, a "JawDrop" NumberPose's value, weight, style and direction), a marker's name (its value: that and "v")
local Clips = {
	[1] = { "Even", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0 } }, { "K1", 1, { 1000, 2, 0, 0.3, 0, 0 } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0 } } } },
	[2] = { "Uneven", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0 } }, { "K1", 1, { 1000, 2, 0, 0.3, 0, 0 } }, { "K2", 2.2, { 1000, 4, 0, 0.7, 0, 0 } } } },
	[3] = { "EvenFace", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 3, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.3, 0, 0, { 0.8, 1, 3, 0 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 3, 0 } } } } },
	[4] = { "Negative", false, { { "Neg", -1, { -10, 0, 0, 0, 0, 0 } }, { "Zero", 0, { 0, 0, 0, 0, 0, 0 } }, { "One", 1, { 10, 0, 0, 0, 0, 0 } } } },
	[5] = { "NegativeLooped", true, { { "Neg", -1, { -10, 0, 0, 0, 0, 0 } }, { "Zero", 0, { 0, 0, 0, 0, 0, 0 } }, { "One", 1, { 10, 0, 0, 0, 0, 0 } } } },
	[6] = { "OnlyNegative", false, { { "A", -2, { -20, 0, 0, 0, 0, 0 } }, { "B", -1, { -10, 0, 0, 0, 0, 0 } } } },
	[7] = { "NegativeUneven", false, { { "Neg", -0.5, { -5, 0, 0, 0, 0, 0 } }, { "Q", 0.25, { 2.5, 0, 0, 0, 0, 0 } }, { "One", 1, { 10, 0, 0, 0, 0, 0 } } } },
	[9] = { "LoopOne", true, { { "A", 0, { 0, 0, 0, 0, 0, 0 } }, { "B", 0.5, { 5, 0, 0, 0, 0, 0 } }, { "C", 1, { 0, 0, 0, 0, 0, 0 } } } },
	[10] = { "RotUneven", false, { { "A", 0, { 0, 0, 1, 0, 0, 0 } }, { "B", 1, { 0, 0, 2.85, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0.1, 0, 0, 0 } } } },
	[12] = { "RotEven", false, { { "A", 0, { 3, 0, 1, 0, 0, 0 } }, { "B", 1, { 1, 0, 2.85, 0, 0, 0 } }, { "C", 2, { 2, 0, 0.1, 0, 0, 0 } } } },
	[13] = { "FaceLinear", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0, { 0.8, 1, 0, 0 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } } } },
	[14] = { "FaceCubicW0", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 0, 3, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0, { 0.8, 0, 3, 0 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 0, 3, 0 } } } } },
	[15] = { "FaceConstant", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 1, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0, { 0.8, 1, 1, 0 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 1, 0 } } } } },
	[16] = { "FaceMissing", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0 } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } } } },
	[17] = { "FaceCubicOne", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0, { 0.8, 1, 3, 0 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } } } },
	[19] = { "OnlyNegative3", false, { { "A", -3, { -30, 0, 0, 0, 0, 0 } }, { "B", -2, { -20, 0, 0, 0, 0, 0 } }, { "C", -1, { -10, 0, 0, 0, 0, 0 } } } },
	[20] = { "OnlyNegative1", false, { { "A", -1, { -10, 0, 0, 0, 0, 0 } } } },
	[21] = { "OnlyNegativeSame", false, { { "A", -1, { -10, 0, 0, 0, 0, 0 } }, { "B", -1, { -20, 0, 0, 0, 0, 0 } } } },
	[22] = { "OnlyNegativeUneven", false, { { "A", -3, { -30, 0, 0, 0, 0, 0 } }, { "B", -2, { -20, 0, 0, 0, 0, 0 } }, { "C", -0.5, { -5, 0, 0, 0, 0, 0 } } } },
	[23] = { "OnlyNegativeLooped", true, { { "A", -2, { -20, 0, 0, 0, 0, 0 } }, { "B", -1, { -10, 0, 0, 0, 0, 0 } } } },
	[24] = { "ZeroTwo", false, { { "A", 0, { -10, 0, 0, 0, 0, 0 } }, { "B", 0, { -20, 0, 0, 0, 0, 0 } }, { "C", 1, { 10, 0, 0, 0, 0, 0 } } } },
	[25] = { "FaceLinearW0", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 0, 0, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0, { 0.8, 0, 0, 0 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 0, 0, 0 } } } } },
	[26] = { "FaceMiddleW0", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0, { 0.8, 0, 0, 0 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } } } },
	[27] = { "FaceConstantW0", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 0, 1, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0, { 0.8, 0, 1, 0 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 0, 1, 0 } } } } },
	[28] = { "FaceLinearOut", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 1 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0, { 0.8, 1, 0, 1 } } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 1 } } } } },
	[29] = { "FaceFirstOnly", false, { { "K0", 0, { 1000, 4, 0, 0.7, 0, 0, { 0.2, 1, 0, 0 } } }, { "K1", 1, { 1000, 2, 0, 0.7, 0, 0 } }, { "K2", 2, { 1000, 4, 0, 0.7, 0, 0 } } } },
	[30] = { "SinglePositive", false, { { "A", 0.5, { 1000, 4, 0, 0, 0, 0 }, "mA" } } },
	[31] = { "SingleNegative", false, { { "A", -1, { 1000, 4, 0, 0, 0, 0 }, "mA" } } },
	[32] = { "TwoAtZero", false, { { "A", 0, { 1000, 4, 0, 0, 0, 0 }, "mA" }, { "B", 0, { 1000, 2, 0, 0, 0, 0 }, "mB" } } },
	[33] = { "TwoAtOne", false, { { "A", 1, { 1000, 4, 0, 0, 0, 0 }, "mA" }, { "B", 1, { 1000, 2, 0, 0, 0, 0 }, "mB" } } },
	[34] = { "TwoAtOneThenTwo", false, { { "A", 1, { 1000, 4, 0, 0, 0, 0 }, "mA" }, { "B", 1, { 1000, 2, 0, 0, 0, 0 }, "mB" }, { "C", 2, { 1000, 3, 0, 0, 0, 0 }, "mC" } } },
	[35] = { "PackedZero", false, { { "A", -3, { 1000, 4, 0, 0, 0, 0 }, "mA" }, { "B", -2, { 1000, 2, 0, 0, 0, 0 }, "mB" }, { "C", -1, { 1000, 3, 0, 0, 0, 0 }, "mC" } } },
	[36] = { "PackedZeroLooped", true, { { "A", -2, { 1000, 4, 0, 0, 0, 0 }, "mA" }, { "B", -1, { 1000, 2, 0, 0, 0, 0 }, "mB" } } },
	[37] = { "SingleZero", false, { { "A", 0, { 1000, 4, 0, 0, 0, 0 }, "mA" } } },
	[38] = { "JointFromSecond", false, { { "A", 0, false }, { "B", 1, { 10, 0, 0.5, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[40] = { "CubicIn", false, { { "A", 0, { 0, 0, 0, 0, 3, 0 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[41] = { "CubicOut", false, { { "A", 0, { 0, 0, 0, 0, 3, 1 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[42] = { "CubicInOut", false, { { "A", 0, { 0, 0, 0, 0, 3, 2 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[43] = { "ElasticIn", false, { { "A", 0, { 0, 0, 0, 0, 2, 0 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[44] = { "ElasticOut", false, { { "A", 0, { 0, 0, 0, 0, 2, 1 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[45] = { "ElasticInOut", false, { { "A", 0, { 0, 0, 0, 0, 2, 2 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[46] = { "BounceIn", false, { { "A", 0, { 0, 0, 0, 0, 4, 0 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[47] = { "BounceOut", false, { { "A", 0, { 0, 0, 0, 0, 4, 1 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[48] = { "BounceInOut", false, { { "A", 0, { 0, 0, 0, 0, 4, 2 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[49] = { "CubicV2In", false, { { "A", 0, { 0, 0, 0, 0, 5, 0 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[50] = { "CubicV2Out", false, { { "A", 0, { 0, 0, 0, 0, 5, 1 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[51] = { "CubicV2InOut", false, { { "A", 0, { 0, 0, 0, 0, 5, 2 } }, { "B", 1, { 1, 0, 0, 0, 0, 0 } }, { "C", 2.5, { 0, 0, 0, 0, 0, 0 } } } },
	[60] = { "Tagged", false, { { "A", 0, { 1000, 4, 0, 0, 0, 0 } }, { "B", 1, { 1000, 2, 0, 0, 0, 0 } } } },
}
local function Pose(Name, Weight)
	local New = Instance.new("Pose")
	New.Name, New.Weight = Name, Weight
	return New
end
local function Sequence(Row)
	local Clip = Instance.new("KeyframeSequence")
	Clip.Name, Clip.Loop, Clip.Priority = Row[1], Row[2], Enum.AnimationPriority.Action
	for _, Key in Row[3] do
		local Keyframe = Instance.new("Keyframe")
		Keyframe.Name, Keyframe.Time = Key[1], Key[2]
		local Root = Pose("Root", 0)
		local Arm = Key[3]
		if Arm then
			local New = Pose("Arm", 1)
			New.CFrame = CFrame.new(Arm[1], Arm[2], 0) * CFrame.Angles(Arm[3], Arm[4], 0)
			New.EasingStyle, New.EasingDirection = Enum.PoseEasingStyle:FromValue(Arm[5]), Enum.PoseEasingDirection:FromValue(Arm[6])
			local Face = Arm[7]
			if Face then
				local Folder, Jaw = Instance.new("Folder"), Instance.new("NumberPose")
				Folder.Name, Jaw.Name = "FaceControls", "JawDrop"
				Jaw.Value, Jaw.Weight = Face[1], Face[2]
				Jaw.EasingStyle, Jaw.EasingDirection = Enum.PoseEasingStyle:FromValue(Face[3]), Enum.PoseEasingDirection:FromValue(Face[4])
				Jaw.Parent = Folder
				Folder.Parent = New
			end
			New.Parent = Root
		end
		Root.Parent = Keyframe
		if Key[4] then
			local Marker = Instance.new("KeyframeMarker")
			Marker.Name, Marker.Value = Key[4], Key[4] .. "v"
			Marker.Parent = Keyframe
		end
		if Row[1] == "Tagged" and Key[1] == "A" then
			Keyframe:SetAttribute("Kind", "kf")
			Keyframe:AddTag("KfTag")
		end
		Keyframe.Parent = Clip
	end
	if Row[1] == "Tagged" then
		Clip:SetAttribute("Kind", "root")
		Clip:SetAttribute("N", 3)
		Clip:AddTag("RootTag")
	end
	return Clip
end
local function Within(Parent, Class, Name)
	local New = Instance.new(Class)
	New.Name = Name
	New.Parent = Parent
	return New
end
local function Channel(Parent, Name, Keys)
	local Curve = Within(Parent, "FloatCurve", Name)
	for _, Key in Keys do
		Curve:InsertKey(FloatCurveKey.new(Key[1], Key[2], Enum.KeyInterpolationMode.Linear))
	end
end
-- the three CurveAnimations: a position, a rotation, and a position beside a face
local function Curved(N)
	local Clip = Instance.new("CurveAnimation")
	Clip.Name, Clip.Loop, Clip.Priority = "Curve" .. N, false, Enum.AnimationPriority.Action
	local Arm = Within(Within(Clip, "Folder", "Root"), "Folder", "Arm")
	if N == 11 then
		local Rotation = Within(Arm, "RotationCurve", "Rotation")
		for _, Key in { { 0, 0.6 }, { 1, 2.85 }, { 2, 1 } } do
			Rotation:InsertKey(RotationCurveKey.new(Key[1], CFrame.Angles(Key[2], 0, 0), Enum.KeyInterpolationMode.Linear))
		end
		return Clip
	end
	local Position = Within(Arm, "Vector3Curve", "Position")
	Channel(Position, "X", { { 0, 0 }, { 1, 10 } })
	if N == 8 then
		Channel(Position, "Y", { { 0, 0 }, { 1, 20 } })
		Channel(Position, "Z", { { 0, 0 }, { 1, 30 } })
	else
		Channel(Within(Clip, "Folder", "FaceControls"), "JawDrop", { { 0, 0.2 }, { 1, 0.8 } })
	end
	return Clip
end
local Ids = {}
local function Id(N)
	if not Ids[N] then
		local Row = Clips[N]
		Ids[N] = if Row then Sequences:RegisterKeyframeSequence(Sequence(Row)) else Curves:RegisterAnimationClip(Curved(N))
	end
	return Ids[N]
end
local function Rig(Options)
	Options = Options or {}
	local Model = Instance.new("Model")
	Model.Name = "Rig"
	local Root = Instance.new("Part")
	Root.Name = "Root"
	Root.Anchored = true
	Root.CFrame = CFrame.new(0, 500, 0)
	Root.Parent = Model
	local Bones = {}
	local function MakeBone(Where)
		local Bone = Instance.new("Bone")
		Bone.Name = "Arm"
		Bone.Parent = if Where == "root" then Root elseif Where == "chain" then Bones[1] else Model:FindFirstChild("Arm")
		table.insert(Bones, Bone)
	end
	for _, Where in Options.BonesFirst or {} do
		MakeBone(Where)
	end
	local Joints = {}
	for _ = 1, Options.Arms or 1 do
		local Arm = Instance.new("Part")
		Arm.Name = "Arm"
		Arm.Parent = Model
		local J = Instance.new("Motor6D")
		J.Name = "J"
		J.Part0, J.Part1 = Root, Arm
		J.Parent = Arm
		table.insert(Joints, J)
	end
	for _, Where in Options.Bones or {} do
		MakeBone(Where)
	end
	local Face
	if Options.Face then
		Face = Instance.new("FaceControls")
		Face.Parent = Joints[1].Part1
	end
	local Controller = Instance.new("AnimationController")
	Controller.Parent = Model
	local Animator = Instance.new("Animator")
	Animator.Parent = Controller
	Model.Parent = workspace
	return { Model = Model, J = Joints[1], Joints = Joints, Bones = Bones, Face = Face, Animator = Animator }
end
local function Load(R, N)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = Id(N)
	local Track = R.Animator:LoadAnimation(Animation)
	local Frames = 0
	while Track.Length == 0 and Frames < 60 do
		task.wait()
		Frames += 1
	end
	return Track
end
-- Every case of a block runs at once, each on a rig of its own, and says its lines in its turn when the block is over.
-- (an engine that runs 240 frames a second doesn't pose tracks in each of them, and one on a busy computer can pose none for a good many:
-- a rig of its own, whose clip is read between two other poses each time, says when the tracks' new times have been posed)
local Control
local function Settle(Until)
	if not Control then
		local R = Rig()
		Control = { R = R, Track = Load(R, 9), Odd = false }
		Control.Track:Play(0, 1, 0)
	end
	Control.Odd = not Control.Odd
	local X = if Control.Odd then 4 else 2
	Control.Track.TimePosition = X / 10
	local Total, Frames = 0, 0
	repeat
		Total += task.wait()
		Frames = if math.abs(Control.R.J.Transform.X - X) < 0.01 then Frames + 1 else 0
	until Total >= 0.05 and Frames >= 3 and (not Until or Until()) or Total > 10
end
local function Say(Case, ...)
	local Words = table.pack(...)
	for Index = 1, Words.n do
		Words[Index] = tostring(Words[Index])
	end
	table.insert(Case.Lines, table.concat(Words, " "))
end
local function SayAll(Cases)
	for _, Case in Cases do
		for _, Line in Case.Lines do
			print(Line)
		end
		Case.Track:Stop(0)
	end
	task.wait()
	for _, Case in Cases do
		Case.R.Model:Destroy()
	end
end
-- each case's rig and its track of clip `Case[1]`, playing at speed 0 when `Playing`
local function Begin(Cases, Playing, Options)
	for _, Case in Cases do
		Case.Lines = {}
		Case.R = Rig(Options and Options(Case))
		Case.Track = Load(Case.R, Case[1])
		if Playing then
			Case.Track:Play(0, 1, 0)
		end
	end
end
-- sets every case's track to its `Step`th time, lets the engine pose them, then reads each
local function At(Cases, Times, Step, Read)
	for _, Case in Cases do
		local Time = Times(Case)[Step]
		if Time then
			Case.Track.TimePosition = Time
		end
	end
	Settle()
	for _, Case in Cases do
		local Time = Times(Case)[Step]
		if Time then
			Read(Case, Time)
		end
	end
end
local function Angle(C)
	local _, A = C:ToAxisAngle()
	return A
end

-- packed or not (a joint 1000 studs out: packed, its 4 studs read 3.9979248), and the rotations a running engine writes
do
	local Cases = {
		{ 1, "even", { 0, 0.25, 0.5, 1, 1.5 } },
		{ 2, "uneven", { 0, 0.25, 0.5, 1, 1.5, 2 } },
		{ 3, "even, cubic number poses", { 0, 0.25, 0.5, 1, 1.5 } },
		{ 10, "rotations uneven", { 0, 0.25, 0.5, 1, 1.5, 2.2 } },
		{ 11, "rotations of a curve", { 0, 0.1, 0.5, 1, 1.25, 1.9 } },
		{ 12, "rotations packed", { 0, 0.25, 0.5, 1, 1.5, 1.9 } },
	}
	Begin(Cases, false, function(Case)
		return { Face = Case[1] == 3 }
	end)
	for _, Case in Cases do
		Say(Case, Case[2], "length", P.f32(Case.Track.Length), "looped", Case.Track.Looped, "priority", Case.Track.Priority.Name)
		Case.Track:Play(0, 1, 0)
	end
	for Step = 1, 6 do
		At(Cases, function(Case) return Case[3] end, Step, function(Case, Time)
			local C, Face = Case.R.J.Transform, Case.R.Face
			Say(Case, Case[2], "at", Time, P.f32s(C.X, C.Y, C.Z, Angle(C)), if Face then "jaw " .. P.f32(Face.JawDrop) else "")
		end)
	end
	SayAll(Cases)
end

-- NumberPoses: their weights and easing, and packing (a server drives no FaceControls)
do
	local Cases = {
		{ 13, "faces linear" }, { 14, "faces cubic, weight 0" }, { 15, "faces constant" }, { 16, "a face missing" }, { 17, "one face cubic" },
		{ 18, "faces of a curve" }, { 25, "faces linear, weight 0" }, { 26, "a face of weight 0" }, { 27, "faces constant, weight 0" },
		{ 28, "faces linear out" }, { 29, "a face in the first keyframe" },
	}
	Begin(Cases, true, function()
		return { Face = true }
	end)
	for Step = 1, 4 do
		-- (1.5 s is past the end of the curve clip's 1 s, whose fade out a frame's length sets)
		At(Cases, function(Case) return if Case[1] == 18 then { 0, 0.25, 0.5 } else { 0, 0.25, 0.5, 1.5 } end, Step, function(Case, Time)
			local J = Case.R.J.Transform
			Say(Case, Case[2], "at", Time, P.f32s(J.X, J.Y), "jaw", P.f32(Case.R.Face.JawDrop))
		end)
	end
	SayAll(Cases)
end

-- keys before 0 s, keyframes at one time, one keyframe: times, poses, and the events of playing at speed 1 for so many seconds, or until the
-- one named has fired (a slow engine plays less in a second than the clock says)
do
	local Cases = {
		{ 4, "keys before 0", 1.7, "ended" }, { 5, "keys before 0, looped", 1.2, "loop" }, { 6, "keys only before 0", 0.4 },
		{ 7, "keys before 0, even", 1.7, "ended" }, { 19, "three before 0", 0.4 }, { 20, "one at -1", 0.4 }, { 21, "two at -1", 0.4 },
		{ 22, "keys before 0, uneven", 0.4 }, { 23, "two before 0, looped", 0.4 }, { 24, "two at 0 and one at 1", 0.7 },
		{ 30, "one at 0.5", 0.7, "ended" }, { 31, "one at -1, marked", 0.4 }, { 32, "two at 0", 0.4 }, { 33, "two at 1", 0.7 },
		{ 34, "two at 1 and one at 2", 0.7 }, { 35, "three before 0, marked", 0.4 }, { 36, "two before 0, looped, marked", 0.4 },
		{ 37, "one at 0", 0.4 }, { 38, "the joint from the second keyframe", 0.7 },
	}
	Begin(Cases, false)
	local Half
	for _, Case in Cases do
		local Track, Times = Case.Track, {}
		for _, Name in { "Neg", "Zero", "One", "Q", "A", "B", "C" } do
			local Ok, Time = pcall(Track.GetTimeOfKeyframe, Track, Name)
			table.insert(Times, Name .. "=" .. (if Ok then P.f32(Time) else "none"))
		end
		Say(Case, Case[2], "length", P.f32(Track.Length), "looped", Track.Looped, "times", table.concat(Times, " "))
		Say(Case, Case[2], "time of none", P.try(Track.GetTimeOfKeyframe, Track, "Nope"))
		Track:Play(0, 1, 0)
		if Case[1] == 30 then
			Half = Case
		end
	end
	local function Read(Case, Time)
		local J = Case.R.J.Transform
		Say(Case, Case[2], "at", Time, P.f32s(J.X, J.Y, Angle(J)), "time", P.f32(Case.Track.TimePosition))
	end
	for Step = 1, 3 do
		At(Cases, function(Case) return if Case[1] == 30 then { 0, 0.1 } else { 0, 0.1, 0.5 } end, Step, Read)
	end
	-- (its end: how far it has faded out in any one frame follows the frames' lengths)
	Half.Track.TimePosition = 0.5
	Settle(function()
		return Half.R.J.Transform.X == 0
	end)
	local J = Half.R.J.Transform
	Say(Half, Half[2], "at its end 0.5, once it has faded out", P.f32s(J.X, J.Y), "time", P.f32(Half.Track.TimePosition))
	for _, Case in Cases do
		Case.Track:Stop(0)
	end
	task.wait()
	task.wait()
	for _, Case in Cases do
		local Track, Out = Case.Track, {}
		Case.Out = Out
		Case.Conns = {
			Track.KeyframeReached:Connect(function(Name) table.insert(Out, "kf:" .. Name) end),
			Track.DidLoop:Connect(function() table.insert(Out, "loop") end),
			Track.Stopped:Connect(function() table.insert(Out, "stopped") end),
			Track.Ended:Connect(function() table.insert(Out, "ended") end),
		}
		for _, Mark in { "mA", "mB", "mC" } do
			table.insert(Case.Conns, Track:GetMarkerReachedSignal(Mark):Connect(function(Value) table.insert(Out, Mark .. "=" .. tostring(Value)) end))
		end
		Track:Play(0, 1, 1)
	end
	local Total, Left = 0, #Cases
	while Left > 0 do
		Total += task.wait()
		for _, Case in Cases do
			if Case.Conns and (if Case[4] then Case.Out[#Case.Out] == Case[4] or Total > 10 else Total >= Case[3]) then
				for _, Conn in Case.Conns do
					Conn:Disconnect()
				end
				Case.Conns = nil
				Left -= 1
				Say(Case, Case[2], "played", table.concat(Case.Out, " "))
			end
		end
	end
	SayAll(Cases)
end

-- every Motor6D and Bone a Pose names (the Pose Arm under Root): Motor6Ds joining Root to parts named Arm, Bones named Arm
-- under Root; a Bone under the Arm part or under another Bone is no Root's
do
	local Cases = {}
	for _, Case in {
		{ { Arms = 2 }, "two motors" }, { { Bones = { "root" } }, "a bone after the motor" }, { { BonesFirst = { "root" } }, "a bone before the motor" },
		{ { Bones = { "root", "root" } }, "two bones" }, { { Bones = { "arm" } }, "a bone under the arm" }, { { Bones = { "root", "chain" } }, "a bone under a bone" },
	} do
		table.insert(Cases, { 1, Case[2] .. " sequence", Case[1] })
		table.insert(Cases, { 8, Case[2] .. " curve", Case[1] })
	end
	Begin(Cases, true, function(Case)
		return Case[3]
	end)
	At(Cases, function() return { 0.5 } end, 1, function(Case)
		local Read = {}
		for _, J in Case.R.Joints do
			table.insert(Read, P.f32s(J.Transform.X, J.Transform.Y))
		end
		for _, Bone in Case.R.Bones do
			table.insert(Read, P.f32s(Bone.Transform.X, Bone.Transform.Y))
		end
		Say(Case, Case[2], table.concat(Read, " | "))
	end)
	SayAll(Cases)
end

-- a stopped looped track drifts round its clip, firing nothing
do
	local R = Rig()
	local Track = Load(R, 9)
	Track:Play(0, 1, 1)
	task.wait()
	Track.TimePosition = 0.9
	task.wait()
	local Fired = {}
	Track.KeyframeReached:Connect(function(Name) table.insert(Fired, Name) end)
	Track.DidLoop:Connect(function() table.insert(Fired, "loop") end)
	Track.Ended:Connect(function() table.insert(Fired, "ended") end)
	Track:Stop(4)
	local Total = 0
	while Total < 3 and Track.TimePosition >= 0.5 do
		Total += task.wait()
	end
	print("drift", "round", Track.TimePosition < 0.5, "fired", table.concat(Fired, " "), "playing", Track.IsPlaying)
	R.Model:Destroy()
end

-- the providers' copies of an asset: one each, kept, the first given after a yield and the rest at once
do
	local KSP = game:GetService("KeyframeSequenceProvider")
	local ACP = game:GetService("AnimationClipProvider")
	local function Yields(F, ...)
		local Flag = false
		task.defer(function() Flag = true end)
		local Ok, Got = pcall(F, ...)
		return Flag, if Ok then Got else P.err(Got)
	end
	local function Describe(I)
		local Attributes = {}
		for _, Name in { "Kind", "N" } do
			local Value = I:GetAttribute(Name)
			if Value ~= nil then
				table.insert(Attributes, Name .. "=" .. tostring(Value))
			end
		end
		return I.ClassName .. " " .. I.Name .. " [" .. table.concat(Attributes, ",") .. "] {" .. table.concat(I:GetTags(), ",") .. "} " .. #I:GetChildren()
	end
	for _, N in { 2, 8, 60 } do
		local Y1, A = Yields(KSP.GetKeyframeSequenceAsync, KSP, Id(N))
		local Y2, B = Yields(KSP.GetKeyframeSequenceAsync, KSP, Id(N))
		local Y3, C = Yields(ACP.GetAnimationClipAsync, ACP, Id(N))
		local Y4, D = Yields(ACP.GetAnimationClipAsync, ACP, Id(N))
		print("copies of", N, "yields", Y1, Y2, Y3, Y4, "same", A == B, C == D, "two", A ~= C, "parents", A.Parent, C.Parent)
		print("copies of", N, "ksp", Describe(A), "acp", Describe(C))
		local KA, KC = A:FindFirstChild("A"), C:FindFirstChild("A")
		print("copies of", N, "keyframes", KA and Describe(KA), KC and Describe(KC))
	end
	local A = KSP:GetKeyframeSequenceAsync(Id(2))
	A.Name = "Renamed"
	A:ClearAllChildren()
	local B = KSP:GetKeyframeSequenceAsync(Id(2))
	A:Destroy()
	local C = KSP:GetKeyframeSequenceAsync(Id(2))
	print("changed copy", B == A, C == A, C.Name, #C:GetChildren())
	local R = Rig()
	local Track = Load(R, 2)
	print("a track after the copy changed", P.f32(Track.Length))
	R.Model:Destroy()
	local R2 = Rig()
	Load(R2, 9)
	local Y1 = Yields(KSP.GetKeyframeSequenceAsync, KSP, Id(9))
	local Y2 = Yields(ACP.GetAnimationClipAsync, ACP, Id(9))
	print("first copies after a track loaded it", Y1, Y2)
	R2.Model:Destroy()
	-- a curve that arrives whole takes its channels by the names it arrives with (renamed before anything asked)
	local Clip = ACP:GetAnimationClipAsync(Id(8))
	local Position = Clip.Root.Arm.Position
	local X = Position:FindFirstChild("X")
	X.Name = "Was"
	local Y = Position:FindFirstChild("Y")
	print("arrived renamed", Position:X() == X, Position:X() and Position:X().Name, Position:Y() == Y)
	local Copy = Clip:Clone()
	local CP = Copy.Root.Arm.Position
	local CX, CY = CP:FindFirstChild("Was"), CP:FindFirstChild("Y")
	CY.Name = "X"
	print("a clone of it", CP:X() == CX, CP:X() and CP:X().Name, CP:Y() == CY, CP:Y() and CP:Y().Name)
end

-- easing: X goes 0 to 1 over the first second of an unevenly keyed clip, read at each 0.05 s
do
	local Cases, Times = {}, {}
	for Index, Label in { "CubicIn", "CubicOut", "CubicInOut", "ElasticIn", "ElasticOut", "ElasticInOut", "BounceIn", "BounceOut", "BounceInOut", "CubicV2In", "CubicV2Out", "CubicV2InOut" } do
		table.insert(Cases, { 39 + Index, Label, {} })
	end
	for Step = 1, 19 do
		table.insert(Times, Step * 0.05)
	end
	Begin(Cases, true)
	for Step = 1, 19 do
		At(Cases, function() return Times end, Step, function(Case)
			table.insert(Case[3], P.f32(Case.R.J.Transform.X))
		end)
	end
	for _, Case in Cases do
		Say(Case, "ease", Case[2], table.concat(Case[3], " "))
	end
	SayAll(Cases)
end
