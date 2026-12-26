-- When a track gets the clip of a registered id (KeyframeSequenceProvider, AnimationClipProvider): the first tracks of a clip
-- read Length 0, not Looped and Priority Action until the next frame's PreAnimation; one of a clip a track, GetAnimationClipAsync
-- or PreloadAsync has loaded has it at once. Played backwards before its clip is there, a track starts from 0: one that is not
-- looped ends as the clip comes, a looped one goes round. Elsewhere in the DataModel it comes too, outside it never
-- (animation_registered_unplaced: as the rig comes in). A new clip loaded and played in a PreAnimation handler poses the rig a frame
-- later than a loaded one. On a rig whose joints are all off the track stays where a script put it; the first step with one on takes it
-- into the clip. Destroy disconnects a track's connections, its markers' too; it plays on, and one connected afterwards hears it
-- members: Animator:LoadAnimation, AnimationTrack.Length, AnimationTrack.Looped, AnimationTrack.Priority, AnimationTrack:Play, AnimationTrack.Stopped, AnimationTrack.DidLoop, AnimationTrack.TimePosition, AnimationTrack:Stop, AnimationTrack:AdjustSpeed, AnimationTrack:AdjustWeight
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
local function Reads(Track) return `{Track.Length} {Track.Looped} {Track.Priority.Name}` end
-- what a new track reads at once and a frame on, after what loaded its clip before
local Before = {
	{ "first", function() end },
	{ "registered 3 frames ago", function() Frames(3) end },
	{ "after a track", function(_, Id, An) An:LoadAnimation(Of(Id)) Frames(2) end },
	{ "after another rig's track", function(_, Id) local M, An = Rig(workspace) An:LoadAnimation(Of(Id)) Frames(2) M:Destroy() end },
	{ "beside a track", function(_, Id, An) An:LoadAnimation(Of(Id)) end },
	{ "after GetKeyframeSequenceAsync", function(_, Id) Sequences:GetKeyframeSequenceAsync(Id) Frames(1) end, true },
	{ "after GetAnimationClipAsync", function(_, Id) Clips:GetAnimationClipAsync(Id) end },
	{ "after PreloadAsync", function(_, Id) game:GetService("ContentProvider"):PreloadAsync({ Of(Id) }) end },
}
Frames(2)
for _, Kind in { "KeyframeSequence", "CurveAnimation" } do
	for _, Case in Before do
		if Kind == "CurveAnimation" and Case[3] then continue end
		local M, An = Rig(workspace)
		local Clip = if Kind == "CurveAnimation" then Curve() else Sequence(true)
		local Id = Clips:RegisterAnimationClip(Clip)
		Case[2](Clip, Id, An)
		local Track = An:LoadAnimation(Of(Id))
		local Now = Reads(Track)
		Frames(1)
		print(`{Kind} {Case[1]} | {Now} | {Reads(Track)}`)
		M:Destroy()
	end
end
-- what a script writes before the clip is there stays
do
	local M, An = Rig(workspace)
	local Track = An:LoadAnimation(Of(Sequences:RegisterKeyframeSequence(Sequence(true))))
	Track.Looped, Track.Priority = false, Enum.AnimationPriority.Idle
	print("written", Reads(Track), pcall(Track.GetTimeOfKeyframe, Track, "K1"))
	Frames(1)
	print("written, a frame on", Reads(Track), pcall(Track.GetTimeOfKeyframe, Track, "K1"))
	M:Destroy()
end
-- where the rig is
for _, Where in { "nil", "ReplicatedStorage" } do
	local M, An = Rig(if Where == "nil" then nil else game:GetService("ReplicatedStorage"))
	local Track = An:LoadAnimation(Of(Sequences:RegisterKeyframeSequence(Sequence(true))))
	local Now = Reads(Track)
	Frames(4)
	print(`in {Where} | {Now} | {Reads(Track)}`)
	M:Destroy()
end
-- loaded and played in a handler of each frame event, connected before or after the one that looks: the events that find no clip
-- after the load, the first that finds it, and the first that finds its pose, in the frame of the load or in the next
local Events = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" }
for _, Known in { false, true } do
	for _, Event in Events do
		-- (a frame ends with Heartbeat; one loaded there counts from the next PreAnimation)
		local Turn = if Event == "Heartbeat" then "PreAnimation" else "Heartbeat"
		for _, First in { true, false } do
			local M, An, Joint = Rig(workspace)
			local Id, Track, Frame, Without, Here, Posed, Heard = Sequences:RegisterKeyframeSequence(Sequence(true)), nil, 0, {}, nil, nil, {}
			if Known then An:LoadAnimation(Of(Id)) Frames(3) end
			local function Load()
				if not Track then
					Track, Frame = An:LoadAnimation(Of(Id)), 0
					Track:Play(0)
				end
			end
			if First then table.insert(Heard, Run[Event]:Connect(Load)) end
			for _, Name in Events do
				table.insert(Heard, Run[Name]:Connect(function()
					if not Track then return end
					if not Here and Track.Length > 0 then Here = Name end
					if not Here and not table.find(Without, Name) then table.insert(Without, Name) end
					if not Posed and Joint.Transform.X > 0 then Posed = `{Name}, {if Frame == 0 and Event ~= "Heartbeat" then "that frame" else `{Frame} on`}` end
					if Name == Turn then Frame += 1 end
				end))
			end
			if not First then table.insert(Heard, Run[Event]:Connect(Load)) end
			Frames(6)
			for _, Connection in Heard do Connection:Disconnect() end
			print(`{if Known then "known" else "new"}, loaded at {Event}, connected {if First then "before" else "after"} | without: {if #Without == 0 then "none" else table.concat(Without, " ")} | here: {Here} | posed: {Posed}`)
			M:Destroy()
		end
	end
end
-- what a script calls and writes before the clip is there, and on a track that has it
local CALLS = {
	{ "Stop", function(T) T:Play(0) T:Stop(0) end },
	{ "Stop, never played", function(T) T:Stop(0) end },
	{ "Stop with a fade", function(T) T:Play(0) T:Stop(5) end },
	{ "Destroy", function(T) T:Play(0) T:Destroy() end },
	{ "AdjustSpeed 0", function(T) T:Play(0) T:AdjustSpeed(0) end },
	{ "AdjustSpeed 2", function(T) T:Play(0) T:AdjustSpeed(2) end },
	{ "AdjustSpeed -1", function(T) T:Play(0) T:AdjustSpeed(-1) end },
	{ "AdjustWeight 0.5", function(T) T:Play(0) T:AdjustWeight(0.5, 0) end },
	{ "Play twice", function(T) T:Play(0) T:Play(0, 1, 0) end },
	{ "TimePosition 1.5", function(T) T:Play(0, 1, 0) T.TimePosition = 1.5 end },
	{ "TimePosition 1.5, not played", function(T) T.TimePosition = 1.5 end },
	{ "TimePosition 5", function(T) T:Play(0, 1, 0) T.TimePosition = 5 end },
	{ "TimePosition 5, at speed 1", function(T) T:Play(0) T.TimePosition = 5 end },
	{ "TimePosition 5, at speed -1", function(T) T:Play(0, 1, -1) T.TimePosition = 5 end },
	{ "TimePosition 2", function(T) T:Play(0, 1, 0) T.TimePosition = 2 end },
	{ "TimePosition 4", function(T) T:Play(0, 1, 0) T.TimePosition = 4 end },
	{ "TimePosition -0.5", function(T) T:Play(0, 1, 0) T.TimePosition = -0.5 end },
	{ "TimePosition -0.5, at speed -1", function(T) T:Play(0, 1, -1) T.TimePosition = -0.5 end },
}
for _, Kind in { "KeyframeSequence", "CurveAnimation" } do
	for _, Loop in { true, false } do
		for _, Known in { false, true } do
			for _, Call in CALLS do
				local M, An, Joint = Rig(workspace)
				local Id = if Kind == "CurveAnimation" then Clips:RegisterAnimationClip(Curve(Loop, 2)) else Sequences:RegisterKeyframeSequence(Sequence(Loop, 1))
				if Known then An:LoadAnimation(Of(Id)) Frames(2) end
				local Track, Log = An:LoadAnimation(Of(Id)), {}
				for _, Name in { "Stopped", "Ended", "DidLoop" } do Track[Name]:Connect(function() table.insert(Log, Name) end) end
				Track.KeyframeReached:Connect(function(Name) table.insert(Log, Name) end)
				Track:GetMarkerReachedSignal("Mark"):Connect(function(Value) table.insert(Log, `mark {Value}`) end)
				Call[2](Track)
				local Now = `{P.num(Track.TimePosition)} {Track.IsPlaying}`
				Frames(8)
				local At = Track.TimePosition
				At = if At == 0 then "0" elseif At == 2 then "Length" elseif math.abs(At - 1.5) < 1e-4 then "1.5" elseif At > 1.5 then "late" elseif At == 1 then "1" elseif At > 1 then "past 1" elseif At > 0.5 then "before 1" else "early"
				print(`{Kind} {if Loop then "looped" else "once"}, {if Known then "there" else "to come"}, {Call[1]} | {Now} | at {At}, playing {Track.IsPlaying}, speed {Track.Speed}, target {Track.WeightTarget}, {if Joint.Transform.X > 0 then "posed" else "at rest"} | {table.concat(Log, " ")}`)
				M:Destroy()
			end
		end
	end
end
-- a rig whose only joint is off as the clip comes, and on 6 frames later
for _, Kind in { "KeyframeSequence", "CurveAnimation" } do
	for _, Loop in { true, false } do
		for _, Known in { false, true } do
			for _, Time in { 5, 1.5 } do
				local M, An, Joint = Rig(workspace)
				local Id = if Kind == "CurveAnimation" then Clips:RegisterAnimationClip(Curve(Loop, 2)) else Sequences:RegisterKeyframeSequence(Sequence(Loop, 1))
				if Known then An:LoadAnimation(Of(Id)) Frames(2) end
				Joint.Enabled = false
				local Track, Log = An:LoadAnimation(Of(Id)), {}
				for _, Name in { "Stopped", "Ended", "DidLoop" } do Track[Name]:Connect(function() table.insert(Log, Name) end) end
				Track.KeyframeReached:Connect(function(Name) table.insert(Log, Name) end)
				Track:GetMarkerReachedSignal("Mark"):Connect(function(Value) table.insert(Log, `mark {Value}`) end)
				Track:Play(0, 1, 0)
				Track.TimePosition = Time
				Frames(6)
				local Off = `{P.num(Track.TimePosition)} {Track.IsPlaying} {Track.WeightCurrent}`
				table.insert(Log, "on")
				Joint.Enabled = true
				Frames(6)
				print(`{Kind} {if Loop then "looped" else "once"}, {if Known then "there" else "to come"}, the joint off, TimePosition {Time} | off: {Off} | on: {P.num(Track.TimePosition)} {Track.IsPlaying} | {table.concat(Log, " ")}`)
				M:Destroy()
			end
		end
	end
end
-- a destroyed track's connections, and ones made after
for _, Kind in { "KeyframeSequence", "CurveAnimation" } do
	for _, Known in { false, true } do
		local M, An = Rig(workspace)
		local Id = if Kind == "CurveAnimation" then Clips:RegisterAnimationClip(Curve(true, 2)) else Sequences:RegisterKeyframeSequence(Sequence(true, 1))
		if Known then An:LoadAnimation(Of(Id)) Frames(2) end
		local Track, Log = An:LoadAnimation(Of(Id)), {}
		local function Hear(When)
			return Track.DidLoop:Connect(function() table.insert(Log, `DidLoop {When}`) end), Track:GetMarkerReachedSignal("Mark"):Connect(function(Value) table.insert(Log, `mark {Value} {When}`) end)
		end
		local Loops, Marks = Hear("before")
		Track:Play(0)
		Track:Destroy()
		local Cut = `{Loops.Connected} {Marks.Connected}`
		Frames(3)
		local LateLoops, LateMarks = Hear("after")
		Track.TimePosition = 1.98
		Frames(8)
		print(`{Kind}, {if Known then "there" else "to come"}, destroyed | connected: {Cut}, after: {LateLoops.Connected} {LateMarks.Connected} | playing {Track.IsPlaying} | {table.concat(Log, " ")}`)
		M:Destroy()
	end
end
-- played before the clip is there, and after
for _, Loop in { false, true } do
	for _, Known in { false, true } do
		for _, Speed in { -1, 1 } do
			local M, An = Rig(workspace)
			local Id = Sequences:RegisterKeyframeSequence(Sequence(Loop))
			if Known then An:LoadAnimation(Of(Id)) Frames(2) end
			local Track, Log = An:LoadAnimation(Of(Id)), {}
			Track.Stopped:Connect(function() table.insert(Log, "Stopped") end)
			Track.DidLoop:Connect(function() table.insert(Log, "DidLoop") end)
			Track.KeyframeReached:Connect(function(Name) table.insert(Log, Name) end)
			Track:Play(0, 1, Speed)
			local Length = Track.Length
			local At = if Track.TimePosition == 0 then "0" elseif Track.TimePosition == Length then "Length" else "between"
			Frames(5)
			local Later = if Track.TimePosition > Track.Length / 2 then "late" else "early"
			print(`{if Loop then "looped" else "once"} at speed {Speed}, clip {if Length > 0 then "there" else "to come"} | from {At} | {if Track.IsPlaying then "playing " .. Later else "stopped"} | {table.concat(Log, " ")}`)
			M:Destroy()
		end
	end
end
