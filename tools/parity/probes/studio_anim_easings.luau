-- The value each PoseEasingStyle and PoseEasingDirection gives on its way from one key to the next, read from a joint's Transform
-- with the track stopped at a TimePosition. Roblox's reference names the curves (PoseEasingStyle; PoseEasingDirection: In
-- "reversed, with the easing becoming linear as it approaches the next keyframe", Out "applied in the forward direction", InOut
-- "two easing curves are applied back-to-back") and gives no formula. What each block decides:
--   ease: the curve itself, as positions from 0 to 1, 0 to 10 and 0 to -0.3 and as a turn from 0 to 1 rad (is the turn driven
--     by the same fraction), for the six styles in the three directions
--   later: the same curves between keys at 0.4 and 1.9 s: does a curve follow the part of the way alone or the seconds too
--   which: which of the two keys' styles counts
-- members: PoseBase.EasingStyle, PoseBase.EasingDirection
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
local First, Last = CFrame.identity, CFrame.new(1, 10, -0.3) * CFrame.Angles(0, 1, 0)
local Order, Kind = {}, {}
for _, Style in { "Linear", "Constant", "Elastic", "Cubic", "Bounce", "CubicV2" } do
	for _, Direction in { "In", "Out", "InOut" } do
		local Name = Style .. "-" .. Direction
		table.insert(Order, Name)
		Kind[Name] = { Enum.PoseEasingStyle[Style], Enum.PoseEasingDirection[Direction] }
	end
end
-- the position, then the cosine and the sine of the turn
local function Read(Value)
	local X, Y, Z, R00, _, R02 = Value:GetComponents()
	return P.nums(X, Y, Z, R00, R02)
end
local function Run(Label, Keys, Names, Times)
	local Body = Rig(Names)
	local Track = Load(Body.Animator, Sequence(Keys, Names))
	Hold(Track)
	for _, Time in Times do
		Track.TimePosition = Time
		Settle()
		print(Label .. " time " .. P.nums(Time, Track.TimePosition))
		for _, Name in Names do
			print(string.format("%s %s at %g ", Label, Name, Time) .. Read(Body.Joints[Name].Transform))
		end
	end
	Track:Stop(0)
	Body.Model:Destroy()
end
Step("ease", function()
	local Keys = { { 0, {} }, { 1, {} } }
	for _, Name in Order do
		Keys[1][2][Name] = { First, Kind[Name][1], Kind[Name][2] }
		Keys[2][2][Name] = Last
	end
	Run("ease", Keys, Order, { 0, 0.05, 0.1, 0.2, 0.25, 0.3, 0.4, 0.45, 0.5, 0.55, 0.6, 0.7, 0.75, 0.8, 0.9, 0.95, 0.99 })
end)
Step("later", function()
	local Keys = { { 0, {} }, { 0.4, {} }, { 1.9, {} } }
	for _, Name in Order do
		Keys[1][2][Name] = First
		Keys[2][2][Name] = { First, Kind[Name][1], Kind[Name][2] }
		Keys[3][2][Name] = Last
	end
	Run("later", Keys, Order, { 0.4, 0.55, 0.7, 0.85, 1.15, 1.45, 1.7 })
end)
Step("which", function()
	local Bounce, CubicV2 = Enum.PoseEasingStyle.Bounce, Enum.PoseEasingStyle.CubicV2
	local In, Out = Enum.PoseEasingDirection.In, Enum.PoseEasingDirection.Out
	Run("which", {
		{ 0, { last = First, both = { First, Bounce, Out } } },
		{ 1, { last = { Last, Bounce, Out }, both = { Last, CubicV2, In } } },
	}, { "last", "both" }, { 0.25, 0.6 })
end)
