-- Axes as Roblox's reference states it (expected/docs_axes.txt names the page): Axes.new() leaves every axis off, each
-- Enum.Axis turns its axis on, each Enum.NormalId turns on its face's axis, and the face properties mirror their axis
-- (Left and Right the X axis, Top and Bottom the Y axis, Back and Front the Z axis)
-- members: Axes.new, Axes.X, Axes.Y, Axes.Z, Axes.Top, Axes.Bottom, Axes.Left, Axes.Right, Axes.Back, Axes.Front
local function Show(Value)
	return string.format(
		"x=%s y=%s z=%s top=%s bottom=%s left=%s right=%s back=%s front=%s",
		tostring(Value.X),
		tostring(Value.Y),
		tostring(Value.Z),
		tostring(Value.Top),
		tostring(Value.Bottom),
		tostring(Value.Left),
		tostring(Value.Right),
		tostring(Value.Back),
		tostring(Value.Front)
	)
end

-- "Calling Axes.new() with no arguments returns an Axes with all properties set to false"
print("none " .. Show(Axes.new()))
-- the page's example: Axes.new(Enum.Axis.X, Enum.Axis.Z) has X true and Y false
print("axis-x-z " .. Show(Axes.new(Enum.Axis.X, Enum.Axis.Z)))
print("axis-y " .. Show(Axes.new(Enum.Axis.Y)))
print("axis-all " .. Show(Axes.new(Enum.Axis.X, Enum.Axis.Y, Enum.Axis.Z)))
-- the page's example: Axes.new(Enum.NormalId.Top, Enum.NormalId.Right) has Y and X true
print("normal-top-right " .. Show(Axes.new(Enum.NormalId.Top, Enum.NormalId.Right)))
-- "Enum.NormalId.Top and Enum.NormalId.Bottom both enable the Y axis"
print("normal-bottom " .. Show(Axes.new(Enum.NormalId.Bottom)))
print("normal-left " .. Show(Axes.new(Enum.NormalId.Left)))
print("normal-front " .. Show(Axes.new(Enum.NormalId.Front)))
print("normal-back " .. Show(Axes.new(Enum.NormalId.Back)))
-- up to 6 values, axes and faces mixed
print("mixed-six " .. Show(Axes.new(Enum.Axis.X, Enum.NormalId.Top, Enum.NormalId.Bottom, Enum.Axis.Y, Enum.NormalId.Left, Enum.Axis.X)))
print("typeof " .. typeof(Axes.new()))
