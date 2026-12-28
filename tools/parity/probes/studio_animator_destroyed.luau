-- A playing track whose Animator is destroyed, alone or with what holds it, stays as it is: IsPlaying true, its weight and time where they
-- were, no Stopped and no Ended, and the Animator still lists it, after collections too. A Stop then fires Stopped, never Ended. A model
-- taken out, which isn't destroyed, stands still the same way until it is back. A rig none of whose joints holds two parts together
-- stands still too: a Stop with no fade ends there, one with a fade never does. A Humanoid's Animator is as an AnimationController's.
-- parity: physics=on
-- members: AnimationTrack.IsPlaying, AnimationTrack.Stopped, AnimationTrack.Ended, Animator:GetPlayingAnimationTracks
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
local Hold, Short = Clip(true, 5), Clip(false, 0.5)
local Ways = {
	{ "Animator destroyed", function(One) One.Animator:Destroy() end },
	{ "controller destroyed", function(One) One.Controller:Destroy() end },
	{ "model destroyed", function(One) One.Model:Destroy() end },
	{ "model cleared", function(One) One.Model:ClearAllChildren() end },
	{ "arm destroyed", function(One) One.Arm:Destroy() end },
	{ "joint destroyed", function(One) One.Joint:Destroy() end },
	{ "model taken out", function(One) One.Model.Parent = nil end },
	{ "arm taken out", function(One) One.Arm.Parent = nil end },
	{ "joint disabled", function(One) One.Joint.Enabled = false end },
}
table.insert(Ways, { "Humanoid's Animator destroyed", Ways[1][2], "Humanoid" })
table.insert(Ways, { "Humanoid destroyed", Ways[2][2], "Humanoid" })
table.insert(Ways, { "Humanoid's joint disabled", Ways[9][2], "Humanoid" })
for _, Way in Ways do
	local One = Rig(Way[3] :: any)
	local Track, Events = Load(One, Hold)
	Track:Play(0)
	task.wait(0.1)
	local Animator = One.Animator
	Way[2](One)
	local Time = Track.TimePosition
	task.wait(0.2)
	print(Way[1], Track.IsPlaying, "weight", P.f32(Track.WeightCurrent), "time stands", Track.TimePosition == Time, "listed", #Animator:GetPlayingAnimationTracks(), "events", #Events)
	Track:Stop(0)
	task.wait(0.2)
	print(Way[1], "then stopped", Track.IsPlaying, "events", table.concat(Events, " "))
	One.Model:Destroy()
end
-- one that would have ended by itself, and one that was fading out
local One = Rig()
local Track, Events = Load(One, Short)
Track:Play(0)
task.wait(0.1)
One.Animator:Destroy()
task.wait(1.2)
print("one with an end", Track.IsPlaying, "events", #Events, "pose", P.f32(One.Joint.Transform.X))
One.Model:Destroy()
-- a Stop with a fade where no joint holds, and the joint back
One = Rig()
Track, Events = Load(One, Hold)
Track:Play(0)
task.wait(0.1)
One.Joint.Enabled = false
Track:Stop(0.2)
task.wait(0.6)
print("a fade with the joint disabled", Track.IsPlaying, "weight", P.f32(Track.WeightCurrent), "listed", #One.Animator:GetPlayingAnimationTracks(), "events", table.concat(Events, " "))
One.Joint.Enabled = true
task.wait(0.6)
print("enabled again", "weight", P.f32(Track.WeightCurrent), "listed", #One.Animator:GetPlayingAnimationTracks(), "events", table.concat(Events, " "))
One.Model:Destroy()
-- a model taken out and put back
One = Rig()
Track, Events = Load(One, Short)
Track:Play(0)
task.wait(0.1)
One.Model.Parent = nil
task.wait(0.8)
print("model out", Track.IsPlaying, "events", #Events)
One.Model.Parent = workspace
task.wait(1.2)
print("model back", Track.IsPlaying, "events", table.concat(Events, " "))
One.Model:Destroy()
One = Rig()
Track, Events = Load(One, Hold)
Track:Play(0)
task.wait(0.1)
Track:Stop(0.2)
local Fading = One.Animator
Fading:Destroy()
task.wait(0.6)
print("one that faded", Track.IsPlaying, "listed", #Fading:GetPlayingAnimationTracks(), "events", table.concat(Events, " "))
One.Model:Destroy()
