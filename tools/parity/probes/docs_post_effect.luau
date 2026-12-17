-- PostEffect as Roblox's reference states it (expected/docs_post_effect.txt names the pages): every post-processing class
-- the pages name inherits PostEffect, and Enabled, the toggle each inherits, holds a boolean written and read back
-- not counted (only type, existence, no-error or a read-back): PostEffect.Enabled
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, ClassName in
	{ "BloomEffect", "BlurEffect", "ColorCorrectionEffect", "ColorGradingEffect", "SunRaysEffect", "DepthOfFieldEffect" }
do
	local Ok, Effect = pcall(Instance.new, ClassName)
	if not Ok then
		print(ClassName .. " error " .. P.err(Effect))
		continue
	end
	-- each class page: "inherits: PostEffect"
	print(ClassName .. "-isa-PostEffect " .. tostring(Effect:IsA("PostEffect")))
	Line(ClassName .. "-type-Enabled", function()
		return typeof((Effect :: any).Enabled)
	end)
	Line(ClassName .. "-set-Enabled false", function()
		(Effect :: any).Enabled = false
		return tostring((Effect :: any).Enabled)
	end)
	Line(ClassName .. "-set-Enabled true", function()
		(Effect :: any).Enabled = true
		return tostring((Effect :: any).Enabled)
	end)
end
