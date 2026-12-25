-- What an int parameter of a method that yields takes (InsertService:GetFreeDecals' page), as argument_checks.luau asks of the other
-- parameter types: an accepted value is shown by the first argument's error. Then the text of a number, and a thread that cannot
-- yield. In a probe of its own, as a Studio recording names no InsertService. Nothing runs.
local Inserts, Part = game:GetService("InsertService"), Instance.new("Part")
local Values = {
	{ "nil", function() return nil end },
	{ "true", function() return true end },
	{ "5", function() return 5 end },
	{ "0", function() return 0 end },
	{ "-2.5", function() return -2.5 end },
	{ "nan", function() return 0 / 0 end },
	{ "inf", function() return math.huge end },
	{ "2^40", function() return 2 ^ 40 end },
	{ "'x'", function() return "x" end },
	{ "''", function() return "" end },
	{ "'5'", function() return "5" end },
	{ "'5.5'", function() return "5.5" end },
	{ "' 5 '", function() return " 5 " end },
	{ "'1e2'", function() return "1e2" end },
	{ "'0x10'", function() return "0x10" end },
	{ "'true'", function() return "true" end },
	{ "'False'", function() return "False" end },
	{ "{}", function() return {} end },
	{ "{1}", function() return { 1 } end },
	{ "{a=1}", function() return { a = 1 } end },
	{ "{1,a=1}", function() return { 1, a = 1 } end },
	{ "{nil,1}", function() return { nil, 1 } end },
	{ "{[2]=1}", function() return { [2] = 1 } end },
	{ "{[true]=1}", function() return { [true] = 1 } end },
	{ "{Instance}", function() return { Part } end },
	{ "{print}", function() return { print } end },
	{ "{a=print}", function() return { a = print } end },
	{ "function", function() return print end },
	{ "lfunction", function() return function() end end },
	{ "Instance", function() return Part end },
	{ "Vector3", function() return Vector3.one end },
	{ "Vector2", function() return Vector2.one end },
	{ "CFrame", function() return CFrame.identity end },
	{ "EnumItem", function() return Enum.Material.Wood end },
	{ "Enum", function() return Enum.Material end },
	{ "Enums", function() return Enum end },
	{ "Color3", function() return Color3.new() end },
	{ "BrickColor", function() return BrickColor.new(1) end },
	{ "UDim2", function() return UDim2.new() end },
	{ "UDim", function() return UDim.new() end },
	{ "NumberRange", function() return NumberRange.new(1) end },
	{ "NumberSequence", function() return NumberSequence.new(1) end },
	{ "Rect", function() return Rect.new() end },
	{ "Ray", function() return Ray.new() end },
	{ "Region3", function() return Region3.new(Vector3.zero, Vector3.one) end },
	{ "Vector3int16", function() return Vector3int16.new() end },
	{ "Font", function() return Font.fromEnum(Enum.Font.Arial) end },
	{ "TweenInfo", function() return TweenInfo.new() end },
	{ "Content", function() return Content.fromUri("rbxassetid://1") end },
	{ "RaycastParams", function() return RaycastParams.new() end },
	{ "DateTime", function() return DateTime.now() end },
	{ "SharedTable", function() return SharedTable.new() end },
	{ "Random", function() return Random.new() end },
	{ "buffer", function() return buffer.create(1) end },
	{ "thread", function() return coroutine.create(print) end },
	{ "newproxy", function() return newproxy() end },
	{ "handle", function() return InstanceHandle.new(Part) end },
	{ "signal", function() return Part.Changed end },
}
local Groups, Order = {}, {}
for _, Entry in Values do
	local Ok, Message = pcall(Inserts.GetFreeDecals, Inserts, nil, Entry[2]())
	local Result = if Ok then "ran" else tostring(Message)
	if not Groups[Result] then
		Groups[Result] = {}
		table.insert(Order, Result)
	end
	table.insert(Groups[Result], Entry[1])
end
for _, Result in Order do
	print("int yields: " .. Result .. " <- " .. table.concat(Groups[Result], "  "))
end

-- the text of a number (argument_checks.luau has the same texts for the other number types)
for _, Value in { "-5", "+5", "5.", ".5", ".", "-", "+", "e5", "5e", "5e+", "inf", "infx", "Infinity", "nanx", "1e400", "0x", "0xg", "0x.8", "0b1", "5 5", "5x", "x5", "\t5", "5\0", "5\0x", "\0", " ", "1_000", "-0x10", "0x1p4", "0x1p", "0x1P-2z", "- 5", "--5", "1,5" } do
	print(`text {(string.gsub(Value, "[%z\t]", "?"))}: {P.try(Inserts.GetFreeDecals, Inserts, nil, Value)}`)
end
-- where the thread cannot yield
print("still list: " .. P.try(function()
	return setmetatable({}, { __index = function() return Inserts:GetFreeDecals() end }).x
end))
