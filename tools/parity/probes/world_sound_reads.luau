-- What a playing client and server answer for sound and clip members, as a recording of Roblox shows them
-- (expected/world_sound_reads.txt and expected/server/ name it): SoundService.ListenerCFrame in a new place, after SetListener
-- with each ListenerType ("only functional when ListenerType is set to Enum.ListenerType.CFrame") and after a write, and what
-- GetListener then says; PlayLocalSound ("Plays a copy of a Sound locally") on a Sound with no SoundId, read back from the
-- Sound itself (IsPlaying, Played, its children), and its arguments; AudioPlayer:GetWaveformAsync with no Asset ("or an empty
-- table if a waveform could not be read") and its sample counts; AnimationClipProvider:GetClipEvaluatorAsync's ContentId.
-- A call that yields prints "waits".
-- members: SoundService.ListenerCFrame, SoundService:PlayLocalSound, AudioPlayer:GetWaveformAsync
-- members: AnimationClipProvider:GetClipEvaluatorAsync
local function Show(Value)
	local Kind = typeof(Value)
	if Kind == "number" then
		return P.num(Value)
	elseif Kind == "CFrame" then
		return "CFrame(" .. P.nums(Value:GetComponents()) .. ")"
	elseif Kind == "Instance" then
		return Value.ClassName
	elseif Kind == "table" then
		local Parts = {}
		for _, Item in Value do
			table.insert(Parts, Show(Item))
		end
		return "{" .. table.concat(Parts, ",") .. "}"
	end
	return tostring(Value)
end
local function Say(Label, Function, ...)
	local Text
	local Args = table.pack(...)
	local Thread = task.spawn(function()
		local Results = table.pack(pcall(Function, table.unpack(Args, 1, Args.n)))
		if Results[1] then
			local Parts = {}
			for Index = 2, Results.n do
				table.insert(Parts, Show(Results[Index]))
			end
			Text = "ok " .. table.concat(Parts, " ")
		else
			Text = "error " .. P.err(Results[2])
		end
	end)
	if not Text then
		pcall(task.cancel, Thread)
		Text = "waits"
	end
	print(`{Label}: {Text}`)
end
-- a yielding call's answer, waited for up to 120 frames
local function Await(Label, Function, ...)
	local Text
	local Args = table.pack(...)
	local Thread = task.spawn(function()
		local Results = table.pack(pcall(Function, table.unpack(Args, 1, Args.n)))
		if Results[1] then
			local Parts = {}
			for Index = 2, Results.n do
				table.insert(Parts, Show(Results[Index]))
			end
			Text = "ok " .. table.concat(Parts, " ")
		else
			Text = "error " .. P.err(Results[2])
		end
	end)
	local Frames = 0
	while not Text and Frames < 120 do
		Frames += 1
		task.wait()
	end
	if not Text then
		pcall(task.cancel, Thread)
		Text = "waits"
	end
	print(`{Label}: {Text}`)
end
local Folder = Instance.new("Folder")
Folder.Parent = workspace
local SoundService = game:GetService("SoundService")

Say("listener-new", function() return SoundService.ListenerCFrame, SoundService:GetListener() end)
Say("listener-set-cframe", function()
	SoundService:SetListener(Enum.ListenerType.CFrame, CFrame.new(1, 2, 3))
	return SoundService.ListenerCFrame, SoundService:GetListener()
end)
Say("listener-write", function()
	SoundService.ListenerCFrame = CFrame.new(4, 5, 6) * CFrame.Angles(0, math.pi / 2, 0)
	return SoundService.ListenerCFrame, SoundService:GetListener()
end)
Say("listener-set-camera", function()
	SoundService:SetListener(Enum.ListenerType.Camera)
	return SoundService.ListenerCFrame, SoundService:GetListener()
end)
Say("listener-write-under-camera", function()
	SoundService.ListenerCFrame = CFrame.new(7, 8, 9)
	return SoundService.ListenerCFrame, SoundService:GetListener()
end)
Say("listener-set-object-position", function()
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.Position = Vector3.new(10, 20, 30)
	Part.Parent = Folder
	SoundService:SetListener(Enum.ListenerType.ObjectPosition, Part)
	return SoundService.ListenerCFrame, SoundService:GetListener()
end)
SoundService:SetListener(Enum.ListenerType.Camera)

local Sound = Instance.new("Sound")
Sound.Volume = 0.25
Sound.Parent = Folder
local Played, Ended = 0, 0
Sound.Played:Connect(function()
	Played += 1
end)
Sound.Ended:Connect(function()
	Ended += 1
end)
Say("playlocalsound", function()
	SoundService:PlayLocalSound(Sound)
	return Sound.IsPlaying, Sound.Playing, #Sound:GetChildren(), #Folder:GetChildren()
end)
task.wait(0.2)
print(`playlocalsound-after: playing {Sound.IsPlaying} played {Played} ended {Ended} children {#Sound:GetChildren()} folder {#Folder:GetChildren()}`)
Say("playlocalsound-unparented", function() return SoundService:PlayLocalSound(Instance.new("Sound")) end)
Say("playlocalsound-part", function() return SoundService:PlayLocalSound(Instance.new("Part")) end)
Say("playlocalsound-nil", function() return SoundService:PlayLocalSound(nil) end)
Say("playlocalsound-none", function() return SoundService:PlayLocalSound() end)
Say("playlocalsound-text", function() return SoundService:PlayLocalSound("Sound") end)

local Audio = Instance.new("AudioPlayer")
Audio.Parent = Folder
Await("waveform-no-asset", function() return Audio:GetWaveformAsync(NumberRange.new(0, 1), 10) end)
Await("waveform-no-asset-zero", function() return Audio:GetWaveformAsync(NumberRange.new(0, 1), 0) end)
Await("waveform-no-asset-negative", function() return Audio:GetWaveformAsync(NumberRange.new(0, 1), -1) end)
Say("waveform-number-range", function() return Audio:GetWaveformAsync(1, 10) end)
Say("waveform-samples-text", function() return Audio:GetWaveformAsync(NumberRange.new(0, 1), "x") end)
Say("waveform-none", function() return Audio:GetWaveformAsync() end)

local Clips = game:GetService("AnimationClipProvider")
Say("clip-evaluator-empty", function() return Clips:GetClipEvaluatorAsync("") end)
Say("clip-evaluator-text", function() return Clips:GetClipEvaluatorAsync("abc") end)
Say("clip-evaluator-number", function() return Clips:GetClipEvaluatorAsync(5) end)
Say("clip-evaluator-table", function() return Clips:GetClipEvaluatorAsync({}) end)
Say("clip-evaluator-none", function() return Clips:GetClipEvaluatorAsync() end)
Folder:Destroy()
