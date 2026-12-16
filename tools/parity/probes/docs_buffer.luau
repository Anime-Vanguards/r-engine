-- The buffer library as Roblox's reference states it (expected/docs_buffer.txt names the page): create's zeroed bytes,
-- empty and negative sizes and the 1 GiB limit, fromstring and tostring, len, little-endian integers and floats over their
-- documented ranges, the signed and unsigned readings of the same bytes, 32-bit float rounding (the vector reads and
-- writes are in docs_buffer_vector), readbits' stated equivalences, 0 and out-of-range bit counts and writebits
-- keeping only the low bits, readstring and writestring with count, copy with its defaults and overlap rule, fill, and
-- errors for every access outside the buffer
-- members: buffer.create, buffer.fromstring, buffer.tostring, buffer.len, buffer.readbits, buffer.writebits
-- members: buffer.readi8, buffer.readu8, buffer.readi16, buffer.readu16, buffer.readi32, buffer.readu32, buffer.readf32, buffer.readf64
-- members: buffer.writei8, buffer.writeu8, buffer.writei16, buffer.writeu16, buffer.writei32, buffer.writeu32, buffer.writef32, buffer.writef64
-- members: buffer.readstring, buffer.writestring, buffer.copy, buffer.fill
local function Bytes(B)
	local Out = {}
	for Index = 0, buffer.len(B) - 1 do
		Out[Index + 1] = tostring(buffer.readu8(B, Index))
	end
	return table.concat(Out, " ")
end
local function Errors(Function, ...)
	return tostring(not pcall(Function, ...))
end
local function FromBytes(...)
	local B = buffer.create(select("#", ...))
	for Index = 1, select("#", ...) do
		buffer.writeu8(B, Index - 1, (select(Index, ...)))
	end
	return B
end

-- create: "all bytes initialized to 0"; size 0 makes an empty buffer where every access is out of bounds; a negative
-- size errors; "Size limit is 1 GiB, or 1,073,741,824 bytes"
local Fresh = buffer.create(6)
print("create " .. P.num(buffer.len(Fresh)) .. " " .. Bytes(Fresh))
print("create-type " .. type(Fresh))
local Empty = buffer.create(0)
print("create-empty " .. P.num(buffer.len(Empty)) .. " " .. Errors(buffer.readu8, Empty, 0) .. " " .. Errors(buffer.writeu8, Empty, 0, 1) .. " [" .. buffer.tostring(Empty) .. "]")
print("create-negative " .. Errors(buffer.create, -1))
print("create-over-limit " .. Errors(buffer.create, 1073741825))
-- fromstring: the string's bytes, size = its length; tostring: the data as a string
local Text = buffer.fromstring("hello world")
print("fromstring " .. P.num(buffer.len(Text)) .. " " .. Bytes(buffer.fromstring("\1\2\255")))
print("tostring [" .. buffer.tostring(Text) .. "] " .. tostring(buffer.tostring(buffer.create(3)) == "\0\0\0"))
print("fromstring-empty " .. P.num(buffer.len(buffer.fromstring(""))))
print("fromstring-nul " .. P.num(buffer.len(buffer.fromstring("a\0b"))) .. " " .. tostring(buffer.tostring(buffer.fromstring("a\0b")) == "a\0b"))
-- a copy: writing to the buffer leaves the string alone
local Source = "abc"
local Copy = buffer.fromstring(Source)
buffer.writeu8(Copy, 0, 0x7A)
print("fromstring-copy " .. Source .. " " .. buffer.tostring(Copy))
-- little-endian integers
local B = buffer.create(8)
buffer.writeu16(B, 0, 0x0102)
buffer.writeu32(B, 2, 0x03040506)
print("little-endian " .. Bytes(B))
-- 8-bit: the same byte read signed and unsigned
local Signed = FromBytes(255, 128, 127, 0)
print("readi8 " .. P.nums(buffer.readi8(Signed, 0), buffer.readi8(Signed, 1), buffer.readi8(Signed, 2), buffer.readi8(Signed, 3)))
print("readu8 " .. P.nums(buffer.readu8(Signed, 0), buffer.readu8(Signed, 1), buffer.readu8(Signed, 2), buffer.readu8(Signed, 3)))
-- 16-bit
local Wide = FromBytes(0xFF, 0xFF, 0x00, 0x80, 0xFF, 0x7F)
print("readi16 " .. P.nums(buffer.readi16(Wide, 0), buffer.readi16(Wide, 2), buffer.readi16(Wide, 4)))
print("readu16 " .. P.nums(buffer.readu16(Wide, 0), buffer.readu16(Wide, 2), buffer.readu16(Wide, 4)))
-- 32-bit
local Long = FromBytes(0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x80, 0xFF, 0xFF, 0xFF, 0x7F)
print("readi32 " .. P.nums(buffer.readi32(Long, 0), buffer.readi32(Long, 4), buffer.readi32(Long, 8)))
print("readu32 " .. P.nums(buffer.readu32(Long, 0), buffer.readu32(Long, 4), buffer.readu32(Long, 8)))
-- writes over each documented range, read back
local W = buffer.create(4)
local function Round(Write, Read, Value)
	Write(W, 0, Value)
	return P.num(Read(W, 0))
end
print("i8-range " .. Round(buffer.writei8, buffer.readi8, -128) .. " " .. Round(buffer.writei8, buffer.readi8, 127) .. " " .. Round(buffer.writei8, buffer.readi8, -1))
print("u8-range " .. Round(buffer.writeu8, buffer.readu8, 0) .. " " .. Round(buffer.writeu8, buffer.readu8, 255) .. " " .. Round(buffer.writeu8, buffer.readu8, 200))
print("i16-range " .. Round(buffer.writei16, buffer.readi16, -32768) .. " " .. Round(buffer.writei16, buffer.readi16, 32767) .. " " .. Round(buffer.writei16, buffer.readi16, -2))
print("u16-range " .. Round(buffer.writeu16, buffer.readu16, 0) .. " " .. Round(buffer.writeu16, buffer.readu16, 65535) .. " " .. Round(buffer.writeu16, buffer.readu16, 4660))
print("i32-range " .. Round(buffer.writei32, buffer.readi32, -2147483648) .. " " .. Round(buffer.writei32, buffer.readi32, 2147483647) .. " " .. Round(buffer.writei32, buffer.readi32, -100000))
print("u32-range " .. Round(buffer.writeu32, buffer.readu32, 0) .. " " .. Round(buffer.writeu32, buffer.readu32, 4294967295) .. " " .. Round(buffer.writeu32, buffer.readu32, 3000000000))
-- the bytes a negative write leaves, read the other way
buffer.writei16(W, 0, -2)
print("i16-as-u16 " .. P.num(buffer.readu16(W, 0)) .. " " .. P.nums(buffer.readu8(W, 0), buffer.readu8(W, 1)))
buffer.writei32(W, 0, -1)
print("i32-as-u32 " .. P.num(buffer.readu32(W, 0)))
-- floats: "converting the number into a 32-bit floating-point value"; IEEE 754 single 1.0 is 0x3F800000
local Float = buffer.create(8)
buffer.writef32(Float, 0, 1)
print("f32-bytes " .. Bytes(buffer.fromstring(buffer.readstring(Float, 0, 4))) .. " " .. P.num(buffer.readu32(Float, 0)))
buffer.writeu32(Float, 0, 0xC0200000)
print("f32-from-bits " .. P.num(buffer.readf32(Float, 0)))
local function F32(Value)
	buffer.writef32(Float, 0, Value)
	return P.num(buffer.readf32(Float, 0))
end
print("f32-exact " .. F32(1.5) .. " " .. F32(-0.25) .. " " .. F32(1024) .. " " .. F32(16777216))
-- rounded to single precision: 0.1 becomes 13421773 / 2^27, 16777217 becomes 16777216
print("f32-rounded " .. F32(0.1) .. " " .. F32(16777217))
print("f32-special " .. F32(math.huge) .. " " .. F32(-math.huge) .. " " .. F32(0 / 0))
-- doubles: "a 64-bit floating-point value", so any number reads back unchanged
local function F64(Value)
	buffer.writef64(Float, 0, Value)
	return buffer.readf64(Float, 0)
end
print("f64 " .. tostring(F64(0.1) == 0.1) .. " " .. tostring(F64(math.pi) == math.pi) .. " " .. tostring(F64(-1e300) == -1e300) .. " " .. P.num(F64(16777217)))
print("f64-special " .. P.nums(F64(math.huge), F64(-math.huge), F64(0 / 0)))
buffer.writef64(Float, 0, 1)
print("f64-bytes " .. Bytes(Float))
-- readbits: "readbits(b, 0, 8) is equivalent to readu8(b, 0)", 16 to readu16, 32 to readu32; 24 bits reads 24 bits
local Bits = FromBytes(0x01, 0x02, 0x03, 0x84, 0xFF)
print("readbits-8 " .. P.num(buffer.readbits(Bits, 0, 8)) .. " " .. tostring(buffer.readbits(Bits, 0, 8) == buffer.readu8(Bits, 0)))
print("readbits-16 " .. P.num(buffer.readbits(Bits, 0, 16)) .. " " .. tostring(buffer.readbits(Bits, 0, 16) == buffer.readu16(Bits, 0)))
print("readbits-32 " .. P.num(buffer.readbits(Bits, 0, 32)) .. " " .. tostring(buffer.readbits(Bits, 0, 32) == buffer.readu32(Bits, 0)))
print("readbits-24 " .. P.num(buffer.readbits(Bits, 0, 24)))
-- "reading 0 bits returns 0"; a bit count outside 0 to 32 errors
print("readbits-0 " .. P.num(buffer.readbits(Bits, 0, 0)) .. " " .. P.num(buffer.readbits(Bits, 12, 0)))
print("readbits-count " .. Errors(buffer.readbits, Bits, 0, 33) .. " " .. Errors(buffer.readbits, Bits, 0, -1))
-- the unsigned reading of a full byte offset: bit offset 8 with 8 bits is the second byte, with 32 the four bytes from it
print("readbits-offset " .. P.num(buffer.readbits(Bits, 8, 8)) .. " " .. tostring(buffer.readbits(Bits, 8, 32) == buffer.readu32(Bits, 1)))
-- writebits: value taken as unsigned 32-bit, only the bitCount least significant bits written; 0 bits has no effect
local Out = buffer.create(4)
buffer.writebits(Out, 0, 4, 0xFF)
print("writebits-low " .. Bytes(Out))
buffer.writebits(Out, 8, 8, 0x1AB)
print("writebits-mask " .. Bytes(Out))
buffer.writebits(Out, 0, 32, 0x04030201)
print("writebits-32 " .. Bytes(Out) .. " " .. tostring(buffer.readu32(Out, 0) == 0x04030201))
buffer.writebits(Out, 0, 0, 0xFFFFFFFF)
buffer.writebits(Out, 17, 0, 1)
print("writebits-0 " .. Bytes(Out))
buffer.writebits(Out, 3, 7, 100)
buffer.writebits(Out, 13, 11, 1500)
print("writebits-roundtrip " .. P.nums(buffer.readbits(Out, 3, 7), buffer.readbits(Out, 13, 11)))
print("writebits-count " .. Errors(buffer.writebits, Out, 0, 33, 1) .. " " .. Errors(buffer.writebits, Out, 0, -1, 1))
print("bits-bounds " .. Errors(buffer.readbits, Out, 25, 8) .. " " .. Errors(buffer.writebits, Out, 30, 4, 1) .. " " .. P.num(buffer.readbits(Out, 24, 8)))
-- readstring and writestring
print("readstring [" .. buffer.readstring(Text, 6, 5) .. "] [" .. buffer.readstring(Text, 0, 0) .. "] [" .. buffer.readstring(Text, 0, 11) .. "]")
local Written = buffer.create(6)
buffer.writestring(Written, 1, "abc")
print("writestring " .. Bytes(Written))
-- "If an optional count is specified, only count bytes are taken"; count "cannot be larger than the string length"
buffer.writestring(Written, 0, "xyz", 2)
print("writestring-count [" .. buffer.readstring(Written, 0, 4) .. "]")
print("writestring-count-long " .. Errors(buffer.writestring, Written, 0, "ab", 3))
print("string-bounds " .. Errors(buffer.readstring, Written, 4, 3) .. " " .. Errors(buffer.writestring, Written, 4, "abc") .. " " .. Errors(buffer.readstring, Written, -1, 2))
-- copy: count bytes from source at sourceOffset into target at targetOffset; sourceOffset defaults to 0 and count to the
-- rest of the source
local Target = buffer.create(8)
buffer.copy(Target, 0, buffer.fromstring("abc"))
print("copy-defaults [" .. buffer.readstring(Target, 0, 3) .. "]")
buffer.copy(Target, 4, buffer.fromstring("hello"), 1, 3)
print("copy-range [" .. buffer.readstring(Target, 4, 3) .. "]")
buffer.copy(Target, 3, buffer.fromstring("WXYZ"), 2)
print("copy-offset [" .. buffer.readstring(Target, 3, 2) .. "] " .. Bytes(Target))
-- overlapping copies in one buffer act as if through a temporary buffer
local Same = buffer.fromstring("abcdef")
buffer.copy(Same, 2, Same, 0, 4)
print("copy-overlap-up [" .. buffer.tostring(Same) .. "]")
Same = buffer.fromstring("abcdef")
buffer.copy(Same, 0, Same, 2, 4)
print("copy-overlap-down [" .. buffer.tostring(Same) .. "]")
print("copy-bounds " .. Errors(buffer.copy, buffer.create(2), 0, buffer.fromstring("abc")) .. " " .. Errors(buffer.copy, buffer.create(4), 0, buffer.fromstring("abc"), 2, 2) .. " " .. Errors(buffer.copy, buffer.create(4), 3, buffer.fromstring("ab")))
-- fill: count bytes from offset set to value; count omitted sets every byte after offset
local Filled = buffer.create(6)
buffer.fill(Filled, 1, 9, 2)
print("fill-count " .. Bytes(Filled))
buffer.fill(Filled, 4, 7)
print("fill-rest " .. Bytes(Filled))
buffer.fill(Filled, 0, 255)
print("fill-all " .. Bytes(Filled))
print("fill-bounds " .. Errors(buffer.fill, Filled, 4, 1, 3) .. " " .. Errors(buffer.fill, Filled, 5, 1, 2))
-- "If the bytes that are accessed by any read or write operation are outside the buffer memory, an error is thrown"
local Four = buffer.create(4)
print("bounds-read " .. Errors(buffer.readu8, Four, 4) .. " " .. Errors(buffer.readu16, Four, 3) .. " " .. Errors(buffer.readu32, Four, 1) .. " " .. Errors(buffer.readf64, Four, 0) .. " " .. Errors(buffer.readi8, Four, -1))
print("bounds-write " .. Errors(buffer.writeu8, Four, 4, 0) .. " " .. Errors(buffer.writei16, Four, 3, 0) .. " " .. Errors(buffer.writef32, Four, 1, 0) .. " " .. Errors(buffer.writef64, Four, 0, 0) .. " " .. Errors(buffer.writeu32, Four, -1, 0))
print("bounds-edge " .. P.nums(buffer.readu8(Four, 3), buffer.readu16(Four, 2), buffer.readu32(Four, 0)))
print("bounds-unchanged " .. Bytes(Four))
