-- A track of a registered clip (KeyframeSequenceProvider, AnimationClipProvider) on a rig outside the DataModel: it loads nothing
-- until the rig comes in, and then as a track made at that moment does. One of a clip that is loaded has it at once, any other at
-- the next PreAnimation; and it plays the copy GetAnimationClipAsync gave out meanwhile, with its edits, a KeyframeSequence's too
-- members: Animator:LoadAnimation, AnimationTrack.Length, AnimationClipProvider:GetAnimationClipAsync, AnimationClipProvider:RegisterAnimationClip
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
local function Known(Id)
	local M, An = Rig(workspace)
	An:LoadAnimation(Of(Id))
	Frames(3)
	M:Destroy()
end
-- a rig taken into the DataModel by a handler of each frame event
for _, Kind in { "KeyframeSequence", "CurveAnimation" } do
	for _, Before in { "a new clip", "a loaded clip", "a copy given meanwhile", "a copy given before" } do
		for _, Place in { "Workspace", "ReplicatedStorage" } do
			for _, Event in { "PreAnimation", "PreSimulation", "Heartbeat" } do
				local M, An, Joint = Rig(nil)
				local Id = Clips:RegisterAnimationClip(if Kind == "CurveAnimation" then Curve(true, 2) else Sequence(true, 1))
				if Before == "a loaded clip" then Known(Id) elseif Before == "a copy given before" then Clips:GetAnimationClipAsync(Id) end
				local Track = An:LoadAnimation(Of(Id))
				Track:Play(0)
				local Now = Track.Length
				if Before == "a copy given meanwhile" then Clips:GetAnimationClipAsync(Id) end
				Frames(3)
				local Out, In, Here, Posed, Heard = Track.Length, nil, nil, nil, {}
				for _, Name in { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
					table.insert(Heard, Run[Name]:Connect(function()
						if not In then return end
						if not Here and Track.Length > 0 then Here = Name end
						if not Posed and Joint.Transform.X > 0 then Posed = Name end
					end))
				end
				table.insert(Heard, Run[Event]:Once(function()
					M.Parent = if Place == "Workspace" then workspace else game:GetService("ReplicatedStorage")
					In = Track.Length
				end))
				Frames(5)
				for _, Connection in Heard do Connection:Disconnect() end
				print(`{Kind}, {Before}, into {Place} at {Event} | made {Now}, out {Out}, in {In} | here by {Here}, posed by {Posed}`)
				M:Destroy()
			end
		end
	end
end
-- a rig under a WorldModel without a parent, which goes into the Workspace after 6 frames
for _, Kind in { "KeyframeSequence", "CurveAnimation" } do
	for _, Loaded in { false, true } do
		local World = Instance.new("WorldModel")
		local M, An, Joint = Rig(World)
		local Id = Clips:RegisterAnimationClip(if Kind == "CurveAnimation" then Curve(true, 2) else Sequence(true, 1))
		if Loaded then Known(Id) end
		local Track = An:LoadAnimation(Of(Id))
		Track:Play(0)
		local Now = Track.Length
		local function Reads() return `{Track.Length}, {if Track.TimePosition > 0 then "moved" else "still"}, {if Joint.Transform.X > 0 then "posed" else "at rest"}` end
		Frames(6)
		local Out = Reads()
		World.Parent = workspace
		local In = Track.Length
		Frames(6)
		print(`{Kind}, {if Loaded then "a loaded clip" else "a new clip"}, under a WorldModel | made {Now} | out {Out} | in {In}, then {Reads()}`)
		World:Destroy()
	end
end
-- the copy, edited to pose 3 instead of 1 or 2 and to last 5 s, before and after the rig is placed
for _, Kind in { "KeyframeSequence", "CurveAnimation" } do
	for _, Case in { "copy, edited, placed", "copy, placed, edited", "placed, copy, edited", "placed for 3 frames, copy, edited", "in ReplicatedStorage for 3 frames, copy, edited, placed", "loaded by another rig, copy, edited, placed", "copy, edited, another rig's track, placed" } do
		local M, An, Joint = Rig(nil)
		local Id = Clips:RegisterAnimationClip(if Kind == "CurveAnimation" then Curve(true, 2) else Sequence(true, 1))
		if string.find(Case, "loaded by") then Known(Id) end
		local Track = An:LoadAnimation(Of(Id))
		Track:Play(0)
		if string.find(Case, "^placed") then M.Parent = workspace elseif string.find(Case, "^in") then M.Parent = game:GetService("ReplicatedStorage") end
		if string.find(Case, "3 frames") then Frames(3) end
		local Copy = Clips:GetAnimationClipAsync(Id)
		if string.find(Case, "placed, edited$") then M.Parent = workspace end
		if Kind == "CurveAnimation" then
			local X = Copy.Base.Arm.Position:X()
			X:RemoveKeyAtIndex(1)
			X:RemoveKeyAtIndex(1)
			X:InsertKey(FloatCurveKey.new(0, 3, Enum.KeyInterpolationMode.Linear))
			X:InsertKey(FloatCurveKey.new(5, 3, Enum.KeyInterpolationMode.Linear))
		else
			for _, K in Copy:GetChildren() do K.Time, K.Base.Arm.CFrame = K.Time * 2.5, CFrame.new(3, 0, 0) end
		end
		if string.find(Case, "another rig's") then Known(Id) end
		M.Parent = workspace
		Frames(3)
		local One = `{Track.Length} at {P.num(math.floor(Joint.Transform.X))}`
		Track:Stop(0)
		Frames(2)
		local Second = An:LoadAnimation(Of(Id))
		Second:Play(0)
		Frames(3)
		print(`{Kind}, {Case} | {One} | a second track {Second.Length} at {P.num(math.floor(Joint.Transform.X))}`)
		M:Destroy()
	end
end
