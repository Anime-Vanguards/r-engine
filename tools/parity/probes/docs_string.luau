-- The string library as Roblox's reference states it (expected/docs_string.txt names the page), string.format aside
-- (docs_string_format): byte's defaults and index correction, char's range and its inverse relation to byte, find's
-- init and plain search, gmatch's captures, gsub's three kinds of replacement and its limit, len counting bytes,
-- lower and upper on ASCII letters only, match's captures and init, pack and unpack round trips and the index unpack
-- returns, packsize's refusal of variable lengths, rep, reverse by bytes, split's documented examples and default
-- separator, and sub's index rules
-- members: string.byte, string.char, string.find, string.gmatch, string.gsub, string.len, string.lower, string.match
-- members: string.pack, string.packsize, string.rep, string.reverse, string.split, string.sub, string.unpack, string.upper
local function Values(...)
	local Count = select("#", ...)
	local Parts = { tostring(Count) }
	for Index = 1, Count do
		local Value = select(Index, ...)
		table.insert(Parts, if type(Value) == "string" then "[" .. Value .. "]" else P.num(Value))
	end
	return table.concat(Parts, " ")
end
local function Errors(Function, ...)
	return tostring(not pcall(Function, ...))
end

-- byte: "The default value for i is 1; the default value for j is i", indices corrected as string.sub corrects them,
-- an empty range returns no values (the first number printed is the count of values returned)
local Bytes = string.char(10, 20, 30, 40, 50)
print("byte-default " .. Values(string.byte(Bytes)))
print("byte-i " .. Values(string.byte(Bytes, 2)))
print("byte-range " .. Values(string.byte(Bytes, 2, 4)))
print("byte-negative " .. Values(string.byte(Bytes, -1)) .. " / " .. Values(string.byte(Bytes, -3, -2)))
print("byte-corrected " .. Values(string.byte(Bytes, 0, 2)) .. " / " .. Values(string.byte(Bytes, 4, 100)))
print("byte-empty " .. Values(string.byte(Bytes, 4, 2)) .. " / " .. Values(string.byte("")))
print("byte-limits " .. Values(string.byte(string.char(0, 255, 128), 1, 3)))
-- char: "length equal to the number of arguments"; each in [0, 255], "values outside that range raise an error"
print("char-len " .. P.nums(#string.char(), #string.char(65), #string.char(1, 2, 3), #string.char(0, 0)))
print("char-inverse " .. Values(string.byte(string.char(72, 105, 0, 255), 1, -1)))
print("char-out-of-range " .. Errors(string.char, 256) .. " " .. Errors(string.char, -1) .. " " .. Errors(string.char, 65, 300))
-- find: the start and end of the first match, nil when none; init defaults to 1 and may be negative; plain turns off
-- pattern matching
print("find " .. Values(string.find("hello world", "world")))
print("find-first " .. Values(string.find("abcabc", "bc")))
print("find-none " .. Values(string.find("hello", "xyz")))
print("find-init " .. Values(string.find("abcabc", "abc", 2)) .. " / " .. Values(string.find("abcabc", "abc", -3)))
print("find-plain " .. Values(string.find("a+b(c)", "+", 1, true)) .. " / " .. Values(string.find("a+b(c)", "(c)", 1, true)))
print("find-plain-init " .. Values(string.find("x.x.x", ".", 3, true)))
-- gmatch: "If the pattern has no captures, the whole match is returned on each call"; with capture groups "each call
-- returns the captured substrings as separate values"
local Whole = {}
for Match in string.gmatch("one two one three one", "one") do
	table.insert(Whole, Match)
end
print("gmatch-whole " .. #Whole .. " " .. table.concat(Whole, ","))
local Pairs = {}
for First, Second in string.gmatch("ab ab ab", "(a)(b)") do
	table.insert(Pairs, First .. "+" .. Second)
end
print("gmatch-captures " .. #Pairs .. " " .. table.concat(Pairs, ","))
print("gmatch-type " .. type(string.gmatch("abc", "b")))
-- gsub: a string, a table (the match looked up as a key, replaced "if it exists") or a function; the count second;
-- the optional last argument limits the substitutions
print("gsub-string " .. Values(string.gsub("hello world", "o", "0")))
print("gsub-limit " .. Values(string.gsub("aaaa", "a", "b", 2)))
print("gsub-table " .. Values(string.gsub("cat and cat", "cat", { cat = "lion" })))
print("gsub-table-missing " .. (string.gsub("cat dog", "dog", { cat = "lion" })))
print("gsub-function " .. Values(string.gsub("abcb", "b", function(Match)
	return string.upper(Match)
end)))
print("gsub-none " .. Values(string.gsub("abc", "x", "y")))
-- len: bytes, "An empty string returns 0. Embedded null bytes are included in the count"
print("len " .. P.nums(string.len(""), string.len("abc"), string.len("a\0b"), string.len("\0\0\0\0")))
print("len-bytes " .. P.nums(string.len("\xC3\xA9"), string.len("\xE2\x82\xAC")))
-- lower and upper: A-Z and a-z only, other characters unchanged
print("lower [" .. string.lower("Hello World 123 _!") .. "]")
print("upper [" .. string.upper("Hello World 123 _!") .. "]")
print("case-multibyte " .. tostring(string.lower("\xC3\x89") == "\xC3\x89") .. " " .. tostring(string.upper("\xC3\xA9") == "\xC3\xA9"))
-- match: captures as separate values, else the whole match, nil when none; init defaults to 1, negative counts from the end
print("match-captures " .. Values(string.match("key=value", "(key)=(value)")))
print("match-whole " .. Values(string.match("hello", "ell")))
print("match-none " .. Values(string.match("hello", "xyz")))
print("match-init " .. Values(string.match("abab", "ab", 2)) .. " / " .. Values(string.match("hello", "lo", -2)) .. " / " .. Values(string.match("hello", "he", -2)))
-- unpack: "The values packed into the provided binary string, plus the index of the first unread byte"; the optional
-- third argument is where reading starts
local Packed = string.pack("i4d", 7, 2.5)
local Int, Double, Next = string.unpack("i4d", Packed)
print("unpack-roundtrip " .. P.nums(Int, Double) .. " " .. tostring(Next == #Packed + 1))
local Offset = "XY" .. Packed
Int, Double, Next = string.unpack("i4d", Offset, 3)
print("unpack-readstart " .. P.nums(Int, Double) .. " " .. tostring(Next == #Packed + 3))
-- packsize: "the size in bytes of any string packed with a given description"; "you cannot use s and z"
print("packsize " .. tostring(string.packsize("i4d") == #Packed) .. " " .. tostring(string.packsize("i4i4") == #string.pack("i4i4", 1, 2)))
print("packsize-variable " .. Errors(string.packsize, "s") .. " " .. Errors(string.packsize, "z"))
print("pack-type " .. type(Packed))
-- rep: n copies, empty for zero or negative n
print("rep [" .. string.rep("ab", 3) .. "] [" .. string.rep("x", 1) .. "] [" .. string.rep("x", 0) .. "] [" .. string.rep("x", -2) .. "]")
-- reverse: byte by byte
print("reverse [" .. string.reverse("abc") .. "] [" .. string.reverse("") .. "] [" .. string.reverse("a b") .. "]")
print("reverse-bytes " .. tostring(string.reverse("\xC3\xA9") == "\xA9\xC3"))
-- split: "string.split("abc||def", "|") will return a table with three strings: "abc", "", and "def""; whitespace kept;
-- "By default, the separator character is ,"; a separator can be a series of characters
local function Parts(List)
	local Out = {}
	for _, Part in List do
		table.insert(Out, "[" .. Part .. "]")
	end
	return #List .. " " .. table.concat(Out)
end
print("split-empty-slice " .. Parts(string.split("abc||def", "|")))
print("split-whitespace " .. Parts(string.split("abc _ def", "_")))
print("split-default " .. Parts(string.split("a,b,c")))
print("split-multi " .. Parts(string.split("a--b--c", "--")))
print("split-none " .. Parts(string.split("abc", "|")))
-- sub: i defaults to 1 and j to -1; negative positions count from the end; i below 1 becomes 1, j past the end becomes
-- the length, and an i greater than j gives an empty string
print("sub [" .. string.sub("hello", 2, 4) .. "] [" .. string.sub("hello", 2) .. "]")
-- "The default for i is 1 (the beginning)"
print("sub-default-i " .. P.try(string.sub, "hello"))
print("sub-negative [" .. string.sub("hello", -3) .. "] [" .. string.sub("hello", -3, -2) .. "] [" .. string.sub("hello", 1, -2) .. "]")
print("sub-corrected [" .. string.sub("hello", 0) .. "] [" .. string.sub("hello", -100, 2) .. "] [" .. string.sub("hello", 2, 100) .. "]")
print("sub-empty [" .. string.sub("hello", 4, 2) .. "] [" .. string.sub("hello", 6) .. "] [" .. string.sub("", 1, 1) .. "]")
