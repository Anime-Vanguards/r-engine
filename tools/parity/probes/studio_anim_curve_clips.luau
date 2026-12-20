-- What a joint's Transform is while a CurveAnimation drives it, with the track stopped at a TimePosition. Roblox's reference
-- (CurveAnimation): under the clip lies a Folder for each animated joint, whose Position (a Vector3Curve) "can drive the local
-- translation" and whose Rotation (an EulerRotationCurve or a RotationCurve) "can drive the local rotation of the Motor6D". Each
-- curve is also asked for its own value at that time, so the recording decides whether a playing clip gives a curve's value to
-- the last digit. What each block decides:
--   linear, cubic: RotationCurves between two keys; euler: the six rotation orders; position: a Vector3Curve alone and beside a turn
--   face: a FloatCurve named after a FaceControls property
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
local Linear, Cubic = Enum.KeyInterpolationMode.Linear, Enum.KeyInterpolationMode.Cubic
local Rng = P.rng(606)
local function Any(Most)
	local X, Y, Z = Rng.real(-Most, Most), Rng.real(-Most, Most), Rng.real(-Most, Most)
	return CFrame.Angles(X, Y, Z)
end
local Order, Curves = {}, {}
local function Add(Name, Rotation, Position)
	table.insert(Order, Name)
	Curves[Name] = { Rotation = Rotation, Position = Position }
end
local function Turns(First, Last, Mode)
	local Made = Instance.new("RotationCurve")
	for At, Value in { First, Last, First } do
		Made:InsertKey(RotationCurveKey.new(At - 1, Value, Mode))
	end
	return Made
end
local function Floats(Made, First, Last, Mode)
	Made:SetKeys({ FloatCurveKey.new(0, First, Mode), FloatCurveKey.new(1, Last, Mode), FloatCurveKey.new(2, First, Mode) })
end
local function Spots(Mode)
	local Made = Instance.new("Vector3Curve")
	for _, Channel in { Made:X(), Made:Y(), Made:Z() } do
		local First = Rng.real(-5, 5)
		Floats(Channel, First, Rng.real(-5, 5), Mode)
	end
	return Made
end
Step("curves", function()
	Add("linear-1", Turns(CFrame.identity, CFrame.Angles(0.01, 0, 0), Linear))
	Add("linear-2", Turns(CFrame.identity, CFrame.Angles(0, 0.9, 0), Linear))
	Add("linear-3", Turns(CFrame.Angles(0, 0, -2), CFrame.Angles(0, 0, 2), Linear))
	for Index = 4, 9 do
		local First = Any(3)
		Add("linear-" .. Index, Turns(First, if Index < 6 then First * Any(0.2) else Any(3), Linear))
	end
	for Index = 1, 3 do
		local First = Any(3)
		Add("cubic-" .. Index, Turns(First, Any(3), Cubic))
	end
	for _, Name in { "XYZ", "XZY", "YZX", "YXZ", "ZXY", "ZYX" } do
		local Made = Instance.new("EulerRotationCurve")
		Made.RotationOrder = Enum.RotationOrder[Name]
		Floats(Made:X(), 0.2, 1.3, Linear)
		Floats(Made:Y(), -0.7, 0.9, Linear)
		Floats(Made:Z(), 2, -1, Cubic)
		Add("euler-" .. Name, Made)
	end
	Add("position-linear", nil, Spots(Linear))
	Add("position-cubic", nil, Spots(Cubic))
	local First = Any(3)
	Add("position-turn", Turns(First, Any(3), Linear), Spots(Linear))
end)
Step("play", function()
	local Clip = Instance.new("CurveAnimation")
	Clip.Loop = false
	local Base = Instance.new("Folder")
	Base.Name = "Base"
	Base.Parent = Clip
	for _, Name in Order do
		local Folder = Instance.new("Folder")
		Folder.Name = Name
		for Kind, Made in Curves[Name] do
			local Copy = Made:Clone()
			Copy.Name = Kind
			Copy.Parent = Folder
		end
		Folder.Parent = Base
	end
	local Body = Rig(Order)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = game:GetService("AnimationClipProvider"):RegisterAnimationClip(Clip)
	local Track = Body.Animator:LoadAnimation(Animation)
	local Start = os.clock()
	while Track.Length == 0 and os.clock() - Start < 10 do
		task.wait()
	end
	print("length " .. P.num(Track.Length))
	Hold(Track)
	for _, Time in { 0, 0.1, 0.25, 0.5, 0.7, 1, 1.6 } do
		Track.TimePosition = Time
		Settle()
		for _, Name in Order do
			local Given, Value = Curves[Name], Body.Joints[Name].Transform
			if Given.Position then
				local Spot = Given.Position:GetValueAtTime(Time)
				print(string.format("%s curve-position at %g ", Name, Time) .. P.nums(Spot[1], Spot[2], Spot[3]))
				print(string.format("%s position at %g ", Name, Time) .. P.nums(Value.X, Value.Y, Value.Z))
			end
			if Given.Rotation then
				local Rotation = Given.Rotation
				local Own = if Rotation:IsA("RotationCurve") then Rotation:GetValueAtTime(Time) else Rotation:GetRotationAtTime(Time)
				print(string.format("%s curve at %g ", Name, Time) .. Turn(Own))
				print(string.format("%s at %g ", Name, Time) .. Turn(Value))
			end
		end
	end
	Track:Stop(0)
	Body.Model:Destroy()
end)
Step("face", function()
	local Clip = Instance.new("CurveAnimation")
	Clip.Loop = false
	local Base, Head, Folder = Instance.new("Folder"), Instance.new("Folder"), Instance.new("Folder")
	Base.Name = "Base"
	Head.Name = "Head"
	Folder.Name = "FaceControls"
	for Name, Ends in { JawDrop = { 0.1, 0.8 }, Pucker = { -0.5, 1.5 } } do
		local Made = Instance.new("FloatCurve")
		Made.Name = Name
		Floats(Made, Ends[1], Ends[2], Linear)
		Made.Parent = Folder
	end
	Folder.Parent = Head
	Head.Parent = Base
	Base.Parent = Clip
	local Body = Rig({ "Head" })
	local Face = Instance.new("FaceControls")
	Face.Parent = Body.Joints.Head.Part1
	local Animation = Instance.new("Animation")
	Animation.AnimationId = game:GetService("AnimationClipProvider"):RegisterAnimationClip(Clip)
	local Track = Body.Animator:LoadAnimation(Animation)
	local Start = os.clock()
	while Track.Length == 0 and os.clock() - Start < 10 do
		task.wait()
	end
	Hold(Track)
	for _, Time in { 0, 0.1, 0.3, 0.7, 1 } do
		Track.TimePosition = Time
		Settle()
		print(`face at {Time} ` .. P.nums(Face.JawDrop, Face.Pucker))
	end
	Track:Stop(0)
	Body.Model:Destroy()
end)
