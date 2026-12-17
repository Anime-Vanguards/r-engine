-- DepthOfFieldEffect as Roblox's reference states it (expected/docs_depth_of_field_effect.txt names the page): the type
-- each property holds, and values written and read back
-- not counted (only type, existence, no-error or a read-back): DepthOfFieldEffect.FarIntensity, DepthOfFieldEffect.FocusDistance, DepthOfFieldEffect.InFocusRadius, DepthOfFieldEffect.NearIntensity
local E = Instance.new("DepthOfFieldEffect") :: any
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Case in { { "FarIntensity", 0.5 }, { "FocusDistance", 20 }, { "InFocusRadius", 10 }, { "NearIntensity", 0.25 } } do
	Line("type-" .. Case[1], function()
		return typeof(E[Case[1]])
	end)
	Line("set-" .. Case[1], function()
		E[Case[1]] = Case[2]
		return string.format("%.5f", E[Case[1]])
	end)
end
