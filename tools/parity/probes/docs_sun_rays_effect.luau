-- SunRaysEffect as Roblox's reference states it (expected/docs_sun_rays_effect.txt names the page): the type each
-- property holds, and Intensity and Spread written and read back inside the 0 to 1 range the page gives
-- not counted (only type, existence, no-error or a read-back): SunRaysEffect.Intensity, SunRaysEffect.Spread
local E = Instance.new("SunRaysEffect") :: any
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Name in { "Intensity", "Spread" } do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
	for _, Value in { 0, 0.5, 1 } do
		Line("set-" .. Name .. " " .. P.num(Value), function()
			E[Name] = Value
			return string.format("%.5f", E[Name])
		end)
	end
end
