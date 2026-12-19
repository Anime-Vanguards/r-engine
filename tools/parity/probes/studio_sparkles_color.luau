-- Sparkles.SparkleColor and the Color its reference page says it "functions identically" to, for a recording: what each reads
-- after a write of the other, over colours inside and outside 0 to 1 (studio_fx_links.luau has one: SparkleColor red reads Color
-- 1.77083337 0 0, Color blue reads SparkleColor 0 0 1), and which of the two fires Changed
-- members: Sparkles.SparkleColor
local function Show(Value)
	return P.f32s(Value.R, Value.G, Value.B)
end
local Sparkles = Instance.new("Sparkles") :: any
print("default sparkle " .. Show(Sparkles.SparkleColor) .. " color " .. Show(Sparkles.Color))
local Fired = {}
Sparkles.Changed:Connect(function(Name)
	table.insert(Fired, Name)
end)
local Colours = {
	Color3.new(1, 0, 0),
	Color3.new(0, 1, 0),
	Color3.new(0.5, 0.25, 0.75),
	Color3.new(0.2, 0.4, 0.6),
	Color3.new(1, 1, 1),
	Color3.new(0, 0, 0),
	Color3.new(2, 0.5, -1),
}
for _, Colour in Colours do
	Sparkles.SparkleColor = Colour
	print("write sparkle " .. Show(Colour) .. " -> sparkle " .. Show(Sparkles.SparkleColor) .. " color " .. Show(Sparkles.Color))
end
for _, Colour in Colours do
	Sparkles.Color = Colour
	print("write color " .. Show(Colour) .. " -> sparkle " .. Show(Sparkles.SparkleColor) .. " color " .. Show(Sparkles.Color))
end
task.wait()
table.sort(Fired)
local Counts, Order = {}, {}
for _, Name in Fired do
	if not Counts[Name] then
		table.insert(Order, Name)
	end
	Counts[Name] = (Counts[Name] or 0) + 1
end
for Index, Name in Order do
	Order[Index] = Name .. " " .. Counts[Name]
end
print("changed " .. table.concat(Order, ", "))
