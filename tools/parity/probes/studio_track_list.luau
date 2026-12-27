-- GetPlayingAnimationTracks lists the tracks its Animator steps, in the order they joined: a stopped one until the step after its fade is
-- over, and one played again where it was. Changed and GetPropertyChangedSignal hear a track's IsPlaying and Looped, not its Priority,
-- TimePosition, Speed or weights. Destroying a track changes none of it: one that plays goes on, and one stopped before or after is
-- listed until its fade is over. A rig without a joint fades nothing, so there one stopped with a fade stays listed, destroyed or not.
-- parity: physics=on
-- members: Animator:GetPlayingAnimationTracks, AnimationTrack.IsPlaying, AnimationTrack.Looped
local Provider = game:GetService("KeyframeSequenceProvider")
local function Clip(Loop, Length)
	local Sequence = Instance.new("KeyframeSequence")
	Sequence.Loop = Loop
	for _, Time in { 0, Length } do
		local Keyframe = Instance.new("Keyframe")
		Keyframe.Time = Time
		local Base, Arm = Instance.new("Pose"), Instance.new("Pose")
		Base.Name, Base.Weight, Arm.Name, Arm.Parent, Base.Parent = "Base", 0, "Arm", Base, Keyframe
		Keyframe.Parent = Sequence
	end
	return Provider:RegisterKeyframeSequence(Sequence)
end
local Model = Instance.new("Model")
local Parts = {}
for _, Name in { "Base", "Arm" } do
	local Part = Instance.new("Part")
	Part.Name, Part.Anchored, Part.CanCollide, Part.CFrame, Part.Parent = Name, Name == "Base", false, CFrame.new(0, 1200, 0), Model
	Parts[Name] = Part
end
local Joint = Instance.new("Motor6D")
Joint.Part0, Joint.Part1, Joint.Parent = Parts.Base, Parts.Arm, Parts.Base
local Controller = Instance.new("AnimationController")
local Animator = Instance.new("Animator")
Animator.Parent, Controller.Parent, Model.Parent = Controller, Model, workspace
local Names = {}
local function Load(Name, Id)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = Id
	local Track = Animator:LoadAnimation(Animation)
	Names[Track] = Name
	return Track
end
local function List()
	local Out = {}
	for _, Track in Animator:GetPlayingAnimationTracks() do
		table.insert(Out, Names[Track])
	end
	return if #Out == 0 then "none" else table.concat(Out, " ")
end
local Hold, Short = Clip(true, 5), Clip(false, 0.3)
local A, B, C = Load("A", Hold), Load("B", Hold), Load("C", Hold)
print("loaded", List())
B:Play(0)
A:Play(0)
C:Play(0)
print("played B A C", List())
task.wait(0.1)
B:Play(0)
print("B played again", List())
B:Stop(0)
print("B stopped at once", List())
task.wait(0.1)
print("a moment later", List())
B:Play(0)
print("B played", List())
A:Stop(0.3)
print("A fading", List(), A.IsPlaying)
task.wait(0.15)
print("A half faded", List())
A:Play(0)
print("A back", List())
A:Stop(0.1)
C:Stop(0.1)
B:Stop(0.1)
task.wait(0.4)
print("all faded", List())
local D = Load("D", Short)
D.Stopped:Connect(function() print("in Stopped", List(), D.IsPlaying) end)
D.Ended:Connect(function() print("in Ended", List()) end)
D:Play(0)
task.wait(1)
print("D over", List())

-- what Changed hears
local Seen = {}
local E = Load("E", Short)
E.Changed:Connect(function(Name) table.insert(Seen, Name) end)
for _, Name in { "IsPlaying", "Speed", "WeightCurrent", "WeightTarget", "TimePosition", "Looped", "Priority", "Length" } do
	E:GetPropertyChangedSignal(Name):Connect(function() table.insert(Seen, `signal {Name}`) end)
end
E.Stopped:Connect(function() table.insert(Seen, "Stopped") end)
Animator.AnimationPlayed:Connect(function() table.insert(Seen, "AnimationPlayed") end)
local function Did(What)
	task.wait(0.05)
	print(What, if #Seen == 0 then "nothing" else table.concat(Seen, ", "))
	table.clear(Seen)
end
E:Play(0.1, 0.5, 0.1)
Did("Play")
E:Play(0.1, 0.5, 0.1)
Did("Play again")
E:AdjustSpeed(0.2)
Did("AdjustSpeed")
E:AdjustWeight(0.7, 0)
Did("AdjustWeight")
E.TimePosition = 0.1
Did("TimePosition")
E.Looped = true
Did("Looped")
E.Priority = Enum.AnimationPriority.Movement
Did("Priority")
E:Stop(0)
Did("Stop")
E.Looped = false
Did("Looped back")
E:Play(0)
task.wait(0.8)
Did("Play to the end")
-- a destroyed track, and a rig without a joint
local Ways = {
	{ "Stop(0), Destroy", function(Track) Track:Stop(0) Track:Destroy() end },
	{ "Stop(0.3), Destroy", function(Track) Track:Stop(0.3) Track:Destroy() end },
	{ "Stop(0.3), Destroy as it fades", function(Track) Track:Stop(0.3) task.wait(0.1) Track:Destroy() end },
	{ "Destroy", function(Track) Track:Destroy() end },
	{ "Destroy, Stop(0.3)", function(Track) Track:Destroy() Track:Stop(0.3) end },
	{ "Stop(0.3)", function(Track) Track:Stop(0.3) end },
}
for _, Rig in { "with a joint", "without a joint" } do
	if Rig == "without a joint" then
		Joint:Destroy()
	end
	for _, Way in Ways do
		local Track = Load("F", Hold)
		Track:Play(0)
		task.wait(0.1)
		Way[2](Track)
		local Now, Time = List(), Track.TimePosition
		task.wait(0.1)
		local Soon = List()
		task.wait(0.6)
		print(`{Rig}, {Way[1]}:`, Now, "| 0.1 s later", Soon, "| 0.7 s later", List(), Track.IsPlaying, if Track.TimePosition == Time then "stands" else "moved")
		Track:Stop(0)
		task.wait(0.1)
	end
end
Model:Destroy()
