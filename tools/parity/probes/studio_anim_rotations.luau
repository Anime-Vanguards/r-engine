-- What a joint's Transform is between two keys of a KeyframeSequence that turn it, with a track of the sequence stopped at a
-- TimePosition (no other animation plays). Each Pose's CFrame is "applied to the Motor6D" and "Poses interpolate linearly
-- between keyframes" (Roblox's reference: Pose, PoseEasingStyle.Linear); the pages give no formula and no precision, so the
-- recording decides them. What each block decides:
--   key: the two CFrames given (the same numbers must reach both engines, or no digit below can be compared)
--   x y z: turns about one axis from no turn, 0.001 rad to half a turn (does a small angle take another path, and what
--     happens where the two ways round are equally long)
--   s: turns about one axis from a turned start, two of them with keys more than half a turn apart
--   d: several axes at once, the second key a small turn (0.002 to 1 rad) from the first
--   f: several axes at once, both keys any rotation
--   e: the same rotation in both keys; h: keys close to half a turn, about each axis
--   p: a joint that moves without turning, and one that does both
-- (every third turn, by its number, was set aside before the recording: a formula has to give those too)
-- members: Pose.CFrame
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
local Pairs, Order = {}, {}
local function Add(Name, First, Last)
	local Full = string.format("%s%02d", Name, #Order + 1)
	Pairs[Full] = { First, Last }
	table.insert(Order, Full)
end
local One = CFrame.identity
for _, Angle in { 0.001, 0.02, 0.1, 0.35, 0.8, 1.5, 2.4, 3.1 } do
	Add("x", One, CFrame.Angles(Angle, 0, 0))
end
for _, Angle in { 0.005, 0.05, 0.2, 0.6, 1.1, 2, 2.9, math.pi } do
	Add("y", One, CFrame.Angles(0, Angle, 0))
end
for _, Angle in { -0.3, 1.9 } do
	Add("z", One, CFrame.Angles(0, 0, Angle))
end
Add("s", CFrame.Angles(0, -0.4, 0), CFrame.Angles(0, 0.9, 0))
Add("s", CFrame.Angles(-1.5, 0, 0), CFrame.Angles(1.5, 0, 0))
Add("s", CFrame.Angles(0, 0, -2), CFrame.Angles(0, 0, 2))
Add("s", CFrame.Angles(0, 3, 0), CFrame.Angles(0, -3, 0))
local Rng = P.rng(20261220)
local function Any(Most)
	local X, Y, Z = Rng.real(-Most, Most), Rng.real(-Most, Most), Rng.real(-Most, Most)
	return CFrame.Angles(X, Y, Z)
end
for _, Most in { 0.002, 0.01, 0.03, 0.08, 0.15, 0.3, 0.6, 1 } do
	local First = Any(3)
	Add("d", First, First * Any(Most))
end
for _ = 1, 10 do
	local First = Any(3)
	Add("f", First, Any(3))
end
Add("e", One, One)
Add("e", CFrame.Angles(0, math.pi / 2, 0), CFrame.Angles(0, math.pi / 2, 0))
local Same = Any(3)
Add("e", Same, Same)
Add("h", CFrame.Angles(3, 0.05, 0), CFrame.Angles(3.1, 0, 0.1))
Add("h", CFrame.Angles(0.05, 3, 0), CFrame.Angles(0, 3.1, 0.1))
Add("h", CFrame.Angles(0.05, 0, 3), CFrame.Angles(0, 0.1, 3.1))
local Moved = {}
local function Spot()
	local X, Y, Z = Rng.real(-5, 5), Rng.real(-5, 5), Rng.real(-5, 5)
	return CFrame.new(X, Y, Z)
end
for Index = 1, 4 do
	local First, Last = Spot(), Spot()
	if Index > 2 then
		First *= Any(3)
		Last *= Any(3)
	end
	Add("p", First, Last)
	Moved[Order[#Order]] = true
end
local function Text(Name, Value)
	return if Moved[Name] then Whole(Value) else Turn(Value)
end
for _, Name in Order do
	for At, Value in Pairs[Name] do
		print(`key {Name} {At} ` .. Text(Name, Value))
	end
end

Step("play", function()
	local Body = Rig(Order)
	local Keys = { { 0, {} }, { 1, {} } }
	for _, Name in Order do
		Keys[1][2][Name] = Pairs[Name][1]
		Keys[2][2][Name] = Pairs[Name][2]
	end
	local Track = Load(Body.Animator, Sequence(Keys, Order))
	print("length " .. P.num(Track.Length))
	Hold(Track)
	for _, Time in { 0, 0.1, 0.25, 0.5, 0.7, 0.95 } do
		Track.TimePosition = Time
		Settle()
		print("time " .. P.nums(Time, Track.TimePosition))
		for _, Name in Order do
			print(string.format("%s at %g ", Name, Time) .. Text(Name, Body.Joints[Name].Transform))
		end
	end
	Track:Stop(0)
	Body.Model:Destroy()
end)
