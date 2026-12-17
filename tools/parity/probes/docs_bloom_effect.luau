-- BloomEffect as Roblox's reference states it (expected/docs_bloom_effect.txt names the page): the type each property
-- holds and the values the page names (a Threshold of 1 and of 0, a Size of 0) written and read back with others
-- not counted (only type, existence, no-error or a read-back): BloomEffect.Intensity, BloomEffect.Size, BloomEffect.Threshold
local E = Instance.new("BloomEffect") :: any
local function F(X)
	return string.format("%.5f", X)
end
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Name in { "Intensity", "Size", "Threshold" } do
	Line("type-" .. Name, function()
		return typeof(E[Name])
	end)
end
-- { property, values }: "If set to 1, only pure white colors will bloom. If set to 0, all colors will bloom"; "a value of
-- 0 will disable the bleed"
for _, Case in { { "Intensity", { 0.5, 2 } }, { "Size", { 0, 24 } }, { "Threshold", { 0, 1, 0.75 } } } do
	for _, Value in Case[2] do
		Line("set-" .. Case[1] .. " " .. P.num(Value), function()
			E[Case[1]] = Value
			return F(E[Case[1]])
		end)
	end
end
