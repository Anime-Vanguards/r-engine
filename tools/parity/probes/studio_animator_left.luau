-- What studio_animator_destroyed.luau leaves open: whether a destroyed Animator still lists a track no script holds, after collections;
-- which rigs stand still: a joint with a part unset, an AnimationConstraint driven or not, disabled or without its part, a disabled
-- Motor6D beside a Bone or beside a whole one; a track stopped while its model is out of the world; and a track whose asset is still on
-- the way when its Animator is destroyed.
-- parity: physics=on
-- members: AnimationTrack.IsPlaying, AnimationTrack.Length, Animator:GetPlayingAnimationTracks
local Provider = game:GetService("KeyframeSequenceProvider")
local function Clip(Loop, Length)
	local Sequence = Instance.new("KeyframeSequence")
	Sequence.Loop = Loop
	for _, Time in { 0, Length } do
		local Keyframe = Instance.new("Keyframe")
		Keyframe.Time = Time
		local Base, Arm = Instance.new("Pose"), Instance.new("Pose")
		Base.Name, Base.Weight, Arm.Name, Arm.CFrame, Arm.Parent, Base.Parent = "Base", 0, "Arm", CFrame.new(3, 0, 0), Base, Keyframe
		Keyframe.Parent = Sequence
	end
	return Provider:RegisterKeyframeSequence(Sequence)
end
local Count = 0
local function Rig(Holder: string?)
	Count += 1
	local Model = Instance.new("Model")
	local Parts = {}
	for _, Name in { "Base", "Arm" } do
		local Part = Instance.new("Part")
		Part.Name, Part.Anchored, Part.CanCollide, Part.CFrame, Part.Parent = Name, Name == "Base", false, CFrame.new(Count * 20, 1100, 0), Model
		Parts[Name] = Part
	end
	local Joint = Instance.new("Motor6D")
	Joint.Part0, Joint.Part1, Joint.Parent = Parts.Base, Parts.Arm, Parts.Base
	local Controller = Instance.new(Holder or "AnimationController")
	if Controller:IsA("Humanoid") then
		Controller.RequiresNeck, Controller.EvaluateStateMachine = false, false
	end
	local Animator = Instance.new("Animator")
	Animator.Parent, Controller.Parent, Model.Parent = Controller, Model, workspace
	return { Model = Model, Arm = Parts.Arm, Joint = Joint, Controller = Controller, Animator = Animator }
end
local function Load(One, Id)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = Id
	local Track = One.Animator:LoadAnimation(Animation)
	local Events = {}
	Track.Stopped:Connect(function() table.insert(Events, "Stopped") end)
	Track.Ended:Connect(function() table.insert(Events, "Ended") end)
	return Track, Events
end
local Hold = Clip(true, 5)
local function Waste()
	for _ = 1, 200 do
		local _ = table.create(50000, 0)
		task.wait()
	end
end
-- the asset on the way (first here, so that no character has loaded it yet)
local Idle = "http://www.roblox.com/asset/?id=507766951"
local Whole, Gone = Rig(), Rig()
local Arrives = Load(Whole, Idle)
local Late, Events = Load(Gone, Idle)
Arrives:Play(0)
Late:Play(0)
local Waiting = Late.Length == 0
Gone.Animator:Destroy()
local function Say(When)
	print("asset on the way,", When, "has a length", Late.Length > 0, "playing", Late.IsPlaying, "time", P.f32(Late.TimePosition), "weight", P.f32(Late.WeightCurrent), "listed", #Gone.Animator:GetPlayingAnimationTracks(), "events", #Events)
end
print("on the way when destroyed", Waiting)
Say("at once")
local Start = os.clock()
while Arrives.Length == 0 and os.clock() - Start < 10 do
	task.wait()
end
task.wait(1)
print("the other Animator's has a length", Arrives.Length > 0, "time moves", Arrives.TimePosition > 0)
Say("after it came")
Late:Stop(0)
task.wait(0.2)
print("then stopped", Late.IsPlaying, "events", table.concat(Events, " "))
Whole.Model:Destroy()
Gone.Model:Destroy()
-- a track no script holds
for _, Way in { "Animator destroyed", "model destroyed", "left alone" } do
	local One = Rig()
	do
		local Animation = Instance.new("Animation")
		Animation.AnimationId = Hold
		One.Animator:LoadAnimation(Animation):Play(0)
	end
	task.wait(0.1)
	if Way == "Animator destroyed" then One.Animator:Destroy() elseif Way == "model destroyed" then One.Model:Destroy() end
	Waste()
	local Listed = One.Animator:GetPlayingAnimationTracks()
	print("held by no script,", Way, "listed", #Listed, "playing", Listed[1] and Listed[1].IsPlaying)
	One.Model:Destroy()
end
-- which rigs stand still
local function Moves(What, Track)
	local Time = Track.TimePosition
	task.wait(0.3)
	print(What, "time moves", Track.TimePosition ~= Time, "weight", P.f32(Track.WeightCurrent))
end
local function Constrain(One, Kinematic)
	One.Joint:Destroy()
	local Made = Instance.new("AnimationConstraint")
	for Index, Part in { One.Model.Base, One.Arm } do
		local Attachment = Instance.new("Attachment")
		Attachment.Name, Attachment.Parent = "Joint", Part
		Made[`Attachment{Index - 1}`] = Attachment
	end
	Made.IsKinematic, Made.Parent = Kinematic, One.Arm
	return Made
end
local One = Rig()
One.Joint.Part1 = nil
local Track = Load(One, Hold)
Track:Play(0)
Moves("Part1 unset", Track)
One.Joint.Part1 = One.Arm
Moves("Part1 given", Track)
One.Joint.Part0 = nil
Moves("Part0 unset", Track)
One.Model:Destroy()
for _, Kinematic in { true, false } do
	local Name = `AnimationConstraint, IsKinematic {Kinematic},`
	One = Rig()
	local Made = Constrain(One, Kinematic)
	Track = Load(One, Hold)
	Track:Play(0)
	Moves(Name, Track)
	Made.Enabled = false
	Moves(`{Name} disabled`, Track)
	Made.Enabled = true
	Moves(`{Name} enabled`, Track)
	local Attachment = Made.Attachment1
	Made.Attachment1 = nil
	Moves(`{Name} Attachment1 unset`, Track)
	Made.Attachment1 = Attachment
	Moves(`{Name} Attachment1 given`, Track)
	One.Arm:Destroy()
	Moves(`{Name} arm destroyed`, Track)
	One.Model:Destroy()
end
One = Rig()
local Bone = Instance.new("Bone")
Bone.Name, Bone.Parent = "Tail", One.Model.Base
One.Joint.Enabled = false
Track = Load(One, Hold)
Track:Play(0)
Moves("a disabled Motor6D and a Bone", Track)
One.Model:Destroy()
One = Rig()
local Leg = One.Arm:Clone()
Leg.Name, Leg.Parent = "Leg", One.Model
local Second = Instance.new("Motor6D")
Second.Part0, Second.Part1, Second.Parent = One.Model.Base, Leg, One.Model.Base
One.Joint.Enabled = false
Track = Load(One, Hold)
Track:Play(0)
Moves("one of two Motor6Ds disabled", Track)
Second.Enabled = false
Moves("both disabled", Track)
One.Model:Destroy()
-- stopped while its model is out
for _, Fade in { 0, 0.2 } do
	One = Rig()
	local Stopped, Events = Load(One, Hold)
	Stopped:Play(0)
	task.wait(0.1)
	One.Model.Parent = nil
	task.wait(0.1)
	Stopped:Stop(Fade)
	task.wait(0.4)
	print(`Stop({Fade}) while out, out`, "listed", #One.Animator:GetPlayingAnimationTracks(), "events", table.concat(Events, " "))
	One.Model.Parent = workspace
	task.wait(0.6)
	print(`Stop({Fade}) while out, back`, "listed", #One.Animator:GetPlayingAnimationTracks(), "events", table.concat(Events, " "))
	One.Model:Destroy()
end
