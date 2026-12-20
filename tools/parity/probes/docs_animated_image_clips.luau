-- Clips a script makes of an animated image's frames, as Roblox's reference states them (expected/docs_animated_image_clips.txt names
-- the page). The content is made up, and the clips are the probe's own, so nothing is fetched.
-- members: AnimationClipProvider:AddAnimatedImageClipAsync, AnimationClipProvider:GetAnimatedImageClipFramesAsync, AnimationClipProvider:GetAnimatedImageClipsAsync, AnimationClipProvider:GetAnimatedImageClipsChangedSignal, AnimationClipProvider:GetAnimatedImageFrameIndexAtTimeAsync
local Provider = game:GetService("AnimationClipProvider")
local Image = Content.fromUri("rbxassetid://990000021")
local Other = Content.fromUri("rbxassetid://990000022")
-- each member on a line of its own first, on a content of its own: what it gives, or the error it raises
local Alone = Content.fromUri("rbxassetid://990000023")
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then Value else "error " .. P.err(Value)))
end
Show("member GetAnimatedImageClipsChangedSignal", function()
	return typeof(Provider:GetAnimatedImageClipsChangedSignal(Alone))
end)
Show("member AddAnimatedImageClipAsync", function()
	Provider:AddAnimatedImageClipAsync(Alone, "Solo", { { FrameName = "a", Duration = 0.5 } })
	return "ok"
end)
Show("member GetAnimatedImageClipsAsync", function()
	return table.concat(Provider:GetAnimatedImageClipsAsync(Alone), " ")
end)
Show("member GetAnimatedImageClipFramesAsync", function()
	return tostring(#Provider:GetAnimatedImageClipFramesAsync(Alone, "Solo"))
end)
Show("member GetAnimatedImageFrameIndexAtTimeAsync", function()
	return type(Provider:GetAnimatedImageFrameIndexAtTimeAsync(Alone, "Solo", 0))
end)
-- (the clips' own steps, each line as it goes: "ran" when they all did)
Show("clip steps", function()
	-- "The event passes an array with the names of all clips now available for `content`."
	local Fired = {}
	local function Listen(Label, Of)
		Provider:GetAnimatedImageClipsChangedSignal(Of):Connect(function(Names)
			table.sort(Names)
			table.insert(Fired, `{Label}:{table.concat(Names, "+")}`)
		end)
	end
	Listen("image", Image)
	Listen("other", Other)
	local function Changed(Label)
		task.wait(0.1)
		print(Label, "changed", if #Fired > 0 then table.concat(Fired, " ") else "nothing")
		table.clear(Fired)
	end
	local function Frames(Of, Name)
		local Parts = {}
		for _, Frame in Provider:GetAnimatedImageClipFramesAsync(Of, Name) do
			table.insert(Parts, string.format("%s=%.2f", Frame.FrameName, Frame.Duration))
		end
		return table.concat(Parts, " ")
	end
	-- "Creates an animation clip at runtime from frames in `content`"; "After the clip is created, it's listed alongside the clips in `content`"
	Provider:AddAnimatedImageClipAsync(Image, "Walk", { { FrameName = "a", Duration = 0.5 }, { FrameName = "b", Duration = 0.25 }, { FrameName = "c", Duration = 1 } })
	Changed("made")
	print("listed", table.find(Provider:GetAnimatedImageClipsAsync(Image), "Walk") ~= nil)
	-- "Returns the frames that make up a specific clip within `content`, identified by `clipName`."
	print("frames", Frames(Image, "Walk"))
	-- "Returns the index of the frame that would be displayed at a given time position within a clip." (from the first frame's)
	local First = Provider:GetAnimatedImageFrameIndexAtTimeAsync(Image, "Walk", 0)
	for _, Time in { 0.4, 0.6, 0.8, 1.7 } do
		print("frame at", Time, Provider:GetAnimatedImageFrameIndexAtTimeAsync(Image, "Walk", Time) - First)
	end
	Provider:AddAnimatedImageClipAsync(Image, "Run", { { FrameName = "c", Duration = 0.1 } })
	Changed("second")
	-- "or overrides an existing clip with the same `clipName`"; "creates or overrides a clip for `content`"
	Provider:AddAnimatedImageClipAsync(Image, "Walk", { { FrameName = "c", Duration = 2 }, { FrameName = "a", Duration = 1 } })
	Changed("overridden")
	print("frames", Frames(Image, "Walk"))
	print("other clip", Frames(Image, "Run"))
	local Names = Provider:GetAnimatedImageClipsAsync(Image)
	table.sort(Names)
	print("clips", table.concat(Names, " "))
	return "ran"
end)
