-- UDim as Roblox's reference states it: the constructor's zero defaults, Scale and Offset as given, Offset stored as
-- an integer, read-only components, and addition and subtraction component by component
-- members: UDim.new, UDim.Scale, UDim.Offset, UDim + UDim, UDim - UDim
local function Show(Value)
	return P.nums(Value.Scale, Value.Offset)
end

-- "calling UDim.new() with no arguments produces a UDim equivalent to UDim.new(0, 0)"
print("new-defaults " .. Show(UDim.new()))
print("new-scale-only " .. Show(UDim.new(0.5)))
print("new " .. Show(UDim.new(0.5, 10)))
print("new-negative " .. Show(UDim.new(-0.25, -20)))
-- "The offset is stored as an integer"
local Fractional = UDim.new(0, 7.5)
print("offset-integer " .. tostring(Fractional.Offset % 1 == 0))
-- "This property is read-only"
local Value = UDim.new(0.5, 10)
print("scale-read-only " .. tostring(not pcall(function()
	(Value :: any).Scale = 1
end)) .. " " .. Show(Value))
print("offset-read-only " .. tostring(not pcall(function()
	(Value :: any).Offset = 1
end)) .. " " .. Show(Value))
-- UDim.new(a.Scale + b.Scale, a.Offset + b.Offset) and UDim.new(a.Scale - b.Scale, a.Offset - b.Offset)
print("add " .. Show(UDim.new(0.5, 10) + UDim.new(0.25, 5)))
print("add-negative " .. Show(UDim.new(0.5, 10) + UDim.new(-1, -30)))
print("sub " .. Show(UDim.new(0.5, 10) - UDim.new(0.25, 5)))
print("sub-below-zero " .. Show(UDim.new(0.25, 5) - UDim.new(0.5, 10)))
print("add-type " .. typeof(UDim.new(1, 2) + UDim.new(3, 4)))
