-- Luau's globals as Roblox's reference states them (expected/docs_lua_globals.txt names the page): _G and _VERSION's types;
-- assert's returned values and default message; error's levels and non-string values; gcinfo a number; getmetatable with
-- no metatable, a metatable, __metatable, and the locked metatables of strings and instances; ipairs' and pairs' three
-- results; newproxy's userdata with and without a metatable; next; pcall's status and results; rawequal, rawget, rawlen and
-- rawset past their metamethods; a missing require-by-string path; select's counts and negative indices; setmetatable's
-- result, removal and lock; tonumber's bases and the strings it refuses; tostring's __tostring; type's ten names; unpack's
-- defaults, ranges and limit; xpcall's handler, its results and the stack it sees
-- members: assert, error, getmetatable, ipairs, newproxy, next, pairs, pcall, rawequal, rawget
-- members: rawlen, rawset, require, select, setmetatable, tonumber, tostring, type, unpack, xpcall
-- not counted (only type, existence, no-error or a read-back): _G, _VERSION, gcinfo
local function Values(...)
	local Parts = table.pack(...)
	for Index = 1, Parts.n do
		local Value = Parts[Index]
		Parts[Index] = if type(Value) == "number" then P.num(Value) else tostring(Value)
	end
	return table.concat(Parts, " ", 1, Parts.n)
end
local function EndsWith(Text, Suffix)
	return string.sub(tostring(Text), -#Suffix) == Suffix
end

-- _G is a table; _VERSION a string
print("G-type " .. type(_G))
print("VERSION-type " .. type(_VERSION))

-- assert: every value passed when the value is neither false nor nil; else an error, "assertion failed!" by default
print("assert-returns " .. Values(assert(1, 2, "three")))
print("assert-zero-passes " .. Values(assert(0)) .. " empty-string " .. tostring(assert("") == ""))
local _, AssertDefault = pcall(assert, false)
print("assert-default-message " .. tostring(EndsWith(AssertDefault, "assertion failed!")))
local _, AssertNil = pcall(assert, nil, "custom text")
print("assert-message " .. tostring(EndsWith(AssertNil, "custom text")))
print("assert-false-raises " .. tostring(not pcall(assert, false, "x")))

-- error: level 1 (the default) gives the position of the error call, 2 that of its caller's call, 0 none
-- (calls go through a table, so no optimization level inlines a function and moves the positions)
local Call = {}
function Call.Thrower(Level)
	if Level == nil then
		error("plain")
	end
	error("leveled", Level)
end
function Call.CallThrower(Level)
	Call.Thrower(Level)
	return nil
end
local CallThrower = Call.CallThrower
print("error-level0 " .. select(2, pcall(error, "no position", 0)))
print("error-level0-function " .. P.err(select(2, pcall(CallThrower, 0))))
print("error-level1-default " .. P.err(select(2, pcall(CallThrower, nil))))
print("error-level1 " .. P.err(select(2, pcall(CallThrower, 1))))
print("error-level2 " .. P.err(select(2, pcall(CallThrower, 2))))
local Thrown = { code = 7 }
print("error-table-value " .. tostring(select(2, pcall(error, Thrown)) == Thrown))

-- gcinfo: the heap size in kilobytes
print("gcinfo " .. type(gcinfo()) .. " " .. tostring(gcinfo() > 0))

-- getmetatable: nil with none; the metatable; __metatable's value; "The metatable is locked" for strings and instances
local Meta = {}
print("getmetatable-none " .. tostring(getmetatable({})))
print("getmetatable-table " .. tostring(getmetatable(setmetatable({}, Meta)) == Meta))
print("getmetatable-field " .. tostring(getmetatable(setmetatable({}, { __metatable = "hidden" }))))
print("getmetatable-string " .. tostring(getmetatable("text")))
print("getmetatable-instance " .. tostring(getmetatable(game)))

-- ipairs: an iterator, the table and 0; index-value pairs in order
local List = { 10, 20, 30 }
local IpairsIterator, IpairsTable, IpairsStart = ipairs(List)
print("ipairs-returns " .. type(IpairsIterator) .. " " .. tostring(IpairsTable == List) .. " " .. P.num(IpairsStart))
local Pairs = {}
for Index, Value in ipairs(List) do
	table.insert(Pairs, Index .. "=" .. Value)
end
print("ipairs " .. table.concat(Pairs, " "))
print("ipairs-step " .. Values(IpairsIterator(List, 0)) .. " / " .. Values(IpairsIterator(List, 2)))

-- newproxy: a userdata to type() and typeof(), with no metatable, or an empty one; __type does not change typeof
local Bare = newproxy()
print("newproxy-type " .. type(Bare) .. " " .. typeof(Bare))
print("newproxy-no-metatable " .. tostring(getmetatable(Bare)))
local WithMeta = newproxy(true)
local ProxyMeta = getmetatable(WithMeta)
print("newproxy-metatable " .. type(ProxyMeta) .. " empty " .. tostring(next(ProxyMeta) == nil))
ProxyMeta.__type = "Custom"
print("newproxy-__type " .. typeof(WithMeta))
print("newproxy-false " .. tostring(getmetatable(newproxy(false))))
print("newproxy-unique " .. tostring(rawequal(newproxy(), newproxy())))

-- next: nil for an empty table; a key and its value; nil after the last key
print("next-empty " .. tostring(next({})))
print("next-first " .. Values(next({ only = 1 })))
print("next-after-last " .. tostring(next({ only = 1 }, "only")))
print("next-array " .. Values(next({ "a" })))

-- pairs: next, the table and nil; every key once
local Dictionary = { a = 1, b = 2, 3 }
local PairsIterator, PairsTable, PairsStart = pairs(Dictionary)
print("pairs-returns " .. tostring(PairsIterator == next) .. " " .. tostring(PairsTable == Dictionary) .. " " .. tostring(PairsStart))
local Sum, Keys = 0, 0
for _, Value in pairs(Dictionary) do
	Sum += Value
	Keys += 1
end
print("pairs-visits " .. P.nums(Keys, Sum))

-- pcall: true and the results, or false and the error message
print("pcall-ok " .. Values(pcall(function(A, B)
	return A + B, A * B
end, 2, 3)))
print("pcall-error " .. Values(pcall(error, "failed", 0)))
print("pcall-no-results " .. P.num(select("#", pcall(function() end))))

-- rawequal: no __eq; different types never equal; numbers and vectors by value, references by identity
local EqMeta = { __eq = function()
	return true
end }
local Left, Right = setmetatable({}, EqMeta), setmetatable({}, EqMeta)
print("rawequal-eq-metamethod " .. tostring(Left == Right) .. " " .. tostring(rawequal(Left, Right)))
print("rawequal-same " .. tostring(rawequal(Left, Left)))
print("rawequal-types " .. tostring(rawequal(1, "1")))
print("rawequal-nil " .. tostring(rawequal(nil, nil)))
print("rawequal-number " .. tostring(rawequal(2, 2)))
print("rawequal-vector " .. tostring(rawequal(vector.create(1, 2, 3), vector.create(1, 2, 3))))
print("rawequal-boolean " .. tostring(rawequal(true, false)))

-- rawget: the table's own value, no __index
local WithIndex = setmetatable({ own = "o" }, { __index = function()
	return "from __index"
end })
print("rawget-missing " .. tostring(rawget(WithIndex, "missing")) .. " indexed " .. WithIndex.missing)
print("rawget-own " .. rawget(WithIndex, "own"))

-- rawlen: no __len; a string's byte count; any other type raises an argument error
local WithLen = setmetatable({ 1, 2, 3 }, { __len = function()
	return 99
end })
print("rawlen-table " .. P.num(rawlen(WithLen)) .. " operator " .. P.num(#WithLen))
print("rawlen-string " .. P.num(rawlen("hello")))
print("rawlen-number-raises " .. tostring(not pcall(rawlen, 5)))

-- rawset: no __newindex; returns the table
local NewIndexCalls = 0
local Guarded = setmetatable({}, { __newindex = function()
	NewIndexCalls += 1
end })
local Returned = rawset(Guarded, "key", "value")
print("rawset-returns-table " .. tostring(Returned == Guarded))
print("rawset-bypasses " .. tostring(Guarded.key) .. " newindex-calls " .. P.num(NewIndexCalls))

-- require-by-string: a module that is not there fails with an error instead of waiting
print("require-missing-raises " .. tostring(not pcall(require, "./DocsProbeModuleThatDoesNotExist")))

-- select: the arguments after index; negative from the end; "#" counts them
print("select-count " .. P.num(select("#", 1, nil, 3)))
print("select-count-none " .. P.num(select("#")))
print("select-index " .. Values(select(2, "a", "b", "c")))
print("select-negative " .. Values(select(-1, "a", "b", "c")))
print("select-negative-two " .. Values(select(-2, "a", "b", "c")))

-- setmetatable: returns the table; nil removes the metatable; a __metatable field makes it raise
local Target = {}
print("setmetatable-returns " .. tostring(setmetatable(Target, Meta) == Target))
setmetatable(Target, nil)
print("setmetatable-nil-removes " .. tostring(getmetatable(Target)))
local Locked = setmetatable({}, { __metatable = "locked" })
print("setmetatable-locked-raises " .. tostring(not pcall(setmetatable, Locked, {})))

-- tonumber: base 10 by default with decimals and exponents; bases 2 to 36 with letters for 10 to 35; "0x" as base 16;
-- nil when it cannot convert, and other bases take unsigned integers only
print("tonumber " .. Values(tonumber("10"), tonumber("3.5"), tonumber("1e3")))
print("tonumber-number " .. Values(tonumber(42)))
print("tonumber-hex-prefix " .. Values(tonumber("0x1F"), tonumber("0x10")))
print("tonumber-base " .. Values(tonumber("ff", 16), tonumber("FF", 16), tonumber("10", 2), tonumber("777", 8)))
print("tonumber-base36 " .. Values(tonumber("z", 36), tonumber("Z", 36), tonumber("zz", 36), tonumber("a", 11)))
print("tonumber-refuses " .. Values(tonumber("abc"), tonumber("8", 8), tonumber("1.5", 16), tonumber("g", 16), tonumber("")))

-- tostring: __tostring's result
print("tostring-metamethod " .. tostring(setmetatable({}, { __tostring = function()
	return "custom text"
end })))
print("tostring-type " .. type(tostring(12)))

-- type: the ten basic type names
print("type " .. table.concat({ type(nil), type(1), type("s"), type(true), type({}), type(vector.create(1, 2, 3)), type(print), type(coroutine.create(function() end)), type(newproxy()), type(buffer.create(1)) }, " "))

-- unpack: list[i] .. list[j], i = 1 and j = #list by default; none when i > j; too large a range raises an error
local Items = { "a", "b", "c" }
print("unpack " .. Values(unpack(Items)))
print("unpack-i " .. Values(unpack(Items, 2)))
print("unpack-range " .. Values(unpack(Items, 2, 3)))
print("unpack-empty-range " .. P.num(select("#", unpack(Items, 3, 2))))
print("unpack-past-end " .. Values(unpack(Items, 2, 5)) .. " count " .. P.num(select("#", unpack(Items, 2, 5))))
print("unpack-too-large-raises " .. tostring(not pcall(unpack, {}, 1, 1e8)))

-- xpcall: true and the results; false and the handler's result, called with the original error object; the handler
-- sees the failing function's stack
print("xpcall-ok " .. Values(xpcall(function(A)
	return A, A * 2
end, function()
	return "unused"
end, 21)))
print("xpcall-error " .. Values(xpcall(function()
	error("boom", 0)
end, function(Message)
	return "handled: " .. Message
end)))
local Original = {}
print("xpcall-error-object " .. tostring(select(2, xpcall(function()
	error(Original)
end, function(Object)
	return Object == Original
end))))
function Call.Failing()
	error("deep", 0)
end
local Failing = Call.Failing
local HandlerSawFailing = false
xpcall(function()
	Call.Failing()
	return nil
end, function()
	for Level = 1, 20 do
		local Function = debug.info(Level, "f")
		if Function == nil then
			break
		elseif Function == Failing then
			HandlerSawFailing = true
		end
	end
end)
print("xpcall-handler-stack " .. tostring(HandlerSawFailing))
