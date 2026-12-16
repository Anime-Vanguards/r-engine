-- NumberRange as Roblox's reference states it (expected/docs_number_range.txt names the page): the one-number constructor
-- sets both ends to it, the two-number one sets Min and Max, and both are kept as 32-bit floats
-- members: NumberRange.new, NumberRange.Min, NumberRange.Max
local function Show(Range)
	return P.nums(Range.Min, Range.Max)
end

-- "Returns a new NumberRange with the minimum and maximum set to the value"
print("single " .. Show(NumberRange.new(5)))
print("single-negative " .. Show(NumberRange.new(-2.5)))
print("single-zero " .. Show(NumberRange.new(0)))
print("min-max " .. Show(NumberRange.new(1, 3)))
print("min-max-negative " .. Show(NumberRange.new(-10, -0.25)))
print("min-equals-max " .. Show(NumberRange.new(7, 7)))
-- "stores its Min and Max values as 32-bit floating-point numbers": 0.1 and 2^24 + 1 come back as their float32 values
print("float32-tenth " .. Show(NumberRange.new(0.1)))
print("float32-large " .. Show(NumberRange.new(16777216, 16777217)))
print("typeof " .. typeof(NumberRange.new(1)))
