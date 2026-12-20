-- What debug.info gives for getfenv, setfenv and loadstring read as values ("sln", then "a"), as engine_functions.luau asks of the
-- other engine functions. In a probe of its own, as a Studio recording only calls the first two and names no loadstring.
local Cases = {
	{ "getfenv", function() return getfenv end },
	{ "setfenv", function() return setfenv end },
	{ "loadstring", function() return loadstring end },
}
for _, Case in Cases do
	local Ok, Value = pcall(Case[2])
	if not Ok then
		print("info " .. Case[1] .. " error " .. P.err(Value))
	elseif type(Value) ~= "function" then
		print("info " .. Case[1] .. " " .. typeof(Value))
	else
		local Source, Line, Name = debug.info(Value, "sln")
		local Arity, Vararg = debug.info(Value, "a")
		print("info " .. Case[1] .. " " .. tostring(Source) .. " " .. tostring(Line) .. " " .. tostring(Name) .. " a " .. tostring(Arity) .. " " .. tostring(Vararg))
	end
end
