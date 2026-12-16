-- UDim2 as Roblox's reference states it: the constructors' zero defaults, the four-number and two-UDim forms,
-- fromScale and fromOffset, X/Width and Y/Height as synonyms, Lerp from alpha 0 (this value) to 1 (the goal), and
-- addition and subtraction axis by axis
-- members: UDim2.new, UDim2.fromScale, UDim2.fromOffset, UDim2.X, UDim2.Y, UDim2.Width, UDim2.Height, UDim2:Lerp
-- members: UDim2 + UDim2, UDim2 - UDim2
local function Show(Value)
	return P.nums(Value.X.Scale, Value.X.Offset, Value.Y.Scale, Value.Y.Offset)
end

-- "equivalent to UDim2.new(0, 0, 0, 0)"
print("new-defaults " .. Show(UDim2.new()))
print("new-partial " .. Show(UDim2.new(0.5, 10)))
print("new " .. Show(UDim2.new(0.5, 10, 0.25, 20)))
print("new-negative " .. Show(UDim2.new(-1, -5, -0.5, -15)))
-- "The first argument becomes the horizontal dimension ... and the second becomes the vertical dimension"
print("new-udims " .. Show(UDim2.new(UDim.new(0.75, 4), UDim.new(0.125, 8))))
-- "Equivalent to UDim2.new(xScale, 0, yScale, 0)" / "UDim2.new(0, xOffset, 0, yOffset)"
print("from-scale " .. Show(UDim2.fromScale(0.5, 0.25)))
print("from-scale-defaults " .. Show(UDim2.fromScale()))
print("from-offset " .. Show(UDim2.fromOffset(100, 50)))
print("from-offset-defaults " .. Show(UDim2.fromOffset()))
print("from-offset-negative " .. Show(UDim2.fromOffset(-30, 40)))
-- X and Width, Y and Height
local Value = UDim2.new(0.5, 10, 0.25, 20)
print("x " .. P.nums(Value.X.Scale, Value.X.Offset) .. " " .. typeof(Value.X))
print("y " .. P.nums(Value.Y.Scale, Value.Y.Offset) .. " " .. typeof(Value.Y))
print("width " .. P.nums(Value.Width.Scale, Value.Width.Offset) .. " " .. typeof(Value.Width))
print("height " .. P.nums(Value.Height.Scale, Value.Height.Offset) .. " " .. typeof(Value.Height))
-- alpha 0 returns this UDim2, 1 returns goal, each axis interpolated by the fraction alpha
local From, Goal = UDim2.new(0, 0, 0, 0), UDim2.new(1, 100, 0.5, 40)
print("lerp-0 " .. Show(From:Lerp(Goal, 0)))
print("lerp-half " .. Show(From:Lerp(Goal, 0.5)))
print("lerp-quarter " .. Show(From:Lerp(Goal, 0.25)))
print("lerp-1 " .. Show(From:Lerp(Goal, 1)))
print("lerp-down " .. Show(UDim2.new(1, 100, 1, 100):Lerp(UDim2.new(0, 20, 0.5, 60), 0.5)))
-- each scale and offset added (subtracted) on its own
print("add " .. Show(UDim2.new(0.5, 10, 0.25, 20) + UDim2.new(0.25, 5, 0.5, -30)))
print("sub " .. Show(UDim2.new(0.5, 10, 0.25, 20) - UDim2.new(0.25, 5, 0.5, -30)))
print("add-type " .. typeof(UDim2.new() + UDim2.new()))
