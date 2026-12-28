-- gcinfo as Roblox's reference states it (expected/docs_memory_count.txt names the page): "the total memory heap size in kilobytes"
-- members: gcinfo
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
Show("grows", function()
	local Before = gcinfo()
	local Held = {}
	for Index = 1, 64 do
		Held[Index] = string.rep(string.char(Index), 64 * 1024) .. Index
	end
	-- (a collection that ends meanwhile takes what was garbage before the strings out of the count, so it can grow by less than they hold)
	local Gone = gcinfo() - Before
	return `4,096 KB of strings {Gone >= 2000 and Gone < 9000} {#Held}`
end)
