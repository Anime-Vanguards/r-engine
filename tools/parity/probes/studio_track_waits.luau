-- A track stopped while its asset is still loading: a Stop(0) ends it at the next step, a fade waits for the asset, and the track is listed
-- until then. Then the end of a short clip with DidLoop heard, and which of two tracks of one id GetTrackByAnimationId gives.
-- parity: physics=on
-- members: Animator:GetTrackByAnimationId, AnimationTrack.Length
local Provider = game:GetService("KeyframeSequenceProvider")
local Model = Instance.new("Model")
local Parts = {}
for _, Name in { "Root", "Arm" } do
	local Part = Instance.new("Part")
	Part.Name, Part.Anchored, Part.CanCollide = Name, Name == "Root", false
	Part.CFrame, Part.Parent = CFrame.new(0, 1200, 0), Model
	Parts[Name] = Part
end
local Joint = Instance.new("Motor6D")
Joint.Part0, Joint.Part1, Joint.Parent = Parts.Root, Parts.Arm, Parts.Root
local Controller = Instance.new("AnimationController")
local Animator = Instance.new("Animator")
Animator.Parent, Controller.Parent, Model.Parent = Controller, Model, workspace
local function Load(Id)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = Id
	return Animator:LoadAnimation(Animation)
end
local function Case(Name, Id, Fade)
	local Track = Load(Id)
	local Start = os.clock()
	local function Say(What)
		local Listed = table.find(Animator:GetPlayingAnimationTracks(), Track) ~= nil
		print(`{Name}, {What}: listed {Listed}, IsPlaying {Track.IsPlaying}, has a length {Track.Length > 0}`)
	end
	Track.Stopped:Connect(function() Say("Stopped") end)
	Track.Ended:Connect(function() Say("Ended") end)
	Track.DidLoop:Connect(function() Say("DidLoop") end)
	Track.Changed:Connect(function(Property) Say("Changed " .. Property) end)
	Say("loaded")
	Track:Play(0)
	Track:Stop(Fade)
	Say("stopped")
	for _ = 1, 4 do
		task.wait()
	end
	Say("four frames later")
	while Track.Length == 0 and os.clock() - Start < 20 do
		task.wait()
	end
	Say("arrived or 20 s")
	task.wait(0.5)
	Say("0.5 s after")
end
Case("no fade", "http://www.roblox.com/asset/?id=507766666", 0)
Case("fade", "http://www.roblox.com/asset/?id=507766951", 0.1)

local function Clip(Loop, Length)
	local Sequence = Instance.new("KeyframeSequence")
	Sequence.Loop = Loop
	for _, Time in { 0, Length } do
		local Keyframe = Instance.new("Keyframe")
		Keyframe.Time = Time
		local Root, Arm = Instance.new("Pose"), Instance.new("Pose")
		Root.Name, Arm.Name, Arm.Parent, Root.Parent, Keyframe.Parent = "Root", "Arm", Root, Keyframe, Sequence
	end
	return Provider:RegisterKeyframeSequence(Sequence)
end
local Short = Load(Clip(false, 0.3))
while Short.Length == 0 do
	task.wait()
end
local Seen = {}
for _, Event in { "DidLoop", "Ended", "Stopped" } do
	Short[Event]:Connect(function() table.insert(Seen, Event) end)
end
Short.Changed:Connect(function(Property) table.insert(Seen, "Changed " .. Property) end)
Short:Play(0)
local Start = os.clock()
while not table.find(Seen, "Ended") and os.clock() - Start < 20 do
	task.wait()
end
print("a clip played to its end:", table.concat(Seen, ", "))

local Id = Clip(true, 5)
local P, Q = Load(Id), Load(Id)
local function Which(What)
	local Found = Animator:GetTrackByAnimationId(Id)
	print(What, if Found == P then "P" elseif Found == Q then "Q" else tostring(Found))
end
Which("neither played:")
Q:Play(0)
P:Play(0)
Which("Q played, then P:")
task.wait(0.1)
Q:Play(0)
Which("Q played again:")
task.wait(0.1)
Which("a moment later:")
Q:Stop(0)
task.wait(0.1)
Q:Play(0)
Which("Q stopped, gone and played:")
Model:Destroy()
