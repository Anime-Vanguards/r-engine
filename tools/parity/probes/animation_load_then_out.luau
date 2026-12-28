-- An animation asked for by a rig in the DataModel that is taken out before it is there: whether it comes all the same. The two assets are
-- asked for first here. (animation_late_clips.luau has the registered clips read some frames later.)
-- parity: physics=on
-- members: Animator:LoadAnimation, AnimationTrack.Length, AnimationTrack.TimePosition
local Run = game:GetService("RunService")
local Sequences, Clips = game:GetService("KeyframeSequenceProvider"), game:GetService("AnimationClipProvider")
local function Frames(N) for _ = 1, N do Run.Heartbeat:Wait() end end
-- (what is loaded stays loaded while Studio runs, and equal clips get one id: every run makes clips of its own)
local Made, Mark = 0, `{DateTime.now().UnixTimestampMillis}`
local function Sequence(Loop, Seconds)
	Made += 1
	local S = Instance.new("KeyframeSequence")
	S.Name, S.Loop, S.Priority = `{Mark}-{Made}`, Loop, Enum.AnimationPriority.Movement
	for I = 0, 2 do
		local K, Base, Arm = Instance.new("Keyframe"), Instance.new("Pose"), Instance.new("Pose")
		K.Time, K.Name = I * (Seconds or 1 + Made / 64), "K" .. I
		Base.Name, Arm.Name, Arm.CFrame = "Base", "Arm", CFrame.new(1, 0, 0) * CFrame.Angles(0, 0.4 * I, 0)
		Arm.Parent, Base.Parent, K.Parent = Base, K, S
	end
	return S
end
local function Curve(Loop, Seconds)
	Made += 1
	local C, Base, Arm, P = Instance.new("CurveAnimation"), Instance.new("Folder"), Instance.new("Folder"), Instance.new("Vector3Curve")
	C.Name, C.Loop, C.Priority, Base.Name, Arm.Name, P.Name = `{Mark}-{Made}`, Loop ~= false, Enum.AnimationPriority.Movement, "Base", "Arm", "Position"
	P:X():InsertKey(FloatCurveKey.new(0, 1, Enum.KeyInterpolationMode.Linear))
	P:X():InsertKey(FloatCurveKey.new(Seconds or 2 + Made / 64, 2, Enum.KeyInterpolationMode.Linear))
	local Marks = Instance.new("MarkerCurve")
	Marks.Name, Marks.Parent = "Mark", C
	for Time = 0, 2 do Marks:InsertMarkerAtTime(Time, tostring(Time)) end
	P.Parent, Arm.Parent, Base.Parent = Arm, Base, C
	return C
end
local function Of(Id)
	local A = Instance.new("Animation")
	A.AnimationId = Id
	return A
end
local function Rig(Parent)
	local M, A, B, J = Instance.new("Model"), Instance.new("Part"), Instance.new("Part"), Instance.new("Motor6D")
	A.Name, B.Name, A.Anchored, J.Name, J.Part0, J.Part1, A.CFrame = "Base", "Arm", true, "Arm", A, B, CFrame.new(0, 400, 0)
	local C, An = Instance.new("AnimationController"), Instance.new("Animator")
	A.Parent, B.Parent, J.Parent, An.Parent, C.Parent = M, M, A, C, M
	M.Parent = Parent
	return M, An, J
end
local function Asset(Id) return Of("http://www.roblox.com/asset/?id=" .. Id) end
local function Until(Done)
	local Start = os.clock()
	while not Done() and os.clock() - Start < 25 do task.wait() end
end
local function Cycle(Track, N)
	local Read = {}
	for _ = 1, N do
		Run.Heartbeat:Wait()
		table.insert(Read, tostring(Track.Length))
	end
	return table.concat(Read, " ")
end
-- an asset: taken out in the frame of the load, or two frames later, back after a while
local Cases = {}
for At, Id in { 507766666, 507766951 } do
	local M, An = Rig(workspace)
	local Stays, Stay = Rig(workspace)
	local Track, Beside = An:LoadAnimation(Asset(Id)), Stay:LoadAnimation(Asset(Id))
	Track:Play(0)
	table.insert(Cases, { At = At, M = M, Track = Track, Beside = Beside, Stays = Stays })
	if At == 1 then M.Parent = nil end
end
Frames(2)
Cases[2].Waits = Cases[2].Track.Length == 0
Cases[2].M.Parent = nil
Until(function() return Cases[1].Beside.Length > 0 and Cases[2].Beside.Length > 0 end)
task.wait(1)
for _, Case in Cases do
	local Out, Time = Case.Track.Length > 0, Case.Track.TimePosition
	Case.M.Parent = workspace
	local Now = Case.Track.Length > 0
	Frames(3)
	print(`asset, out {if Case.At == 1 then "in the frame of the load" else `two frames later (waited {Case.Waits})`} | here for a rig that stays {Case.Beside.Length > 0} | here outside {Out}, time {Time} | back {Now} | 3 frames on {Case.Track.Length > 0}, moves {Case.Track.TimePosition > 0}, plays {Case.Track.IsPlaying}`)
	Case.M:Destroy()
	Case.Stays:Destroy()
end
-- a new clip: the frame it comes in, for a rig that stays, one taken out at once, one brought in and taken out in the frame
for _, Make in { Sequence, Curve } do
	local Kind = if Make == Curve then "CurveAnimation" else "KeyframeSequence"
	for _, Way in { "stays", "taken out at once", "taken in and out", "taken out, in and out" } do
		local M, An = Rig(if Way == "taken in and out" then nil else workspace)
		local Track = An:LoadAnimation(Of(Clips:RegisterAnimationClip(Make(true, 1))))
		Track:Play(0)
		if Way == "taken in and out" then M.Parent = workspace end
		if Way ~= "stays" then M.Parent = nil end
		if Way == "taken out, in and out" then
			M.Parent = workspace
			M.Parent = nil
		end
		local Now = Track.Length
		print(`{Kind}, {Way} | {Now} | by Heartbeat {Cycle(Track, 3)} | time {if Way == "stays" then "runs" else tostring(Track.TimePosition)}`)
		M:Destroy()
	end
end
