-- string.format as Roblox's reference states it (expected/docs_string_format.txt names the page): the specifiers whose
-- output the page's table decides (decimal, octal and hexadecimal integers, fixed-point floats, strings, %q's quoting of
-- its own example, %* as tostring, %%), the flags (-, +, space, #, 0), width, and precision (minimum digits for
-- integers, digits after the point for f, most characters for s, a bare period meaning 0, precision 0 writing nothing
-- for the value 0). Every result is printed between brackets so padding shows.
-- members: string.format
local function Show(Label, Format, ...)
	print(Label .. " [" .. string.format(Format, ...) .. "]")
end

-- d or i: decimal; u: decimal; o: octal; x or X: hexadecimal (2042 = 0x7FA, 392 = 0o610)
Show("d", "%d", 321)
Show("d-negative", "%d", -45)
Show("i", "%i", 321)
Show("u", "%u", 3131)
Show("o", "%o", 392)
Show("x", "%x", 2042)
Show("X", "%X", 2042)
Show("x-255", "%x %X", 255, 255)
-- f with a precision: digits after the decimal point
Show("f-2", "%.2f", 3231.1231)
Show("f-4", "%.4f", 3231.1231)
Show("f-negative", "%.3f", -0.5)
-- "If you give a period without a value, the default is 0"
Show("f-bare-period", "%.f", 2.75)
Show("f-0", "%.0f", 2.75)
-- s: the string; precision: "the maximum number of characters to be returned"
Show("s", "%s", "Hello world!")
Show("s-precision", "%.3s", "abcdef")
Show("s-precision-long", "%.10s", "abc")
-- q: between double quotes, with double quotes and backslashes escaped; the page's example output is "print(\"Hi\")"
Show("q-example", "%q", 'print("Hi")')
Show("q-plain", "%q", "abc")
Show("q-backslash", "%q", "a\\b")
-- *: "Equivalent to s but accepts any variable by converting it to a string using tostring()"
print("star-tostring " .. tostring(string.format("%*", 42) == tostring(42)) .. " " .. tostring(string.format("%*", true) == tostring(true)) .. " " .. tostring(string.format("%*", nil) == tostring(nil)) .. " " .. tostring(string.format("%*", 1.5) == tostring(1.5)))
Show("star-string", "%*", "text")
-- %%: the % sign itself
Show("percent", "%%")
Show("percent-mixed", "%d%%", 50)
-- flags
-- "-": left-justify within the width (right justification is the default)
Show("width", "%5d", 42)
Show("width-left", "%-5d", 42)
Show("width-s", "%8s", "abc")
Show("width-s-left", "%-8s", "abc")
-- the width is a minimum: a longer value is not cut
Show("width-short", "%2d", 12345)
-- "+": "Forces a + sign to precede a number. Has no effect on negative numbers."
Show("plus", "%+d", 42)
Show("plus-negative", "%+d", -42)
Show("plus-f", "%+.1f", 1.5)
-- (space): "One blank space is inserted before a positive number, while negative numbers are unaffected"
Show("space", "% d", 42)
Show("space-negative", "% d", -42)
-- "#": 0 (octal) or 0x / 0X (hex) "before values other than zero"; with f, a decimal point even with no digits after it
Show("hash-o", "%#o", 392)
Show("hash-x", "%#x", 2042)
Show("hash-X", "%#X", 2042)
Show("hash-x-zero", "%#x", 0)
Show("hash-f", "%#.0f", 3)
-- "0": "Left-pads the number with zeros instead of empty spaces"
Show("zero-pad", "%05d", 42)
Show("zero-pad-f", "%08.3f", 3.5)
-- precision for integers: "the minimum number of digits ... padded with leading zeros. A precision of 0 means that no
-- character is written for the value 0"
Show("int-precision", "%.5d", 42)
Show("int-precision-x", "%.4x", 255)
Show("int-precision-short", "%.2d", 12345)
Show("int-precision-0-zero", "%.0d", 0)
Show("int-precision-bare-zero", "%.d", 0)
Show("int-precision-0-one", "%.0d", 1)
-- several values in one string, in order
Show("several", "%s=%d (%x)", "n", 255, 255)
