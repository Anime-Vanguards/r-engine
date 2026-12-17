-- ColorGradingEffect as Roblox's reference states it (expected/docs_color_grading_effect.txt names the page):
-- TonemapperPreset holds an Enum.TonemapperPreset and takes each of its items
-- not counted (only type, existence, no-error or a read-back): ColorGradingEffect.TonemapperPreset
local E = Instance.new("ColorGradingEffect") :: any
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
Line("type-TonemapperPreset", function()
	return typeof(E.TonemapperPreset)
end)
Line("enum-TonemapperPreset", function()
	return tostring(E.TonemapperPreset.EnumType == Enum.TonemapperPreset)
end)
for _, Name in { "Retro", "Default" } do
	Line("set-TonemapperPreset " .. Name, function()
		E.TonemapperPreset = (Enum.TonemapperPreset :: any)[Name]
		return E.TonemapperPreset.Name
	end)
end
