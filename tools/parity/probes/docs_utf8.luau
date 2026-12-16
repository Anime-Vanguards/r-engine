-- utf8 as Roblox's reference states it (expected/docs_utf8.txt names the page): charpattern's exact pattern and its
-- matches, char's byte sequences at each encoding length and with no codepoints, codes' three results, positions,
-- codepoints and error, codepoint's defaults (i = 1, j = i), ranges, negative positions and error, len's defaults, ranges and
-- nil plus the first invalid byte, offset's counting forwards, backwards, from a position, right after the end and past it,
-- graphemes' clusters (a combining mark joins its base) over a whole string and a range, and NFC and NFD normalization
-- members: utf8.charpattern, utf8.char, utf8.codes, utf8.codepoint, utf8.len, utf8.offset, utf8.graphemes
-- members: utf8.nfcnormalize, utf8.nfdnormalize
local function Bytes(Text)
	return table.concat({ string.byte(Text, 1, -1) }, " ")
end
local function Values(...)
	local Parts = table.pack(...)
	for Index = 1, Parts.n do
		Parts[Index] = P.num(Parts[Index])
	end
	return table.concat(Parts, " ", 1, Parts.n)
end
-- "a" (1 byte at 1), "é" U+00E9 (2 bytes at 2), "€" U+20AC (3 bytes at 4): 6 bytes
local S = "a\u{E9}\u{20AC}"

-- charpattern: "[%z\x01-\x7F\xC2-\xF4][\x80-\xBF]*", one match per byte sequence of valid UTF-8
print("charpattern " .. tostring(utf8.charpattern == "[%z\x01-\x7F\xC2-\xF4][\x80-\xBF]*"))
local Matches = {}
for Sequence in string.gmatch(S, utf8.charpattern) do
	table.insert(Matches, #Sequence)
end
print("charpattern-matches " .. table.concat(Matches, " "))

-- char: each codepoint's UTF-8 sequence, concatenated
print("char-ascii " .. utf8.char(72, 105))
print("char-none " .. P.num(#utf8.char()))
print("char-zero " .. Bytes(utf8.char(0)))
print("char-7f " .. Bytes(utf8.char(0x7F)))
print("char-80 " .. Bytes(utf8.char(0x80)))
print("char-7ff " .. Bytes(utf8.char(0x7FF)))
print("char-800 " .. Bytes(utf8.char(0x800)))
print("char-euro " .. Bytes(utf8.char(0x20AC)))
print("char-ffff " .. Bytes(utf8.char(0xFFFF)))
print("char-10000 " .. Bytes(utf8.char(0x10000)))
print("char-max " .. Bytes(utf8.char(0x10FFFF)))
print("char-several " .. tostring(utf8.char(97, 0xE9, 0x20AC) == S))

-- codes: an iterator, the string and 0; each byte position and codepoint; an error at an invalid sequence
local Iterator, State, Control = utf8.codes(S)
print("codes-returns " .. type(Iterator) .. " " .. tostring(State == S) .. " " .. P.num(Control))
local Seen = {}
for Position, Codepoint in utf8.codes(S) do
	table.insert(Seen, Position .. ":" .. Codepoint)
end
print("codes " .. table.concat(Seen, " "))
print("codes-invalid-raises " .. tostring(not pcall(function()
	for _ in utf8.codes("ab\xFF") do
	end
end)))

-- codepoint: i defaults to 1 and j to i; codepoints that start between i and j; negative positions count from the end
print("codepoint-default " .. Values(utf8.codepoint(S)))
print("codepoint-i " .. Values(utf8.codepoint(S, 2)))
print("codepoint-all " .. Values(utf8.codepoint(S, 1, -1)))
print("codepoint-range " .. Values(utf8.codepoint(S, 1, 3)))
print("codepoint-negative " .. Values(utf8.codepoint(S, -3)))
print("codepoint-invalid-raises " .. tostring(not pcall(utf8.codepoint, "\xFF")))

-- len: i defaults to 1 and j to -1; nil plus the position of the first invalid byte
print("len " .. Values(utf8.len(S)))
print("len-empty " .. Values(utf8.len("")))
print("len-from-2 " .. Values(utf8.len(S, 2)))
print("len-range " .. Values(utf8.len(S, 1, 2)))
print("len-from-4 " .. Values(utf8.len(S, 4)))
print("len-negative " .. Values(utf8.len(S, -3)))
print("len-after-end " .. Values(utf8.len(S, 7)))
print("len-invalid " .. Values(utf8.len("ab\xFFcd")))
print("len-truncated " .. Values(utf8.len("\xC3")))
print("len-stray-continuation " .. Values(utf8.len("a\x80")))

-- offset: where the n-th codepoint starts; i is 1 for n >= 0 and #s + 1 for n < 0; right after the end counts, past it is nil
print("offset-1 " .. Values(utf8.offset(S, 1)))
print("offset-2 " .. Values(utf8.offset(S, 2)))
print("offset-3 " .. Values(utf8.offset(S, 3)))
print("offset-after-end " .. Values(utf8.offset(S, 4)))
print("offset-past " .. Values(utf8.offset(S, 5)))
print("offset-last " .. Values(utf8.offset(S, -1)))
print("offset-third-from-end " .. Values(utf8.offset(S, -3)))
print("offset-before-start " .. Values(utf8.offset(S, -4)))
print("offset-from-i " .. Values(utf8.offset(S, 2, 2)))
print("offset-zero " .. Values(utf8.offset(S, 0, 5)))
print("offset-zero-start " .. Values(utf8.offset(S, 0, 4)))

-- graphemes: the first and last byte of each cluster; a combining mark (U+0301) stays with its base letter
local function Clusters(...)
	local Out = {}
	for First, Last in utf8.graphemes(...) do
		table.insert(Out, First .. "-" .. Last)
	end
	return table.concat(Out, " ")
end
print("graphemes " .. Clusters("abc"))
print("graphemes-multibyte " .. Clusters(S))
print("graphemes-combining " .. Clusters("e\u{301}x"))
print("graphemes-range " .. Clusters("abcd", 2, 3))
print("graphemes-negative " .. Clusters("abcd", -2, -1))

-- normalization: NFC composes e + U+0301 into U+00E9, NFD decomposes it; text with nothing to change is unchanged
print("nfc " .. tostring(utf8.nfcnormalize("e\u{301}") == "\u{E9}"))
print("nfc-bytes " .. Bytes(utf8.nfcnormalize("A\u{30A}")))
print("nfd " .. tostring(utf8.nfdnormalize("\u{E9}") == "e\u{301}"))
print("nfd-bytes " .. Bytes(utf8.nfdnormalize("\u{C5}")))
print("nfc-ascii " .. utf8.nfcnormalize("plain"))
print("nfd-ascii " .. utf8.nfdnormalize("plain"))
print("nfc-nfd-roundtrip " .. tostring(utf8.nfcnormalize(utf8.nfdnormalize(S)) == S))
