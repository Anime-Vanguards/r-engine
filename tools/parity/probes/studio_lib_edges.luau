-- Values of the math, string, table and buffer libraries that Roblox's reference leaves open, for a Studio recording:
-- string.format's e, g and c output and f's precision when none is given, %q of a newline and a zero byte; math.frexp(0)'s
-- exponent, math.log and math.sqrt outside their domains; gmatch's empty matches; insert
-- just past the end; and buffer writes of values outside a type's range (wrapped, clamped or truncated).
-- members: string.format, string.gmatch, math.frexp, math.log, math.sqrt, table.insert
-- members: buffer.writeu8, buffer.writei8, buffer.writeu16, buffer.writeu32, buffer.writei32
local function Show(Label, Format, ...)
	print(Label .. " " .. P.try(string.format, Format, ...))
end
Show("format-e", "%e", 329.6)
Show("format-E-precision", "%.3E", 329.6)
Show("format-g-large", "%g", 3e14)
Show("format-G-large", "%G", 3e14)
Show("format-g-small", "%g", 0.0001)
Show("format-g-plain", "%g", 100)
Show("format-hash-g", "%#g", 1.5)
Show("format-c", "%c", 65)
Show("format-f-default", "%f", 1.5)
Show("format-e-hash", "%#.0e", 3)
Show("format-q-newline", "%q", "a\nb")
Show("format-q-zero", "%q", "a\0b")
Show("format-q-cr", "%q", "a\rb")
Show("format-d-fraction", "%d", 1.5)
Show("format-x-negative", "%x", -1)
Show("format-too-few", "%d %d", 1)
print("frexp-zero " .. P.try(math.frexp, 0))
print("log-zero " .. P.try(math.log, 0))
print("log-negative " .. P.try(math.log, -1))
print("sqrt-negative " .. P.try(math.sqrt, -1))
local Empty = 0
for _ in string.gmatch("abc", "") do
	Empty += 1
end
print("gmatch-empty-count " .. Empty)
local Appended = { 1, 2, 3 }
print("insert-end-plus-one " .. P.try(table.insert, Appended, 4, "x") .. " " .. table.concat(Appended, " "))
print("insert-end-plus-two " .. P.try(table.insert, { 1, 2, 3 }, 6, "x"))
print("insert-zero " .. P.try(table.insert, { 1, 2, 3 }, 0, "x"))
local B = buffer.create(4)
local function Write(Label, Function, Value)
	buffer.fill(B, 0, 0)
	local Outcome = P.try(Function, B, 0, Value)
	print(Label .. " " .. Outcome .. " bytes " .. buffer.readu8(B, 0) .. " " .. buffer.readu8(B, 1) .. " " .. buffer.readu8(B, 2) .. " " .. buffer.readu8(B, 3))
end
Write("u8-256", buffer.writeu8, 256)
Write("u8-negative", buffer.writeu8, -1)
Write("u8-fraction", buffer.writeu8, 1.7)
Write("u8-negative-fraction", buffer.writeu8, -1.7)
Write("i8-200", buffer.writei8, 200)
Write("u16-65536", buffer.writeu16, 65537)
Write("u32-2^32", buffer.writeu32, 2 ^ 32 + 5)
Write("i32-2^31", buffer.writei32, 2 ^ 31)
Write("u8-nan", buffer.writeu8, 0 / 0)
Write("u8-huge", buffer.writeu8, math.huge)
