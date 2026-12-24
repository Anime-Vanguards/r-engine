-- What a MaterialVariant keeps of a write its reference states no limit for, for a Studio recording: EmissiveStrength ("a multiplier to
-- control how strong the emissive contribution is") below 0, far above 1, infinite and not a number; EmissiveTint ("an RGB color")
-- with channels out of 0 to 1; each item of the enums AlphaMode and MaterialPattern take, and what isn't one. Each line writes to a
-- variant that holds another value first, and says what it holds then and how often its Changed event names the property.
-- (Studio 0.751: a strength is at least 0 and each channel of the tint in 0 to 1, on both sides)
-- members: MaterialVariant.EmissiveStrength, MaterialVariant.EmissiveTint
-- not counted (a read-back; what no item has is refused as for any enum property): MaterialVariant.AlphaMode
-- not counted (the same): MaterialVariant.MaterialPattern
local MaterialService = game:GetService("MaterialService")
P.sync()
local function Shown(Value)
	if typeof(Value) == "Color3" then
		return P.f32s(Value.R, Value.G, Value.B)
	elseif typeof(Value) == "EnumItem" then
		return Value.Name
	end
	return P.f32(Value)
end
local function Write(Label, Name, First, Value)
	local Variant = Instance.new("MaterialVariant")
	Variant.Parent = MaterialService
	local Made: any = Variant
	Made[Name] = First
	task.wait()
	local Fired = 0
	Variant.Changed:Connect(function(Changed)
		if Changed == Name then
			Fired += 1
		end
	end)
	local Text = P.try(function()
		Made[Name] = Value
		return "kept"
	end)
	local Held = Shown(Made[Name])
	local Copy: any = Variant:Clone()
	local Copied = Shown(Copy[Name])
	task.wait()
	task.wait()
	print(`{Name} {Label}: {Text}, holds {Held}, a copy {Copied}, Changed {Fired}`)
	Copy:Destroy()
	Variant:Destroy()
end
for _, Value in { 0, -0.5, -3, 1.5, 10, 100, 1e6, math.huge, -math.huge } do
	Write(`{Value} over 2.5`, "EmissiveStrength", 2.5, Value)
end
Write("not a number over 2.5", "EmissiveStrength", 2.5, 0 / 0)
Write("2.5 over 2.5", "EmissiveStrength", 2.5, 2.5)
local Grey = Color3.new(0.25, 0.25, 0.25)
for _, Value in {
	Color3.new(2, 0.5, 0.5),
	Color3.new(0.5, -1, 0.5),
	Color3.new(0.5, 0.5, 100),
	Color3.new(-1, -1, -1),
	Color3.new(math.huge, 0.5, 0.5),
	Color3.new(0.3, 0.6, 0.9),
} do
	Write(`{Shown(Value)} over a grey`, "EmissiveTint", Grey, Value)
end
Write("not a number over a grey", "EmissiveTint", Grey, Color3.new(0 / 0, 0.5, 0.5))
for _, Of in { { "AlphaMode", Enum.AlphaMode }, { "MaterialPattern", Enum.MaterialPattern } } do
	local Name: any, Items: any = Of[1], Of[2]
	local All = Items:GetEnumItems()
	for Index, Item in All do
		Write(`{Item.Name}`, Name, All[Index % #All + 1], Item)
	end
	Write("a name", Name, All[2], All[1].Name)
	Write("a value", Name, All[2], All[1].Value)
	Write("a value no item has", Name, All[2], 99)
end
