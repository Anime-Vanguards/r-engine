-- TweenInfo as Roblox's reference states it: the constructor's defaults (1 s, Quad, Out, no repeats, no reversing,
-- no delay), each property as given, -1 repeat count, the error for Bezier and Spring, and properties that cannot be
-- written after creation
-- members: TweenInfo.new, TweenInfo.Time, TweenInfo.EasingStyle, TweenInfo.EasingDirection, TweenInfo.RepeatCount, TweenInfo.Reverses, TweenInfo.DelayTime
local function Describe(Info)
	return string.format(
		"%s %s %s %s %s %s",
		P.num(Info.Time),
		Info.EasingStyle.Name,
		Info.EasingDirection.Name,
		P.num(Info.RepeatCount),
		tostring(Info.Reverses),
		P.num(Info.DelayTime)
	)
end

-- time 1, Quad, Out, repeatCount 0, reverses false, delayTime 0
print("defaults " .. Describe(TweenInfo.new()))
print("time-only " .. Describe(TweenInfo.new(2.5)))
print("all " .. Describe(TweenInfo.new(0.5, Enum.EasingStyle.Linear, Enum.EasingDirection.InOut, 3, true, 0.25)))
print("style-direction " .. Describe(TweenInfo.new(4, Enum.EasingStyle.Elastic, Enum.EasingDirection.In)))
-- "-1 repeats indefinitely"
print("repeat-forever " .. Describe(TweenInfo.new(1, Enum.EasingStyle.Sine, Enum.EasingDirection.Out, -1)))
print("zero-time " .. Describe(TweenInfo.new(0)))
print("types " .. typeof(TweenInfo.new()) .. " " .. typeof(TweenInfo.new().EasingStyle) .. " " .. type(TweenInfo.new().Reverses))
-- "This constructor raises an error if easingStyle is Enum.EasingStyle.Bezier or Enum.EasingStyle.Spring"
print("bezier-errors " .. tostring(not pcall(TweenInfo.new, 1, Enum.EasingStyle.Bezier)))
print("spring-errors " .. tostring(not pcall(TweenInfo.new, 1, Enum.EasingStyle.Spring)))
print("other-styles-ok " .. tostring(pcall(TweenInfo.new, 1, Enum.EasingStyle.Bounce)))
-- "The properties of a TweenInfo cannot be written to after its creation"
local Info = TweenInfo.new(2)
print("write-time-errors " .. tostring(not pcall(function()
	(Info :: any).Time = 5
end)) .. " " .. P.num(Info.Time))
print("write-style-errors " .. tostring(not pcall(function()
	(Info :: any).EasingStyle = Enum.EasingStyle.Linear
end)) .. " " .. Info.EasingStyle.Name)
print("write-reverses-errors " .. tostring(not pcall(function()
	(Info :: any).Reverses = true
end)) .. " " .. tostring(Info.Reverses))
