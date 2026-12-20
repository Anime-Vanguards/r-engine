-- The edges of playing a KeyframeSequence that Roblox's reference gives no rule for. It says that the key with the highest Time sets the
-- length (Keyframe.Time), that GetTimeOfKeyframe returns "the earliest one" of a name, that a Pose of Weight 0 moves nothing, and that
-- an AnimationConstraint's Transform "works identically to" a Motor6D's. Written from those pages and from what the other studio_anim
-- probes recorded: evenly keyed sequences are packed (turns are mixed in a straight line and cut to steps, keys get even times), others
-- mix a turn's axis times its angle, so a joint read between two far turns tells which one happened. What each block decides:
--   ladder: how uneven a gap may be before a sequence isn't packed: one odd gap at the start, in the middle and at the end, longer and
--     shorter, at three spacings and with 21 keys (against the first gap, the mean one, or in seconds?); alternate: gaps that take turns;
--     drift: gaps that grow a little from one to the next
--   keys: one key, keys at one time, keys before 0, keys out of order, each with only Linear poses and beside an eased joint: Length, the
--     pose at several times, GetTimeOfKeyframe, and which names and markers fire, forwards and backwards
--   beside: what a NumberPose or another joint's Pose does to it: its Weight, its easing, missing from some Keyframes
--   first: what a joint reads before its first key and after its last, alone and over a track of lower priority
--   constraint: the same poses on an AnimationConstraint and a Motor6D, packed, not packed and at half weight
--   later: a copy of a registered clip asked for after a track has loaded it, and then edited
-- (every third input of ladder, alternate, drift and constraint, by its number, was set aside before the recording: a rule has to give
-- those too)
-- members: Keyframe.Time, AnimationTrack.Length, AnimationTrack:GetTimeOfKeyframe
-- members: AnimationTrack:GetMarkerReachedSignal
local KeyframeSequenceProvider = game:GetService("KeyframeSequenceProvider")
local AnimationClipProvider = game:GetService("AnimationClipProvider")
local RunService = game:GetService("RunService")
-- one guard per step: what the engine lacks prints an error on its own line and the rest still runs
local function Step(Label, Function)
	local Ok, Message = pcall(Function)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end
-- a joint's place on X, then its turn
local function Pose(Value)
	return P.nums(Value.X, select(4, Value:GetComponents()))
end
local Rng = P.rng(20261223)
local function Any(Most)
	local X, Y, Z = Rng.real(-Most, Most), Rng.real(-Most, Most), Rng.real(-Most, Most)
	return CFrame.Angles(X, Y, Z)
end
-- 21 places and far turns, the same for every clip below: key number N is at X 10 N
local Poses = {}
for Index = 1, 21 do
	Poses[Index] = CFrame.new(10 * Index, 0, 0) * Any(3)
end
local Linear, CubicV2 = Enum.PoseEasingStyle.Linear, Enum.PoseEasingStyle.CubicV2

local Made = 0
-- an Animator whose anchored Base holds one part per name, each by a Motor6D, or an AnimationConstraint where Kinds says so
local function Rig(Names, Kinds)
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
	Root.CFrame = CFrame.new(Made % 100 * 8, 60 + Made // 100 * 10, 0)
	Root.Parent = Model
	local Joints = {}
	for _, Name in Names do
		local Part = Instance.new("Part")
		Part.Name = Name
		Part.CanCollide = false
		Part.CFrame = Root.CFrame
		Part.Parent = Model
		local Joint
		if Kinds and Kinds[Name] then
			local Upper, Lower = Instance.new("Attachment"), Instance.new("Attachment")
			Upper.Name = Name .. "Upper"
			Upper.Parent = Root
			Lower.Parent = Part
			Joint = Instance.new("AnimationConstraint")
			Joint.Attachment0 = Upper
			Joint.Attachment1 = Lower
		else
			Joint = Instance.new("Motor6D")
			Joint.Part0 = Root
			Joint.Part1 = Part
		end
		Joint.Name = Name
		Joint.Transform = CFrame.new(-1, 0, 0)
		Joint.Parent = Root
		Joints[Name] = Joint
	end
	Model.Parent = workspace
	return { Model = Model, Animator = Animator, Joints = Joints }
end
-- a sequence of {Time, Poses = {Name = CFrame or {CFrame, Style, Direction, Weight}}, Name, Marker, Faces, FaceFolder, FaceParent, Base}
local function Sequence(Keys, Order)
	local Clip = Instance.new("KeyframeSequence")
	Clip.Loop = false
	for _, Key in Keys do
		local Keyframe, Base = Instance.new("Keyframe"), Instance.new("Pose")
		Keyframe.Time = Key[1]
		if Key.Name then
			Keyframe.Name = Key.Name
		end
		Base.Name = "Base"
		Base.Weight = 0
		if Key.Base then
			Base.EasingStyle = Key.Base
		end
		for _, Name in Order do
			local Spec = Key.Poses[Name]
			if Spec then
				if typeof(Spec) == "CFrame" then
					Spec = { Spec }
				end
				local Made = Instance.new("Pose")
				Made.Name = Name
				Made.CFrame = Spec[1]
				Made.EasingStyle = Spec[2] or Linear
				Made.EasingDirection = Spec[3] or Enum.PoseEasingDirection.In
				Made.Weight = Spec[4] or 1
				Base:AddSubPose(Made)
			end
		end
		if Key.Faces then
			local Folder = Instance.new("Folder")
			Folder.Name = Key.FaceFolder or "FaceControls"
			for _, Spec in Key.Faces do
				local Number = Instance.new("NumberPose")
				Number.Name = Spec[1]
				Number.Value = Spec[2]
				Number.EasingStyle = Spec[3] or Linear
				Number.EasingDirection = Spec[4] or Enum.PoseEasingDirection.In
				Number.Weight = Spec[5] or 1
				Number.Parent = Folder
			end
			if Key.FaceParent == "Keyframe" then
				Folder.Parent = Keyframe
			else
				local Head = Instance.new("Pose")
				Head.Name = "Head"
				Folder.Parent = Head
				Base:AddSubPose(Head)
			end
		end
		Keyframe:AddPose(Base)
		if Key.Marker then
			local Marker = Instance.new("KeyframeMarker")
			Marker.Name = "M"
			Marker.Value = Key.Marker
			Keyframe:AddMarker(Marker)
		end
		Keyframe.Parent = Clip
	end
	return Clip
end
local function AnimationOf(Clip)
	local Animation = Instance.new("Animation")
	Animation.AnimationId = KeyframeSequenceProvider:RegisterKeyframeSequence(Clip)
	return Animation
end
local function Settle()
	for _ = 1, 4 do
		RunService.Heartbeat:Wait()
	end
	task.wait(0.05)
end
-- plays each case's clip on a rig of its own, 40 at a time and stopped, and gives its track and rig to Read at each time; the lines Read
-- returns print case by case. A case is {Label, Clip, Names, Under = a clip of lower priority, Kinds, Weight, Face}
local function Batch(Cases, Times, Read)
	for From = 1, #Cases, 40 do
		local Set = {}
		for Index = From, math.min(#Cases, From + 39) do
			local Case = Cases[Index]
			local Entry = { Case = Case, Lines = {} }
			table.insert(Set, Entry)
			local Ok, Message = pcall(function()
				Entry.Body = Rig(Case.Names, Case.Kinds)
				if Case.Face then
					Entry.Face = Instance.new("FaceControls")
					Entry.Face.Parent = Entry.Body.Joints.Head.Part1
				end
				if Case.Under then
					Entry.Under = Entry.Body.Animator:LoadAnimation(AnimationOf(Case.Under))
					Entry.Under.Priority = Enum.AnimationPriority.Core
				end
				Entry.Track = Entry.Body.Animator:LoadAnimation(AnimationOf(Case.Clip))
				Entry.Track.Priority = Enum.AnimationPriority.Action
			end)
			if not Ok then
				table.insert(Entry.Lines, Case.Label .. " error " .. P.err(Message))
				Entry.Track = nil
			end
		end
		local Start = os.clock()
		while os.clock() - Start < 1 do
			local Waiting = false
			for _, Entry in Set do
				Waiting = Waiting or (Entry.Track ~= nil and Entry.Track.Length == 0)
			end
			if not Waiting then
				break
			end
			task.wait()
		end
		for _, Entry in Set do
			if Entry.Under then
				Entry.Under:Play(0, 1, 0)
			end
			if Entry.Track then
				Entry.Track:Play(0, Entry.Case.Weight or 1, 0)
			end
		end
		Settle()
		Settle()
		for _, Time in Times do
			for _, Entry in Set do
				if Entry.Track then
					Entry.Track.TimePosition = if type(Time) == "function" then Time(Entry.Case) else Time
				end
			end
			Settle()
			for _, Entry in Set do
				if Entry.Track then
					local Ok, Text = pcall(Read, Entry, Time)
					table.insert(Entry.Lines, if Ok then Text else Entry.Case.Label .. " error " .. P.err(Text))
				end
			end
		end
		for _, Entry in Set do
			for _, Text in Entry.Lines do
				for _, Line in string.split(Text, "\n") do
					print(Line)
				end
			end
			if Entry.Track then
				Entry.Track:Stop(0)
			end
			if Entry.Under then
				Entry.Under:Stop(0)
			end
			if Entry.Body then
				Entry.Body.Model:Destroy()
			end
		end
	end
end

Step("ladder", function()
	local Cases = {}
	-- keys at the sums of the gaps; read a third of the way along a gap that is never the odd one (the fourth)
	local function Add(Label, Gaps)
		local Keys, At = { { 0, Poses = { Arm = Poses[1] } } }, 0
		for Index, Gap in Gaps do
			At += Gap
			Keys[Index + 1] = { At, Poses = { Arm = Poses[Index + 1] } }
		end
		local From, To = Keys[4][1], Keys[5][1]
		table.insert(Cases, {
			Label = string.format("%s #%d", Label, #Cases + 1),
			Clip = Sequence(Keys, { "Arm" }),
			Names = { "Arm" },
			At = From + (To - From) * 0.3,
		})
	end
	local function Odd(Label, Count, Every, Place, Rungs)
		for _, Sign in { 1, -1 } do
			for _, Part in Rungs do
				local Gaps = table.create(Count - 1, Every)
				Gaps[Place] = Every * (1 + Sign * Part)
				Add(string.format("%s %+g", Label, Sign * Part), Gaps)
			end
		end
	end
	local Fine = { 0.01, 0.02, 0.04, 0.06, 0.07, 0.08, 0.085, 0.09, 0.095, 0.099, 0.101, 0.105, 0.11, 0.115, 0.12, 0.13, 0.15, 0.2, 0.3, 0.5 }
	local Coarse = { 0.02, 0.05, 0.08, 0.09, 0.095, 0.105, 0.11, 0.12, 0.15, 0.2, 0.3, 0.5 }
	Odd("ladder first", 6, 0.2, 1, Fine)
	Odd("ladder middle", 6, 0.2, 3, Fine)
	Odd("ladder last", 6, 0.2, 5, Fine)
	Odd("ladder middle-30th", 6, 1 / 30, 3, Coarse)
	Odd("ladder middle-half", 6, 0.5, 3, Coarse)
	Odd("ladder middle-21", 21, 0.2, 10, Coarse)
	for _, Part in { 0.01, 0.02, 0.03, 0.04, 0.045, 0.048, 0.052, 0.055, 0.06, 0.08, 0.095, 0.105, 0.12, 0.15, 0.2, 0.3 } do
		Add(string.format("alternate %g", Part), { 0.2 * (1 + Part), 0.2 * (1 - Part), 0.2 * (1 + Part), 0.2 * (1 - Part), 0.2 * (1 + Part) })
	end
	for _, Part in { 0.005, 0.01, 0.015, 0.02, 0.023, 0.027, 0.03, 0.035, 0.04, 0.05, 0.07, 0.09, 0.095, 0.105, 0.12, 0.15 } do
		Add(string.format("drift %g", Part), { 0.2, 0.2 * (1 + Part), 0.2 * (1 + 2 * Part), 0.2 * (1 + 3 * Part), 0.2 * (1 + 4 * Part) })
	end
	Batch(Cases, {
		function(Case)
			return Case.At
		end,
	}, function(Entry)
		return Entry.Case.Label .. " " .. Pose(Entry.Body.Joints.Arm.Transform)
	end)
end)

Step("keys", function()
	local Given = {
		{ "one-0", { 0 } },
		{ "one-later", { 0.5 } },
		{ "one-before", { -0.5 } },
		{ "two-0", { 0, 0 } },
		{ "two-later", { 0.5, 0.5 } },
		{ "three-0", { 0, 0, 0 } },
		{ "pair-start", { 0, 0, 1 } },
		{ "pair-middle", { 0, 0.5, 0.5, 1 } },
		{ "pair-end", { 0, 1, 1 } },
		{ "pairs", { 0, 0, 0.5, 0.5, 1, 1 } },
		{ "before-some", { -0.5, 0, 0.5, 1 } },
		{ "before-two", { -1, 1 } },
		{ "before-uneven", { -0.3, 0, 1 } },
		{ "before-all", { -1, -0.5 } },
		{ "before-to-0", { -1, -0.5, 0 } },
		{ "unsorted", { 1, 0, 0.5 } },
		{ "unsorted-pair", { 0, 1, 0.5, 0.5 } },
	}
	local Cases = {}
	for _, Case in Given do
		for _, Eased in { false, true } do
			local Keys = {}
			for Index, Time in Case[2] do
				Keys[Index] = {
					Time,
					Name = "K" .. Index,
					Marker = tostring(Index),
					Poses = { Arm = Poses[Index], Other = { Poses[Index + 8], if Eased then CubicV2 else Linear } },
				}
			end
			table.insert(Cases, { Label = `keys {Case[1]} {if Eased then "eased" else "linear"}`, Clip = Sequence(Keys, { "Arm", "Other" }), Names = { "Arm", "Other" }, Count = #Keys })
		end
	end
	Batch(Cases, { 0, 0.25, 0.5, 0.75, 1 }, function(Entry, Time)
		local Label, Track, Text = Entry.Case.Label, Entry.Track, ""
		if Time == 0 then
			Text = `{Label} length {P.num(Track.Length)} playing {Track.IsPlaying} times`
			for Index = 1, Entry.Case.Count do
				local Ok, At = pcall(Track.GetTimeOfKeyframe, Track, "K" .. Index)
				Text ..= " " .. if Ok then P.num(At) else "error"
			end
			Text ..= "\n"
		end
		return Text .. string.format("%s at %g is %s: ", Label, Time, P.num(Track.TimePosition)) .. Pose(Entry.Body.Joints.Arm.Transform)
	end)
	-- the same clips played at full speed, each way, and what they tell a script
	for _, Speed in { 1, -1 } do
		local Set = {}
		for _, Case in Cases do
			local Body, Fired = Rig(Case.Names), {}
			local Track = Body.Animator:LoadAnimation(AnimationOf(Case.Clip))
			Track.KeyframeReached:Connect(function(Name)
				table.insert(Fired, Name)
			end)
			Track:GetMarkerReachedSignal("M"):Connect(function(Value)
				table.insert(Fired, "M" .. tostring(Value))
			end)
			Track.Stopped:Connect(function()
				table.insert(Fired, "stopped")
			end)
			table.insert(Set, { Case, Body, Track, Fired })
		end
		Settle()
		for _, Entry in Set do
			Entry[3]:Play(0, 1, Speed)
		end
		local Start = os.clock()
		repeat
			task.wait(0.1)
		until os.clock() - Start > 2.5
		for _, Entry in Set do
			print(`{Entry[1].Label} fired {if Speed > 0 then "forwards" else "backwards"}: {table.concat(Entry[4], " ")}; playing {Entry[3].IsPlaying}`)
			Entry[3]:Stop(0)
			Entry[2].Model:Destroy()
		end
	end
end)

Step("beside", function()
	local Cases = {}
	local Out = Enum.PoseEasingDirection.Out
	-- five even keys; Change may add to a key what the case is about
	local function Add(Label, Change, NoFace)
		local Keys = {}
		for Index = 1, 5 do
			Keys[Index] = { (Index - 1) / 4, Poses = { Arm = Poses[Index] } }
			Change(Keys[Index], Index)
		end
		table.insert(Cases, { Label = "beside " .. Label, Clip = Sequence(Keys, { "Arm", "Other" }), Names = { "Arm", "Other", "Head" }, Face = not NoFace })
	end
	local function Jaw(Index, Style, Direction, Weight)
		return { "JawDrop", Index / 8, Style, Direction, Weight }
	end
	Add("nothing", function() end)
	Add("number linear", function(Key, Index) Key.Faces = { Jaw(Index) } end)
	Add("number linear-no-face", function(Key, Index) Key.Faces = { Jaw(Index) } end, true)
	Add("number linear-out", function(Key, Index) Key.Faces = { Jaw(Index, Linear, Out) } end)
	Add("number weight-0", function(Key, Index) Key.Faces = { Jaw(Index, nil, nil, 0) } end)
	Add("number weight-half", function(Key, Index) Key.Faces = { Jaw(Index, nil, nil, 0.5) } end)
	Add("number weight-0-in-one", function(Key, Index) Key.Faces = { Jaw(Index, nil, nil, if Index == 3 then 0 else 1) } end)
	for _, Style in { "Constant", "Elastic", "Cubic", "Bounce", "CubicV2" } do
		Add("number eased-" .. Style, function(Key, Index) Key.Faces = { Jaw(Index, Enum.PoseEasingStyle[Style]) } end)
	end
	Add("number eased-no-face", function(Key, Index) Key.Faces = { Jaw(Index, CubicV2) } end, true)
	Add("number eased-in-one", function(Key, Index) Key.Faces = { Jaw(Index, if Index == 3 then CubicV2 else Linear) } end)
	Add("number eased-in-last", function(Key, Index) Key.Faces = { Jaw(Index, if Index == 5 then CubicV2 else Linear) } end)
	Add("number eased-weight-0", function(Key, Index) Key.Faces = { Jaw(Index, CubicV2, nil, 0) } end)
	Add("number eased-weight-0-in-one", function(Key, Index) Key.Faces = { Jaw(Index, if Index == 3 then CubicV2 else Linear, nil, if Index == 3 then 0 else 1) } end)
	Add("number missing-first", function(Key, Index) if Index ~= 1 then Key.Faces = { Jaw(Index) } end end)
	Add("number missing-middle", function(Key, Index) if Index ~= 3 then Key.Faces = { Jaw(Index) } end end)
	Add("number missing-last", function(Key, Index) if Index ~= 5 then Key.Faces = { Jaw(Index) } end end)
	Add("number only-first", function(Key, Index) if Index == 1 then Key.Faces = { Jaw(Index) } end end)
	Add("number one-of-two-missing", function(Key, Index)
		Key.Faces = { Jaw(Index) }
		if Index ~= 3 then
			table.insert(Key.Faces, { "Pucker", Index / 10 })
		end
	end)
	Add("number unknown-name", function(Key, Index) Key.Faces = { { "Nothing", Index / 8, CubicV2 } } end)
	Add("number other-folder", function(Key, Index)
		Key.Faces = { Jaw(Index, CubicV2) }
		Key.FaceFolder = "Face"
	end)
	Add("number under-keyframe", function(Key, Index)
		Key.Faces = { Jaw(Index, CubicV2) }
		Key.FaceParent = "Keyframe"
	end)
	Add("number empty-folder", function(Key) Key.Faces = {} end)
	Add("pose linear", function(Key, Index) Key.Poses.Other = Poses[Index + 8] end)
	Add("pose linear-out", function(Key, Index) Key.Poses.Other = { Poses[Index + 8], Linear, Out } end)
	Add("pose weight-0", function(Key, Index) Key.Poses.Other = { Poses[Index + 8], Linear, nil, 0 } end)
	Add("pose weight-0-in-one", function(Key, Index) Key.Poses.Other = { Poses[Index + 8], Linear, nil, if Index == 3 then 0 else 1 } end)
	Add("pose weight-half", function(Key, Index) Key.Poses.Other = { Poses[Index + 8], Linear, nil, 0.5 } end)
	Add("pose eased", function(Key, Index) Key.Poses.Other = { Poses[Index + 8], CubicV2 } end)
	Add("pose eased-in-last", function(Key, Index) Key.Poses.Other = { Poses[Index + 8], if Index == 5 then CubicV2 else Linear } end)
	Add("pose eased-weight-0", function(Key, Index) Key.Poses.Other = { Poses[Index + 8], CubicV2, nil, 0 } end)
	Add("pose eased-weight-0-in-one", function(Key, Index) Key.Poses.Other = { Poses[Index + 8], if Index == 3 then CubicV2 else Linear, nil, if Index == 3 then 0 else 1 } end)
	Add("pose missing-in-one", function(Key, Index) if Index ~= 3 then Key.Poses.Other = Poses[Index + 8] end end)
	Add("pose base-eased", function(Key) Key.Base = CubicV2 end)
	Batch(Cases, { 0.325, 0.6 }, function(Entry, Time)
		return string.format("%s at %g ", Entry.Case.Label, Time)
			.. Pose(Entry.Body.Joints.Arm.Transform)
			.. if Entry.Face then " jaw " .. P.num(Entry.Face.JawDrop) else ""
	end)
end)

Step("first", function()
	local Cases = {}
	-- Late is keyed at LateTimes; Arm, where there is one, at ArmTimes
	local function Add(Label, LateTimes, ArmTimes, Style)
		local Keys, ByTime = {}, {}
		local function At(Time)
			if not ByTime[Time] then
				ByTime[Time] = { Time, Poses = {} }
				table.insert(Keys, ByTime[Time])
			end
			return ByTime[Time]
		end
		for Index, Time in ArmTimes do
			At(Time).Poses.Arm = Poses[Index]
		end
		for Index, Time in LateTimes do
			At(Time).Poses.Late = { Poses[Index + 4], Style }
		end
		table.sort(Keys, function(A, B)
			return A[1] < B[1]
		end)
		local Low = { Poses[20] }
		local Under = Sequence({ { 0, Poses = { Late = Low, Arm = Low } }, { 2, Poses = { Late = Low, Arm = Low } } }, { "Arm", "Late" })
		for _, Over in { false, true } do
			table.insert(Cases, {
				Label = `first {Label} {if Over then "over" else "alone"}`,
				Clip = Sequence(Keys, { "Arm", "Late" }),
				Names = { "Arm", "Late" },
				Under = if Over then Under else nil,
			})
		end
	end
	Add("even", { 0.5, 1, 1.5 }, {})
	Add("even-eased", { 0.5, 1, 1.5 }, {}, CubicV2)
	Add("uneven", { 0.5, 1, 1.7 }, {})
	Add("beside-an-earlier", { 0.5, 1, 1.5 }, { 0, 0.5, 1, 1.5 })
	Add("beside-a-later-end", { 0, 0.5 }, { 0, 0.5, 1, 1.5 })
	Add("one-in-the-middle", { 0.5 }, { 0, 0.5, 1, 1.5 })
	Batch(Cases, { 0, 0.2, 0.45, 0.5, 0.75, 1.2 }, function(Entry, Time)
		return string.format("%s at %g ", Entry.Case.Label, Time) .. Pose(Entry.Body.Joints.Late.Transform)
	end)
end)

Step("constraint", function()
	local Pairs = {
		{ CFrame.identity, CFrame.Angles(0.001, 0, 0) },
		{ CFrame.Angles(0.02, 0, 0), CFrame.Angles(0.1, 0, 0) },
		{ CFrame.Angles(0.35, 0, 0), CFrame.Angles(1.5, 0, 0) },
		{ CFrame.Angles(0, 0.8, 0), CFrame.Angles(0, 2.4, 0) },
		{ CFrame.Angles(0, 3.1, 0), CFrame.Angles(0, -3, 0) },
		{ CFrame.Angles(0, 0, math.pi), CFrame.Angles(0, 0, 1) },
	}
	for Index = 7, 20 do
		local First, Last = Any(3), Any(3)
		Pairs[Index] = { First, Last }
	end
	local Names, Kinds = {}, {}
	for Index in Pairs do
		for _, Kind in { "motor", "constraint" } do
			local Name = string.format("%s-%02d", Kind, Index)
			table.insert(Names, Name)
			Kinds[Name] = Kind == "constraint"
		end
	end
	local function Keys(Times)
		local List = {}
		for At, Time in Times do
			local Key = { Time, Poses = {} }
			for Index, Pair in Pairs do
				local Value = CFrame.new(Index, 0, 0) * Pair[if At == 2 then 2 else 1]
				Key.Poses[string.format("motor-%02d", Index)] = Value
				Key.Poses[string.format("constraint-%02d", Index)] = Value
			end
			List[At] = Key
		end
		return Sequence(List, Names)
	end
	local Cases = {
		{ Label = "packed", Clip = Keys({ 0, 1, 2 }), Names = Names, Kinds = Kinds },
		{ Label = "uneven", Clip = Keys({ 0, 1, 1.5 }), Names = Names, Kinds = Kinds },
		{ Label = "half-weight", Clip = Keys({ 0, 1, 2 }), Names = Names, Kinds = Kinds, Weight = 0.5 },
	}
	Batch(Cases, { 0, 0.4 }, function(Entry, Time)
		local Lines = {}
		for _, Name in Names do
			table.insert(Lines, string.format("constraint %s %s at %g ", Entry.Case.Label, Name, Time) .. Pose(Entry.Body.Joints[Name].Transform))
		end
		return table.concat(Lines, "\n")
	end)
end)

Step("later", function()
	local Count = 0
	local function MakeCurve(X)
		local Clip, Base, Arm, Position = Instance.new("CurveAnimation"), Instance.new("Folder"), Instance.new("Folder"), Instance.new("Vector3Curve")
		Clip.Loop = false
		Base.Name = "Base"
		Arm.Name = "Arm"
		Position.Name = "Position"
		for At, Channel in { Position:X(), Position:Y(), Position:Z() } do
			local Value = if At == 1 then X else 0
			Channel:SetKeys({ FloatCurveKey.new(0, Value, Enum.KeyInterpolationMode.Linear), FloatCurveKey.new(1, Value, Enum.KeyInterpolationMode.Linear) })
		end
		Position.Parent = Arm
		Arm.Parent = Base
		Base.Parent = Clip
		return Clip
	end
	local function MakeSequence(X)
		local At = CFrame.new(X, 0, 0)
		return Sequence({ { 0, Poses = { Arm = At } }, { 0.5, Poses = { Arm = At } }, { 1, Poses = { Arm = At } } }, { "Arm" })
	end
	local function Write(Clip, X)
		if Clip:IsA("KeyframeSequence") then
			for _, Keyframe in Clip:GetKeyframes() do
				Keyframe:FindFirstChild("Arm", true).CFrame = CFrame.new(X, 0, 0)
			end
		else
			Clip.Base.Arm.Position:X():SetKeys({
				FloatCurveKey.new(0, X, Enum.KeyInterpolationMode.Linear),
				FloatCurveKey.new(1, X, Enum.KeyInterpolationMode.Linear),
			})
		end
	end
	local function Word(X, Old, New)
		return if math.abs(X - Old) < 0.05 then "old" elseif math.abs(X - New) < 0.05 then "new" else string.format("%.3g", X)
	end
	local function Load(Body, Id)
		local Animation = Instance.new("Animation")
		Animation.AnimationId = Id
		local Track = Body.Animator:LoadAnimation(Animation)
		local Start = os.clock()
		while Track.Length == 0 and os.clock() - Start < 2 do
			task.wait()
		end
		return Track
	end
	local function Play(Body, Track, Old, New)
		Track:Play(0, 1, 0)
		Settle()
		Track.TimePosition = 0.25
		Settle()
		return Word(Body.Joints.Arm.Transform.X, Old, New)
	end
	for _, Way in {
		{ "clip", AnimationClipProvider, "RegisterAnimationClip", "GetAnimationClipAsync", MakeSequence },
		{ "curve", AnimationClipProvider, "RegisterAnimationClip", "GetAnimationClipAsync", MakeCurve },
		{ "sequence", KeyframeSequenceProvider, "RegisterKeyframeSequence", "GetKeyframeSequenceAsync", MakeSequence },
	} do
		for _, Before in { "loaded", "playing", "played-and-stopped" } do
			for _, Edit in { "written", "emptied" } do
				local Label = `later {Way[1]} {Before} {Edit}`
				Step(Label, function()
					Count += 1
					local Old, New = Count + 0.25, Count + 0.75
					local Id = (Way[2] :: any)[Way[3]](Way[2], Way[5](Old))
					local One, Two = Rig({ "Arm" }), Rig({ "Arm" })
					local Track = Load(One, Id)
					local Text = Label
					if Before ~= "loaded" then
						Text ..= ` before={Play(One, Track, Old, New)}`
					end
					if Before == "played-and-stopped" then
						Track:Stop(0)
						Settle()
					end
					local Copy = (Way[2] :: any)[Way[4]](Way[2], Id)
					if Edit == "written" then
						Write(Copy, New)
					else
						Copy:ClearAllChildren()
					end
					Settle()
					if Before == "playing" then
						Text ..= ` playing={Word(One.Joints.Arm.Transform.X, Old, New)}`
						Track:Stop(0)
						Settle()
					end
					Text ..= ` then={Play(One, Track, Old, New)}`
					Track:Stop(0)
					Settle()
					local After = Load(One, Id)
					Text ..= ` loaded-after={Play(One, After, Old, New)}`
					After:Stop(0)
					local Second = Load(Two, Id)
					Text ..= ` second-animator={Play(Two, Second, Old, New)}`
					Second:Stop(0)
					print(Text)
					One.Model:Destroy()
					Two.Model:Destroy()
				end)
			end
		end
	end
end)
