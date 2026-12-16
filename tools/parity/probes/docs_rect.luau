-- Rect as Roblox's reference states it: the empty constructor's zero corners and size, the two-Vector2 constructor
-- taking the component-wise minimum and maximum whatever the order, the four-number constructor, and Width and
-- Height as Max - Min (never negative)
-- members: Rect.new, Rect.Min, Rect.Max, Rect.Width, Rect.Height
local function Show(Rectangle)
	return P.nums(Rectangle.Min.X, Rectangle.Min.Y, Rectangle.Max.X, Rectangle.Max.Y)
end

-- "Defaults to (0, 0)" / "Defaults to 0 for a Rect created with no arguments"
local Empty = Rect.new()
print("empty " .. Show(Empty) .. " size " .. P.nums(Empty.Width, Empty.Height))
print("min-type " .. typeof(Empty.Min) .. " max-type " .. typeof(Empty.Max))
local Corners = Rect.new(Vector2.new(1, 2), Vector2.new(5, 8))
print("corners " .. Show(Corners) .. " size " .. P.nums(Corners.Width, Corners.Height))
-- "returns the component-wise minimum of those positions regardless of the order they were passed in"
local Swapped = Rect.new(Vector2.new(5, 8), Vector2.new(1, 2))
print("corners-swapped " .. Show(Swapped) .. " size " .. P.nums(Swapped.Width, Swapped.Height))
local Mixed = Rect.new(Vector2.new(5, 2), Vector2.new(1, 8))
print("corners-mixed " .. Show(Mixed) .. " size " .. P.nums(Mixed.Width, Mixed.Height))
local Negative = Rect.new(Vector2.new(-4, -6), Vector2.new(-1, 3))
print("corners-negative " .. Show(Negative) .. " size " .. P.nums(Negative.Width, Negative.Height))
-- minX, minY as the top-left corner and maxX, maxY as the bottom-right corner
local Numbers = Rect.new(1, 2, 5, 8)
print("numbers " .. Show(Numbers) .. " size " .. P.nums(Numbers.Width, Numbers.Height))
-- Width and Height: "This value is always non-negative because the constructor normalizes the input coordinates"
local NumbersSwapped = Rect.new(5, 8, 1, 2)
print("numbers-swapped-size " .. P.nums(NumbersSwapped.Width, NumbersSwapped.Height))
local Line = Rect.new(Vector2.new(3, 3), Vector2.new(3, 7))
print("zero-width " .. P.nums(Line.Width, Line.Height))
