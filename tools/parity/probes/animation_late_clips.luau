-- Clips that come late, what animation_registered_arrival.luau and animation_registered_unplaced.luau leave open: an asset on its way
-- whose track has a TimePosition past the clip's end or before its start (one DidLoop as it is taken in); an asset, and a track that
-- plays, of a rig in a WorldModel that has no parent; a rig taken out between the load and the clip's arrival; and an Animator destroyed
-- in the frame of its track's load.
-- parity: physics=on
-- members: AnimationTrack.Length, AnimationTrack.TimePosition, AnimationTrack.DidLoop, AnimationTrack.Stopped, AnimationTrack.IsPlaying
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
local function Watch(Track)
	local Log = {}
	for _, Event in { "DidLoop", "Stopped", "Ended" } do
		Track[Event]:Connect(function() table.insert(Log, Event) end)
	end
	return Log
end
local function Until(Done)
	local Start = os.clock()
	while not Done() and os.clock() - Start < 15 do task.wait() end
end
-- assets on their way, each asked for first here: all tracks of the two are loaded and set in one frame
local Cases = {}
for _, Id in { 507766666, 507766951 } do
	for _, Case in { { "looped, 50 s", true, 50 }, { "once, 50 s", false, 50 }, { "looped, -1 s", true, -1 }, { "once, -1 s", false, -1 }, { "looped, 1 s", true, 1 } } do
		local M, An = Rig(workspace)
		local Track = An:LoadAnimation(Asset(Id))
		local Log = Watch(Track)
		Track.Looped = Case[2]
		Track:Play(0)
		Track.TimePosition = Case[3]
		table.insert(Cases, { Name = `{Id} {Case[1]}`, Track = Track, Log = Log, M = M, Waits = Track.Length == 0, Reads = Track.TimePosition })
	end
end
Until(function()
	for _, Case in Cases do if Case.Track.Length == 0 then return false end end
	return true
end)
task.wait(0.2)
for _, Case in Cases do
	local Track = Case.Track
	print(`asset {Case.Name} | waits {Case.Waits}, reads {Case.Reads} | here {Track.Length > 0}, inside {Track.TimePosition >= 0 and Track.TimePosition <= Track.Length}, plays {Track.IsPlaying} | {table.concat(Case.Log, " ")}`)
	Case.M:Destroy()
end
-- a rig in a WorldModel that has no parent: a track that plays, then one of the asset that is here by now, then one of a new clip
local function Moves(Track)
	local Time = Track.TimePosition
	Frames(5)
	return Track.TimePosition ~= Time
end
for _, Kind in { "WorldModel", "Folder" } do
	local World = Instance.new(Kind)
	World.Parent = workspace
	local M, An, J = Rig(World)
	local Track = An:LoadAnimation(Of(Sequences:RegisterKeyframeSequence(Sequence(true))))
	Track:Play(0)
	Frames(4)
	local Inside = Moves(Track)
	World.Parent = nil
	local Out = Moves(Track)
	print(`{Kind} taken out while a track plays | moves {Inside}, out {Out}, plays {Track.IsPlaying}, weight {Track.WeightCurrent}, listed {#An:GetPlayingAnimationTracks()}`)
	World.Parent = workspace
	print(`{Kind} back | moves {Moves(Track)}, plays {Track.IsPlaying}`)
	Track:Stop(0)
	World.Parent = nil
	local Late, New = An:LoadAnimation(Asset(507766666)), An:LoadAnimation(Of(Sequences:RegisterKeyframeSequence(Sequence(true))))
	Late:Play(0)
	New:Play(0)
	task.wait(1)
	print(`{Kind} without a parent | asset here {Late.Length > 0}, moves {Late.TimePosition > 0} | new clip here {New.Length > 0}, moves {New.TimePosition > 0}`)
	World.Parent = workspace
	Until(function() return Late.Length > 0 end)
	Frames(3)
	print(`{Kind} given one | asset here {Late.Length > 0}, moves {Late.TimePosition > 0} | new clip here {New.Length > 0}, moves {New.TimePosition > 0}`)
	World:Destroy()
end
-- a rig taken out in the frame of the load, before the clip comes; with a copy given out and written to while it is out
for _, Make in { Sequence, Curve } do
	for _, Edit in { false, true } do
		local M, An = Rig(workspace)
		local Id = Clips:RegisterAnimationClip(Make(true, 1))
		local Track = An:LoadAnimation(Of(Id))
		Track:Play(0)
		M.Parent = nil
		Frames(5)
		local Out = Track.Length
		if Edit then
			local Copy = Clips:GetAnimationClipAsync(Id)
			if Copy:IsA("CurveAnimation") then
				Copy.Base.Arm.Position:X():InsertKey(FloatCurveKey.new(3, 5, Enum.KeyInterpolationMode.Linear))
			else
				local Last = Instance.new("Keyframe")
				Last.Time, Last.Parent = 3, Copy
			end
		end
		Frames(2)
		local Edited = Track.Length
		M.Parent = workspace
		local Now = Track.Length
		Frames(1)
		print(`{if Make == Curve then "CurveAnimation" else "KeyframeSequence"} out in the frame of the load{if Edit then ", copy written to" else ""} | out {Out}, {Edited} | back {Now} | a frame on {Track.Length}`)
		M:Destroy()
	end
end
-- a copy given out and written to while its track waits
do
	local M, An = Rig(workspace)
	local Id = Clips:RegisterAnimationClip(Curve(true, 1))
	local Track = An:LoadAnimation(Of(Id))
	local Copy = Clips:GetAnimationClipAsync(Id)
	local Given = Track.Length
	Copy.Base.Arm.Position:X():InsertKey(FloatCurveKey.new(3, 5, Enum.KeyInterpolationMode.Linear))
	print(`a waiting track's copy written to | given {Given} | written {Track.Length} {Track.Looped} {Track.Priority.Name}`)
	Frames(1)
	print(`a frame on | {Track.Length} {Track.Looped} {Track.Priority.Name}`)
	M:Destroy()
end
-- an Animator destroyed in the frame of its track's load
for _, Way in { "Animator", "Model" } do
	local M, An = Rig(workspace)
	local Track = An:LoadAnimation(Of(Sequences:RegisterKeyframeSequence(Sequence(true))))
	local Log = Watch(Track)
	Track:Play(0)
	if Way == "Animator" then An:Destroy() else M:Destroy() end
	local Now = Track.Length
	task.wait(0.3)
	print(`{Way} destroyed in the frame of the load | {Now} | here {Track.Length > 0}, plays {Track.IsPlaying}, time {Track.TimePosition}, weight {Track.WeightCurrent}, listed {#An:GetPlayingAnimationTracks()} | {table.concat(Log, " ")}`)
	M:Destroy()
end
