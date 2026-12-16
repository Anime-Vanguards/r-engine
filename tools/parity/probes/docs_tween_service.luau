-- TweenService as Roblox's reference states it (expected/docs_tween_service.txt names the pages): GetValue's clamping of
-- alpha to [0, 1], Linear's constant speed in every direction, the power styles' curves (Quad, Cubic, Quart, Quint are
-- "based on quadratic / cubic / quartic / quintic interpolation", Out the style "applied in a reverse direction"), every
-- style ending at the target, the error for Bezier and Spring, and SmoothDamp's tuple: a value at rest on its target stays
-- there, a value away from it moves toward it, for each supported type
-- members: TweenService:GetValue, TweenService:SmoothDamp, TweenService:Create
local TweenService = game:GetService("TweenService")
local In, Out, InOut = Enum.EasingDirection.In, Enum.EasingDirection.Out, Enum.EasingDirection.InOut
local function Value(Alpha, Style, Direction)
	return string.format("%.5f", TweenService:GetValue(Alpha, Style, Direction))
end

-- "Moves at a constant speed": the alpha itself, whichever direction
print("linear-in " .. Value(0.25, Enum.EasingStyle.Linear, In))
print("linear-out " .. Value(0.25, Enum.EasingStyle.Linear, Out))
print("linear-inout " .. Value(0.75, Enum.EasingStyle.Linear, InOut))
-- "The provided alpha value will be clamped between 0 and 1"
print("clamp-below " .. Value(-1, Enum.EasingStyle.Linear, In))
print("clamp-above " .. Value(2, Enum.EasingStyle.Linear, In))
print("clamp-below-quad " .. tostring(TweenService:GetValue(-5, Enum.EasingStyle.Quad, In) == TweenService:GetValue(0, Enum.EasingStyle.Quad, In)))
print("clamp-above-back " .. tostring(TweenService:GetValue(7, Enum.EasingStyle.Back, Out) == TweenService:GetValue(1, Enum.EasingStyle.Back, Out)))
print("clamp-above-elastic " .. tostring(TweenService:GetValue(1.5, Enum.EasingStyle.Elastic, InOut) == TweenService:GetValue(1, Enum.EasingStyle.Elastic, InOut)))
-- quadratic, cubic, quartic and quintic interpolation (In): alpha^2, ^3, ^4, ^5
print("quad-in " .. Value(0.5, Enum.EasingStyle.Quad, In))
print("cubic-in " .. Value(0.5, Enum.EasingStyle.Cubic, In))
print("quart-in " .. Value(0.5, Enum.EasingStyle.Quart, In))
print("quint-in " .. Value(0.5, Enum.EasingStyle.Quint, In))
print("quad-in-quarter " .. Value(0.25, Enum.EasingStyle.Quad, In))
-- Out: "The easing style is applied in a reverse direction": 1 - In(1 - alpha)
print("quad-out " .. Value(0.5, Enum.EasingStyle.Quad, Out))
print("cubic-out " .. Value(0.5, Enum.EasingStyle.Cubic, Out))
print("quad-out-quarter " .. Value(0.25, Enum.EasingStyle.Quad, Out))
-- InOut: "applied forward for the first half and in reverse for the second half": the halves meet at 0.5
print("quad-inout-half " .. Value(0.5, Enum.EasingStyle.Quad, InOut))
print("cubic-inout-half " .. Value(0.5, Enum.EasingStyle.Cubic, InOut))
print("linear-inout-half " .. Value(0.5, Enum.EasingStyle.Linear, InOut))
-- the power styles start at 0 (In)
print("quad-in-start " .. Value(0, Enum.EasingStyle.Quad, In))
print("quint-in-start " .. Value(0, Enum.EasingStyle.Quint, In))
-- every style reaches the target at the end of the tween (Back "backs into place", Bounce and Elastic settle on it;
-- Exponential left out: the page does not say where it starts)
local Ends = {}
for _, Style in { "Linear", "Sine", "Back", "Quad", "Quart", "Quint", "Bounce", "Elastic", "Circular", "Cubic" } do
	for _, Direction in { In, Out, InOut } do
		table.insert(Ends, Value(1, Enum.EasingStyle[Style], Direction))
	end
end
print("ends " .. table.concat(Ends, " "))
-- "This method raises an error if easingStyle is Enum.EasingStyle.Bezier or Enum.EasingStyle.Spring"
print("bezier-ok " .. tostring((pcall(function()
	return TweenService:GetValue(0.5, Enum.EasingStyle.Bezier, In)
end))))
print("spring-ok " .. tostring((pcall(function()
	return TweenService:GetValue(0.5, Enum.EasingStyle.Spring, In)
end))))
-- the return is a float
print("type " .. type(TweenService:GetValue(0.3, Enum.EasingStyle.Sine, In)))

-- SmoothDamp "Returns a tuple with (newValue, newVelocity)"; a critically damped spring at rest on its target stays there
local Count = select("#", TweenService:SmoothDamp(5, 5, 0, 0.3, nil, 0.1))
print("smooth-count " .. Count)
local Rest, RestVelocity = TweenService:SmoothDamp(5, 5, 0, 0.3, nil, 0.1)
print("smooth-rest " .. string.format("%.5f", Rest) .. " still " .. tostring(math.abs(RestVelocity) < 1e-9))
-- it approaches the target without passing it in one step from rest, and its velocity points at the target
local Moved, MovedVelocity = TweenService:SmoothDamp(0, 10, 0, 1, nil, 0.1)
print("smooth-toward " .. tostring(Moved > 0 and Moved < 10) .. " " .. tostring(MovedVelocity > 0))
local Down, DownVelocity = TweenService:SmoothDamp(10, 0, 0, 1, nil, 0.1)
print("smooth-down " .. tostring(Down < 10 and Down > 0) .. " " .. tostring(DownVelocity < 0))
-- "Supports number, Vector2, Vector3, and CFrame"
local V2, V2Velocity = TweenService:SmoothDamp(Vector2.zero, Vector2.new(4, 0), Vector2.zero, 0.5, nil, 0.1)
print("smooth-vector2 " .. typeof(V2) .. " " .. typeof(V2Velocity) .. " " .. tostring(V2.X > 0 and V2.X < 4))
local V3, V3Velocity = TweenService:SmoothDamp(Vector3.zero, Vector3.new(0, 0, 6), Vector3.zero, 0.5, nil, 0.1)
print("smooth-vector3 " .. typeof(V3) .. " " .. typeof(V3Velocity) .. " " .. tostring(V3.Z > 0 and V3.Z < 6))
print("smooth-cframe " .. P.try(function()
	local Frame, FrameVelocity = TweenService:SmoothDamp(CFrame.identity, CFrame.new(8, 0, 0), CFrame.identity, 0.5, nil, 0.1)
	return typeof(Frame) .. " " .. typeof(FrameVelocity) .. " " .. tostring(Frame.X > 0 and Frame.X < 8)
end))
local RestV3 = TweenService:SmoothDamp(Vector3.new(1, 2, 3), Vector3.new(1, 2, 3), Vector3.zero, 0.3, nil, 0.1)
print("smooth-rest-vector3 " .. string.format("%.5f %.5f %.5f", RestV3.X, RestV3.Y, RestV3.Z))

-- Create returns a Tween for the given instance
local Holder = Instance.new("NumberValue")
local Made = TweenService:Create(Holder, TweenInfo.new(1), { Value = 1 })
print("create " .. typeof(Made) .. " " .. Made.ClassName .. " " .. tostring(Made.Instance == Holder))
