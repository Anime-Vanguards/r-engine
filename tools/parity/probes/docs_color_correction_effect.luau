-- ColorCorrectionEffect as Roblox's reference states it (expected/docs_color_correction_effect.txt names the page): the
-- type each property holds and the values the page names (Brightness -1 and 1, Saturation -1 and above 1, Contrast below
-- and above 0, a red TintColor) written and read back
-- not counted (only type, existence, no-error or a read-back): ColorCorrectionEffect.Brightness, ColorCorrectionEffect.Contrast, ColorCorrectionEffect.Saturation, ColorCorrectionEffect.TintColor
local E = Instance.new("ColorCorrectionEffect") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Name in { "Brightness", "Contrast", "Saturation", "TintColor" } do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
end
for _, Case in { { "Brightness", { -1, 1, 0.25 } }, { "Contrast", { -0.5, 0.5 } }, { "Saturation", { -1, 2, 0.5 } } } do
	for _, Value in Case[2] do
		Line("set-" .. Case[1] .. " " .. P.num(Value), function()
			E[Case[1]] = Value
			return F(E[Case[1]])
		end)
	end
end
-- "changing this to [255, 0, 0] (red)"
Line("set-TintColor", function()
	E.TintColor = Color3.fromRGB(255, 0, 0)
	local Color = E.TintColor
	return string.format("%d %d %d", math.round(Color.R * 255), math.round(Color.G * 255), math.round(Color.B * 255))
end)
