-- How a table that appears many times is copied when BindableEvent:Fire, BindableFunction:Invoke (its arguments and its
-- callback's results), a ValueCurveKey's Value and JSONEncode copy it: once for each place it appears, each receiver a copy
-- of its own, with no limit of its own (the time grows with the values: lua/bindable.rs). Printed: what arrives from one
-- table of 1,000 numbers held 1,000 times and from a tree of `{ t, t }` 17 deep, JSONEncode's length of them and of the same
-- table held 10,000 times (10,000,000 values, past r-engine's own guard on a copy). (A server's stores: table_stores.luau)
local function Fan(Count, Size)
	return table.create(Count, table.create(Size, 1))
end
local function Tree(Depth)
	local Value = {}
	for _ = 1, Depth do
		Value = { Value, Value }
	end
	return Value
end
local function Ring()
	local Value = {}
	Value[1] = Value
	return Value
end
-- what a fan-out arrived as: its length, its last item's length, the numbers in all, and whether its items are tables of their own
local function Shape(Value)
	local Numbers = 0
	for _, Item in Value do
		Numbers += #Item
	end
	return `{#Value} {#Value[#Value]} {Numbers} {Value[1] ~= Value[2]}`
end
local function Tables(Value)
	local Count = 1
	for _, Item in Value do
		Count += Tables(Item)
	end
	return Count
end

local Event = Instance.new("BindableEvent")
local Got = {}
Event.Event:Connect(function(Value)
	table.insert(Got, Value)
end)
Event.Event:Connect(function(Value)
	table.insert(Got, Value)
end)
local function Fired(Value)
	table.clear(Got)
	Event:Fire(Value)
	task.wait()
	return Got[1], Got[2]
end
local First, Second = Fired(Fan(1000, 1000))
print(`fire fan 1000x1000: {Shape(First)}; the two handlers' copies differ {First ~= Second and First[1] ~= Second[1]}`)
print(`fire tree 17: {Tables(Fired(Tree(17)))} tables`)
local Echo = Instance.new("BindableFunction")
Echo.OnInvoke = function(Value)
	return Shape(Value)
end
print("invoke fan 1000x1000 argument: " .. P.try(function() return Echo:Invoke(Fan(1000, 1000)) end))
local Maker = Instance.new("BindableFunction")
Maker.OnInvoke = function()
	return Fan(1000, 1000)
end
print("invoke fan 1000x1000 result: " .. P.try(function() return Shape(Maker:Invoke()) end))
print("key fan 1000x1000: " .. P.try(function() return Shape(ValueCurveKey.new(0, Fan(1000, 1000)).Value) end))
task.wait()

local Http = game:GetService("HttpService")
for _, Case in { { "fan 1000x1000", function() return Fan(1000, 1000) end }, { "tree 17", function() return Tree(17) end }, { "fan 10000x1000", function() return Fan(10000, 1000) end } } do
	print(`json {Case[1]}: ` .. P.try(function() return #Http:JSONEncode(Case[2]()) end))
	task.wait()
end
