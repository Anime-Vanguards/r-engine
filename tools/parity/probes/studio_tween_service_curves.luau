-- TweenService's numbers the reference only draws: GetValue for every easing style and direction on a grid of alphas (the
-- EasingStyle page shows graphs, not formulas), SmoothDamp's values for fixed steps, and Instance.new("Tween") (the Tween
-- page says it "cannot be used", the class carries no NotCreatable tag). No expected file: it waits for a Studio play
-- test's client to record it.
-- members: TweenService:GetValue, TweenService:SmoothDamp
local TweenService = game:GetService("TweenService")

for _, Style in Enum.EasingStyle:GetEnumItems() do
	for _, Direction in Enum.EasingDirection:GetEnumItems() do
		local Values = {}
		local Ok, Message = pcall(function()
			for Step = 0, 10 do
				table.insert(Values, string.format("%.6f", TweenService:GetValue(Step / 10, Style, Direction)))
			end
		end)
		print("curve " .. Style.Name .. " " .. Direction.Name .. " " .. (if Ok then table.concat(Values, " ") else "error " .. P.err(Message)))
	end
end

local Value, Velocity = 0, 0
local Steps = {}
for _ = 1, 5 do
	Value, Velocity = TweenService:SmoothDamp(Value, 10, Velocity, 0.5, nil, 0.1)
	table.insert(Steps, string.format("%.6f/%.6f", Value, Velocity))
end
print("smooth-number " .. table.concat(Steps, " "))
local Clamped, ClampedVelocity = TweenService:SmoothDamp(0, 10, 0, 0.5, 1, 0.1)
print("smooth-max-speed " .. string.format("%.6f %.6f", Clamped, ClampedVelocity))
print("smooth-cframe " .. P.try(function()
	local Frame = TweenService:SmoothDamp(CFrame.identity, CFrame.new(8, 0, 0) * CFrame.Angles(0, math.pi / 2, 0), CFrame.identity, 0.5, nil, 0.1)
	return string.format("%.6f %.6f %.6f", Frame.X, Frame.LookVector.X, Frame.LookVector.Z)
end))
print("smooth-bad-type " .. P.try(function()
	return TweenService:SmoothDamp("a", "b", 0, 0.5)
end))
print("instance-new-tween " .. P.try(function()
	local Tween = Instance.new("Tween")
	return Tween.ClassName .. " " .. Tween.PlaybackState.Name
end))
