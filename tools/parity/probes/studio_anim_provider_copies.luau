-- Which clips the two providers keep and hand out. Roblox's reference: registering a clip "generates a temporary asset ID" (a hash, or
-- an active:// address for RegisterActive...), GetKeyframeSequenceAsync and GetAnimationClipAsync return a clip "based on the specified
-- assetId". No page says whether that is the registered instance, a copy, or the same copy every time, nor whether an edit made after
-- registering counts. Written from those pages alone. What each block decides, for a KeyframeSequence through either provider and a
-- CurveAnimation through AnimationClipProvider, each registered both ways:
--   id: is the ID of the same clip, and of a second clip like it, the same one; do two clips' IDs each give their own
--   same: is the returned clip the registered one, and is it one instance when asked for twice; has: its class, name, parent, children
--   write: what can be written to a returned clip
--   edit: what a clip asked for later shows after an edit to the registered clip (asked for before that edit or not), after an edit to a
--     returned one, and after either is destroyed or emptied
--   plays: what a joint shows after the same edits: the track that was playing, that track played again, a track loaded after the edit,
--     one on a second Animator, and one whose clip was edited before anything loaded it
--   across: a clip registered through one provider and read through the other
--   asset: the same questions for a public Roblox animation: comparisons only, nothing of what is in it
-- "old" is what the clip held when it was registered, "new" what the edit wrote. Each case has a clip of its own.
-- members: KeyframeSequenceProvider:RegisterKeyframeSequence, KeyframeSequenceProvider:RegisterActiveKeyframeSequence
-- members: KeyframeSequenceProvider:GetKeyframeSequenceAsync, AnimationClipProvider:RegisterAnimationClip
-- members: AnimationClipProvider:RegisterActiveAnimationClip, AnimationClipProvider:GetAnimationClipAsync
local Sequences = game:GetService("KeyframeSequenceProvider")
local Clips = game:GetService("AnimationClipProvider")
local RunService = game:GetService("RunService")
local function Step(Label, Function)
	local Ok, Message = pcall(Function)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end
-- a call that may be refused or never answer: the answer, or nil and what happened instead
local function Call(Function)
	local Done, Ok, Answer = false, false, nil
	task.spawn(function()
		Ok, Answer = pcall(Function)
		Done = true
	end)
	local Start = os.clock()
	while not Done and os.clock() - Start < 8 do
		task.wait()
	end
	if not Done then
		return nil, "no answer"
	elseif not Ok then
		return nil, "refused " .. P.err(Answer)
	end
	return Answer, if Answer == nil then "nil" else nil
end
local function Allowed(Function)
	local Ok, Message = pcall(Function)
	return if Ok then "ok" else "refused (" .. P.err(Message) .. ")"
end

-- clips that move the joint Arm by X studs at every time; no two cases share an X, so no two clips are alike unless a case means it
local function MakeSequence(Name, X)
	local Clip = Instance.new("KeyframeSequence")
	Clip.Name = Name
	Clip.Loop = false
	for Index = 1, 3 do
		local Keyframe, Base, Arm = Instance.new("Keyframe"), Instance.new("Pose"), Instance.new("Pose")
		Keyframe.Time = (Index - 1) / 2
		Base.Name = "Base"
		Base.Weight = 0
		Arm.Name = "Arm"
		Arm.CFrame = CFrame.new(X, 0, 0)
		Arm.Parent = Base
		Base.Parent = Keyframe
		Keyframe.Parent = Clip
	end
	return Clip
end
local function MakeCurve(Name, X)
	local Clip, Base, Arm, Position = Instance.new("CurveAnimation"), Instance.new("Folder"), Instance.new("Folder"), Instance.new("Vector3Curve")
	Clip.Name = Name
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
-- what a clip holds: old, new or empty, with its number of children
local function Shows(Clip, Why, Old, New)
	if not Clip then
		return Why
	end
	local Ok, Text = pcall(function()
		local Count = #Clip:GetChildren()
		if Count == 0 then
			return "empty"
		end
		local X = if Clip:IsA("KeyframeSequence") then Clip:FindFirstChild("Arm", true).CFrame.X else Clip.Base.Arm.Position:X():GetValueAtTime(0)
		return Word(X, Old, New) .. "/" .. Count
	end)
	return if Ok then Text else "unreadable"
end

local Ways = {
	{ "sequence", Sequences, "RegisterKeyframeSequence", "GetKeyframeSequenceAsync", MakeSequence },
	{ "sequence-active", Sequences, "RegisterActiveKeyframeSequence", "GetKeyframeSequenceAsync", MakeSequence },
	{ "clip", Clips, "RegisterAnimationClip", "GetAnimationClipAsync", MakeSequence },
	{ "clip-active", Clips, "RegisterActiveAnimationClip", "GetAnimationClipAsync", MakeSequence },
	{ "curve", Clips, "RegisterAnimationClip", "GetAnimationClipAsync", MakeCurve },
	{ "curve-active", Clips, "RegisterActiveAnimationClip", "GetAnimationClipAsync", MakeCurve },
}
local function Register(Way, Clip)
	return Call(function()
		return Way[2][Way[3]](Way[2], Clip)
	end)
end
local function Get(Way, Id)
	return Call(function()
		return Way[2][Way[4]](Way[2], Id)
	end)
end
-- a new clip registered: the clip, its ID, and the X it holds and the X an edit writes
local Count = 0
local function New(Way)
	Count += 1
	local Old = Count + 0.25
	local Clip = Way[5]("Given" .. Count, Old)
	local Id, Why = Register(Way, Clip)
	if not Id then
		error("registering " .. Why, 0)
	end
	return Clip, Id, Old, Old + 0.5
end

for _, Way in Ways do
	local Label = Way[1]
	Step("id " .. Label, function()
		local Clip, Id, Old = New(Way)
		local Again, Alike = Register(Way, Clip), Register(Way, Way[5](Clip.Name, Old))
		print(`id {Label} {typeof(Id)} again-same={Again == Id} like-clip-same={Alike == Id}`)
		-- two different clips registered: does each ID still give its own
		local _, OneId, OneOld, OneNew = New(Way)
		local _, TwoId, TwoOld, TwoNew = New(Way)
		local One, WhyOne = Get(Way, OneId)
		local Two, WhyTwo = Get(Way, TwoId)
		print(`id {Label} two clips: ids-differ={OneId ~= TwoId} first={Shows(One, WhyOne, OneOld, OneNew)} second={Shows(Two, WhyTwo, TwoOld, TwoNew)}`)
	end)
	Step("same " .. Label, function()
		local Clip, Id, Old, Other = New(Way)
		local Holder = Instance.new("Folder")
		Holder.Parent = workspace
		Clip.Parent = Holder
		local A, WhyA = Get(Way, Id)
		local B, WhyB = Get(Way, Id)
		if not A or not B then
			print(`same {Label} first: {WhyA or "ok"}, second: {WhyB or "ok"}`)
			return
		end
		print(`same {Label} given={A == Clip} twice={A == B}`)
		local Parent = if A.Parent == nil then "nil" elseif A.Parent == Holder then "the given clip's" else A.Parent.ClassName
		print(
			`has {Label} {A.ClassName} name-same={A.Name == Clip.Name} parent={Parent} children={#A:GetChildren()} of {#Clip:GetChildren()}`
				.. ` descendants={#A:GetDescendants()} of {#Clip:GetDescendants()} holds={Shows(A, nil, Old, Other)}`
		)
		print(`write {Label} name ` .. Allowed(function()
			A.Name = "Renamed"
		end))
		print(`write {Label} loop ` .. Allowed(function()
			A.Loop = true
		end))
		print(`write {Label} keys ` .. Allowed(function()
			Write(A, Other)
		end) .. ` then holds={Shows(A, nil, Old, Other)}`)
		print(`write {Label} child ` .. Allowed(function()
			Instance.new("Folder").Parent = A
		end))
		print(`write {Label} parent ` .. Allowed(function()
			A.Parent = workspace
			A.Parent = nil
		end))
		print(`write {Label} registered clip after that: name-same={Clip.Name ~= "Renamed"} loop={Clip.Loop} holds={Shows(Clip, nil, Old, Other)}`)
		Holder:Destroy()
	end)
end

-- the edits, made to the registered clip or to a returned one
local Edits = {
	{ "registered-written", false, Write },
	{ "registered-emptied", false, function(Clip)
		Clip:ClearAllChildren()
	end },
	{ "registered-destroyed", false, function(Clip)
		Clip:Destroy()
	end },
	{ "returned-written", true, Write },
	{ "returned-emptied", true, function(Clip)
		Clip:ClearAllChildren()
	end },
	{ "returned-destroyed", true, function(Clip)
		Clip:Destroy()
	end },
}
for _, Way in Ways do
	for _, Edit in Edits do
		local Label = `edit {Way[1]} {Edit[1]}`
		Step(Label, function()
			local Clip, Id, Old, Other = New(Way)
			local First, Why = Get(Way, Id)
			local Edited = if Edit[2] then First else Clip
			if not Edited then
				print(`{Label} {Why}`)
				return
			end
			Edit[3](Edited, Other)
			local Later, WhyLater = Get(Way, Id)
			local Text = `{Label} asked-before: the next={Shows(Later, WhyLater, Old, Other)} the one before={Shows(First, Why, Old, Other)} registered={Shows(Clip, nil, Old, Other)}`
			if not Edit[2] then
				local Fresh, FreshId, FreshOld, FreshOther = New(Way)
				Edit[3](Fresh, FreshOther)
				local Only, WhyOnly = Get(Way, FreshId)
				Text ..= ` not-asked-before: {Shows(Only, WhyOnly, FreshOld, FreshOther)}`
			end
			print(Text)
		end)
	end
end

local function Settle()
	for _ = 1, 4 do
		RunService.Heartbeat:Wait()
	end
	task.wait(0.05)
end
-- an Animator whose rig has one joint, Arm, that no clip has moved yet at X -1
local Made = 0
local function Rig()
	Made += 1
	local Model, Controller, Animator = Instance.new("Model"), Instance.new("AnimationController"), Instance.new("Animator")
	local Root, Part, Joint = Instance.new("Part"), Instance.new("Part"), Instance.new("Motor6D")
	Controller.Parent = Model
	Animator.Parent = Controller
	pcall(function()
		Animator.PreferLodEnabled = false
	end)
	Root.Name = "Base"
	Root.Anchored = true
	Root.CFrame = CFrame.new(Made * 8, 40, 0)
	Root.Parent = Model
	Part.Name = "Arm"
	Part.CanCollide = false
	Part.CFrame = Root.CFrame
	Part.Parent = Model
	Joint.Part0 = Root
	Joint.Part1 = Part
	Joint.Transform = CFrame.new(-1, 0, 0)
	Joint.Parent = Root
	Model.Parent = workspace
	return { Model = Model, Animator = Animator, Joint = Joint }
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
-- plays the track stopped in the middle and says what the joint shows
local function Play(Body, Track, Old, Other)
	Track:Play(0, 1, 0)
	Settle()
	Track.TimePosition = 0.25
	Settle()
	return Word(Body.Joint.Transform.X, Old, Other)
end
-- one case after another, so that no case's clip is registered while another is measured
for _, Way in Ways do
	for _, Edit in Edits do
		local Label = `plays {Way[1]} {Edit[1]}`
		Step(Label, function()
			local Clip, Id, Old, Other = New(Way)
			local Returned, Why = nil, nil
			if Edit[2] then
				Returned, Why = Get(Way, Id)
				if not Returned then
					print(`{Label} {Why}`)
					return
				end
			end
			local One, Two = Rig(), Rig()
			local Track = Load(One, Id)
			local Text = `{Label} before={Play(One, Track, Old, Other)}`
			Edit[3](if Edit[2] then Returned else Clip, Other)
			Settle()
			Text ..= ` playing={Word(One.Joint.Transform.X, Old, Other)}`
			Track:Stop(0)
			Settle()
			Text ..= ` again={Play(One, Track, Old, Other)}`
			Track:Stop(0)
			Settle()
			local Later = Load(One, Id)
			Text ..= ` loaded-later={Play(One, Later, Old, Other)}`
			Later:Stop(0)
			local Second = Load(Two, Id)
			Text ..= ` second-animator={Play(Two, Second, Old, Other)}`
			Second:Stop(0)
			-- and a clip edited before anything has loaded it
			local Fresh, FreshId, FreshOld, FreshOther = New(Way)
			local Target = if Edit[2] then Get(Way, FreshId) else Fresh
			Edit[3](Target, FreshOther)
			Settle()
			local Three = Rig()
			local Only = Load(Three, FreshId)
			Text ..= ` edited-before-loading={Play(Three, Only, FreshOld, FreshOther)}`
			Only:Stop(0)
			print(Text)
			One.Model:Destroy()
			Two.Model:Destroy()
			Three.Model:Destroy()
		end)
	end
end

-- registered through the first way's provider, read through the second's
for _, Pair in { { 1, 3 }, { 2, 4 }, { 3, 1 }, { 4, 2 }, { 5, 1 }, { 6, 2 } } do
	local From, To = Ways[Pair[1]], Ways[Pair[2]]
	local Label = `across {From[1]} through {To[2].ClassName}`
	Step(Label, function()
		local Clip, Id, Old, Other = New(From)
		local Own, WhyOwn = Get(From, Id)
		local There, Why = Get(To, Id)
		if not There then
			print(`{Label} {Why}; its own {WhyOwn or "ok"}`)
			return
		end
		print(`{Label} {There.ClassName} given={There == Clip} its-own-provider's={There == Own} holds={Shows(There, nil, Old, Other)}`)
		Write(There, Other)
		local Next, WhyNext = Get(From, Id)
		print(`{Label} written there: its own provider's next={Shows(Next, WhyNext, Old, Other)} registered={Shows(Clip, nil, Old, Other)}`)
	end)
end

local Asset = "http://www.roblox.com/asset/?id=507766666"
local Kept = {}
for _, Way in { Ways[1], Ways[3] } do
	local Label = "asset " .. Way[2].ClassName
	Step(Label, function()
		local A, WhyA = Get(Way, Asset)
		local B, WhyB = Get(Way, Asset)
		if not A or not B then
			print(`{Label} {if WhyA or WhyB then "refused" else "nothing"}`)
			return
		end
		local Children, Descendants = #B:GetChildren(), #B:GetDescendants()
		print(`{Label} twice={A == B} parent-nil={A.Parent == nil} children-alike={#A:GetChildren() == Children} descendants-alike={#A:GetDescendants() == Descendants}`)
		A.Name = "Edited"
		Instance.new("Folder", A).Name = "Added"
		local C = Get(Way, Asset)
		if not C then
			print(`{Label} written: refused`)
			return
		end
		print(`{Label} written: next is it={C == A} next has the name={C.Name == "Edited"} next has the child={C:FindFirstChild("Added") ~= nil} the other has the child={B:FindFirstChild("Added") ~= nil}`)
		A:Destroy()
		local D = Get(Way, Asset)
		print(`{Label} destroyed: ` .. if D then `next has the children={#D:GetChildren() == Children} descendants={#D:GetDescendants() == Descendants}` else "refused")
		Kept[#Kept + 1] = D
	end)
end
Step("asset across", function()
	print(`asset across both answered={#Kept == 2} same={Kept[1] ~= nil and Kept[1] == Kept[2]}`)
end)
