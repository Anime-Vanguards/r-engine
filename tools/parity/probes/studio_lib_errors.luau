-- The math, string, table and buffer library errors Roblox's reference names without quoting in full (or does not say
-- whether they are raised), for a Studio recording: math.random's empty interval, math.clamp with min above max,
-- string.char out of range, string.sub without i (documented as defaulting to 1), string.rep past the largest string,
-- string.packsize with s or z, table.sort's invalid order function, table.remove past the end, writes to a frozen table,
-- and buffer's negative and too-large sizes, out-of-bounds accesses, bit counts outside 0 to 32 and a writestring count
-- longer than its string. Each line is pcall's outcome (P.try).
-- members: math.random, math.clamp, string.char, string.sub, string.rep, string.packsize, table.sort, table.remove
-- members: table.freeze, table.insert, buffer.create, buffer.readu8, buffer.writeu32, buffer.readstring, buffer.copy
-- members: buffer.fill, buffer.readbits, buffer.writebits, buffer.writestring
print("random-0 " .. P.try(math.random, 0))
print("random-5-1 " .. P.try(math.random, 5, 1))
print("random-negative " .. P.try(math.random, -3))
print("clamp-min-above-max " .. P.try(math.clamp, 5, 10, 0))
print("char-256 " .. P.try(string.char, 256))
print("char-negative " .. P.try(string.char, -1))
print("sub-no-i " .. P.try(string.sub, "hello"))
print("rep-huge " .. P.try(function()
	return #string.rep("x", 2 ^ 40)
end))
print("packsize-s " .. P.try(string.packsize, "s"))
print("packsize-z " .. P.try(string.packsize, "z"))
local Bad = {}
for Index = 1, 64 do
	Bad[Index] = Index
end
print("sort-invalid-order " .. P.try(table.sort, Bad, function()
	return true
end))
print("remove-past-end " .. P.try(table.remove, { 1, 2, 3 }, 10))
print("remove-end-plus-one " .. P.try(table.remove, { 1, 2, 3 }, 4))
print("remove-zero " .. P.try(table.remove, { 1, 2, 3 }, 0))
local Frozen = table.freeze({ 1 })
print("frozen-write " .. P.try(function()
	Frozen.X = 1
end))
print("frozen-insert " .. P.try(table.insert, Frozen, 2))
print("create-negative " .. P.try(buffer.create, -1))
print("create-over-limit " .. P.try(buffer.create, 1073741825))
local Four = buffer.create(4)
print("readu8-past-end " .. P.try(buffer.readu8, Four, 4))
print("readu8-negative " .. P.try(buffer.readu8, Four, -1))
print("writeu32-past-end " .. P.try(buffer.writeu32, Four, 1, 0))
print("readstring-past-end " .. P.try(buffer.readstring, Four, 2, 3))
print("copy-past-end " .. P.try(buffer.copy, Four, 2, buffer.create(4)))
print("fill-past-end " .. P.try(buffer.fill, Four, 2, 0, 3))
print("readbits-33 " .. P.try(buffer.readbits, Four, 0, 33))
print("readbits-past-end " .. P.try(buffer.readbits, Four, 25, 8))
print("writebits-negative-count " .. P.try(buffer.writebits, Four, 0, -1, 0))
print("writestring-count-long " .. P.try(buffer.writestring, Four, 0, "ab", 3))
