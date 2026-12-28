-- When a track gets the clip of a registered id in an edit session, which fires no PreAnimation: what the first track of a new
-- KeyframeSequence and of a new CurveAnimation reads in the frame of its load and by the next Heartbeat, what a StepAnimations does before
-- and after the clip is there, what a second track reads, and what StepAnimations does to a rig in a WorldModel that has no parent, in
-- one that is in ReplicatedStorage, and in ReplicatedStorage itself. Runs unchanged in Studio (the command bar or a plugin, in an edit
-- session) and here in edit mode; registered_edit.txt is what Studio 0.751.0.7511587 returned, twice alike (2026-12-28).
local Run = game:GetService("RunService")
local Clips = game:GetService("AnimationClipProvider")
local Out = {}
-- (what is loaded stays loaded while Studio runs, and equal clips get one id: every run makes clips of its own)
local Mark, Made = tostring(DateTime.now().UnixTimestampMillis), 0
local function Say(...) table.insert(Out, table.concat({ ... }, " ")) end
local function Num(X) return string.format("%.3f", X) end
local function Sequence()
	Made += 1
	local S = Instance.new("KeyframeSequence")
	S.Name, S.Loop, S.Priority = Mark .. Made, true, Enum.AnimationPriority.Movement
	for I = 0, 1 do
		local K, Base, Arm = Instance.new("Keyframe"), Instance.new("Pose"), Instance.new("Pose")
		K.Time, Base.Name, Arm.Name, Arm.CFrame = I * 2, "Base", "Arm", CFrame.new(3, 0, 0)
		Arm.Parent, Base.Parent, K.Parent = Base, K, S
	end
	return S
end
local function Curve()
	Made += 1
	local C, Base, Arm, P = Instance.new("CurveAnimation"), Instance.new("Folder"), Instance.new("Folder"), Instance.new("Vector3Curve")
	C.Name, C.Loop, C.Priority, Base.Name, Arm.Name, P.Name = Mark .. Made, true, Enum.AnimationPriority.Movement, "Base", "Arm", "Position"
	for I = 0, 1 do P:X():InsertKey(FloatCurveKey.new(I * 2, 3, Enum.KeyInterpolationMode.Linear)) end
	P.Parent, Arm.Parent, Base.Parent = Arm, Base, C
	return C
end
local function Rig(Parent)
	local M, A, B, J = Instance.new("Model"), Instance.new("Part"), Instance.new("Part"), Instance.new("Motor6D")
	A.Name, B.Name, A.Anchored, J.Part0, J.Part1 = "Base", "Arm", true, A, B
	local C, An = Instance.new("AnimationController"), Instance.new("Animator")
	A.Parent, B.Parent, J.Parent, An.Parent, C.Parent = M, M, A, C, M
	M.Parent = Parent
	return M, An, J
end
local function Load(An, Id)
	local A = Instance.new("Animation")
	A.AnimationId = Id
	return An:LoadAnimation(A)
end
local function Reads(Name, T, J)
	Say(Name .. ":", "length", Num(T.Length), "looped", tostring(T.Looped), T.Priority.Name, "playing", tostring(T.IsPlaying), "time", Num(T.TimePosition), "weight", Num(T.WeightCurrent), "x", Num(J.Transform.X))
end
for _, Make in { Sequence, Curve } do
	local Kind = if Make == Sequence then "KeyframeSequence" else "CurveAnimation"
	local M, An, J = Rig(workspace)
	local Id = Clips:RegisterAnimationClip(Make())
	Run.Heartbeat:Wait()
	local T = Load(An, Id)
	T:Play(0)
	Reads(Kind .. ", loaded", T, J)
	An:StepAnimations(0.1)
	Reads(Kind .. ", stepped at once", T, J)
	Run.Heartbeat:Wait()
	Reads(Kind .. ", next Heartbeat", T, J)
	An:StepAnimations(0.1)
	Reads(Kind .. ", stepped", T, J)
	T:Stop(0)
	An:StepAnimations(0.1)
	local Second = Load(An, Id)
	Second:Play(0)
	Reads(Kind .. ", a second track", Second, J)
	An:StepAnimations(0.1)
	Reads(Kind .. ", the second stepped", Second, J)
	local World = Instance.new("WorldModel")
	M.Parent = World
	An:StepAnimations(0.1)
	Reads(Kind .. ", in a WorldModel without a parent", Second, J)
	World.Parent = game:GetService("ReplicatedStorage")
	An:StepAnimations(0.1)
	Reads(Kind .. ", that WorldModel in ReplicatedStorage", Second, J)
	M.Parent = game:GetService("ReplicatedStorage")
	An:StepAnimations(0.1)
	Reads(Kind .. ", the rig in ReplicatedStorage", Second, J)
	M.Parent = workspace
	An:StepAnimations(0.1)
	Reads(Kind .. ", back in the Workspace", Second, J)
	World:Destroy()
	M:Destroy()
end
return table.concat(Out, "\n")
