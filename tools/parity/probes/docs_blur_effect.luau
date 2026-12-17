-- BlurEffect as Roblox's reference states it (expected/docs_blur_effect.txt names the page): Size holds a number (a
-- blur radius in pixels), written and read back
-- not counted (only type, existence, no-error or a read-back): BlurEffect.Size
local E = Instance.new("BlurEffect") :: any
local function Line(Label, Fn)
	local Ok, Value = pcall(Fn)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
Line("type-Size", function()
	return typeof(E.Size)
end)
for _, Value in { 0, 10, 56 } do
	Line("set-Size " .. P.num(Value), function()
		E.Size = Value
		return string.format("%.5f", E.Size)
	end)
end
