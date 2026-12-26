-- RegisterAnimationClip gives clips of different content different ids and equal clips one: CurveAnimations that differ in one
-- key's time or value, KeyframeSequences that differ in a time or a name, and a script's bytes that are no UTF-8 in a name or
-- a tag. An attribute that holds an instance counts as that instance's place in the clip, any instance outside it as none, and
-- the clip GetAnimationClipAsync gives holds its own instance there, or a handle of none
-- members: AnimationClipProvider:RegisterAnimationClip, AnimationClipProvider:GetAnimationClipAsync
local Clips = game:GetService("AnimationClipProvider")
local function Curve(Time, Value)
	local Clip, Base, Position = Instance.new("CurveAnimation"), Instance.new("Folder"), Instance.new("Vector3Curve")
	Base.Name, Position.Name = "Base", "Position"
	Position:X():InsertKey(FloatCurveKey.new(0, 0, Enum.KeyInterpolationMode.Linear))
	Position:X():InsertKey(FloatCurveKey.new(Time, Value, Enum.KeyInterpolationMode.Linear))
	Position.Parent, Base.Parent = Base, Clip
	return Clip
end
local function Sequence(Time, Name)
	local Clip, Key = Instance.new("KeyframeSequence"), Instance.new("Keyframe")
	Key.Time, Key.Name, Key.Parent = Time, Name, Clip
	return Clip
end
local function Count(Label, Make)
	local Ids, Different, Again = {}, 0, 0
	for I = 1, 40 do
		local Id = Clips:RegisterAnimationClip(Make(I))
		if not Ids[Id] then Different += 1 end
		Ids[Id] = true
		if Clips:RegisterAnimationClip(Make(I)) == Id then Again += 1 end
	end
	print(`{Label} | {Different} ids of 40 clips, {Again} the same for an equal one`)
end
Count("a key's time", function(I) return Curve(1 + I / 64, 1) end)
Count("a key's value", function(I) return Curve(1, I / 64) end)
Count("a Keyframe's time", function(I) return Sequence(I / 64, "K") end)
Count("a Keyframe's name", function(I) return Sequence(1, `K{I}`) end)
Count("a name of one byte over 127", function(I) return Sequence(1, string.char(127 + I)) end)
Count("a tag of one byte over 127", function(I)
	local Clip = Sequence(1, "K")
	Clip:AddTag(string.char(127 + I))
	return Clip
end)
-- an attribute that holds an instance, on the clip and on a Folder in it
local function Holder(Kind, Name)
	local Clip = Instance.new(Kind)
	Clip.Name = Name
	for _, Inner in { "One", "Two" } do
		local Folder = Instance.new("Folder")
		Folder.Name, Folder.Parent = Inner, Clip
	end
	return Clip
end
local function Held(Clip, Value)
	if typeof(Value) ~= "InstanceHandle" then return tostring(Value) end
	local Found = Value:Get()
	if not Found then return "a handle of none" end
	return `{Found.Name}, {if Found == Clip or Found:IsDescendantOf(Clip) then "its own" else "not its own"}`
end
for _, Kind in { "KeyframeSequence", "CurveAnimation" } do
	for _, On in { "clip", "One" } do
		local Outer, Other = Instance.new("Folder"), Instance.new("Folder")
		Outer.Name, Other.Name = "Outer", "Other"
		local Clip, Ids, Numbers, Made = Holder(Kind, `Held {On}`), {}, {}, 0
		local Target = if On == "clip" then Clip else Clip.One
		for _, Case in { "not set", "outside", "another outside", "none", "One", "Two", "clip" } do
			local Value = if Case == "outside" then Outer elseif Case == "another outside" then Other elseif Case == "clip" then Clip else Clip:FindFirstChild(Case)
			if Case ~= "not set" then Target:SetAttribute("Target", InstanceHandle.new(Value)) end
			local Id = Clips:RegisterAnimationClip(Clip)
			if not Numbers[Id] then
				Made += 1
				Numbers[Id] = Made
			end
			table.insert(Ids, { Case, Id })
		end
		Target:SetAttribute("Target", InstanceHandle.new(Other))
		for _, Entry in Ids do
			local Got = Clips:GetAnimationClipAsync(Entry[2])
			local From = if On == "clip" then Got else Got:FindFirstChild("One")
			print(`{Kind}, Target on {On}: {Entry[1]} | id {Numbers[Entry[2]]} | the clip given holds {Held(Got, From:GetAttribute("Target"))}`)
		end
		if Kind == "KeyframeSequence" and On == "One" then
			for _, Entry in Ids do
				local Got = game:GetService("KeyframeSequenceProvider"):GetKeyframeSequenceAsync(Entry[2])
				local From = Got:FindFirstChild("One")
				print(`{Kind}, Target on {On}: {Entry[1]} | KeyframeSequenceProvider's holds {Held(Got, From and From:GetAttribute("Target"))}`)
			end
		end
	end
end
