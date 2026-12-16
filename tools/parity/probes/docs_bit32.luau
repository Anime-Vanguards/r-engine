-- bit32 as Roblox's reference states it (expected/docs_bit32.txt names the page): the shifts' directions, fills and the
-- identities the page gives for lshift, rshift, bnot, lrotate and rrotate, displacements past 31, negative displacements,
-- the truth tables of band, bor and bxor over several numbers, btest as band(...) ~= 0, byteswap's reversed bytes,
-- countlz and countrz (32 for zero), extract and replace with their default width and the ranges that raise an error
-- members: bit32.arshift, bit32.band, bit32.bnot, bit32.bor, bit32.btest, bit32.bxor, bit32.byteswap, bit32.countlz
-- members: bit32.countrz, bit32.extract, bit32.replace, bit32.lrotate, bit32.lshift, bit32.rrotate, bit32.rshift
local function Raises(Function, ...)
	return tostring(not pcall(Function, ...))
end

-- arshift: vacant bits on the left are copies of the high bit; past 31 gives 0 or 0xFFFFFFFF; negative shifts left
print("arshift-high " .. P.num(bit32.arshift(0x80000000, 1)))
print("arshift-low " .. P.num(bit32.arshift(0x40000000, 1)))
print("arshift-31 " .. P.num(bit32.arshift(0x80000000, 31)))
print("arshift-32-high " .. P.num(bit32.arshift(0x80000000, 32)))
print("arshift-40-low " .. P.num(bit32.arshift(0x7FFFFFFF, 40)))
print("arshift-negative " .. P.num(bit32.arshift(1, -3)))
print("arshift-zero-disp " .. P.num(bit32.arshift(0x12345678, 0)))
-- band, bor, bxor: bit by bit over every number given
print("band " .. P.num(bit32.band(0xFF, 0x0F)))
print("band-three " .. P.num(bit32.band(14, 7, 6)))
print("band-three-none " .. P.num(bit32.band(12, 10, 6)))
print("band-one " .. P.num(bit32.band(0x1234)))
print("bor " .. P.num(bit32.bor(0xF0, 0x0F)))
print("bor-three " .. P.num(bit32.bor(1, 2, 4)))
print("bor-zero " .. P.num(bit32.bor(0, 0)))
print("bxor " .. P.num(bit32.bxor(5, 3)))
print("bxor-three " .. P.num(bit32.bxor(1, 2, 4)))
print("bxor-cancel " .. P.num(bit32.bxor(5, 3, 6)))
print("bxor-self " .. P.num(bit32.bxor(0xABCD, 0xABCD)))
-- "For any integer x, bit32.bnot(x) == (-1 - x) % 2^32"
print("bnot-0 " .. P.num(bit32.bnot(0)))
print("bnot-5 " .. P.num(bit32.bnot(5)))
print("bnot-all " .. P.num(bit32.bnot(0xFFFFFFFF)))
print("bnot-negative " .. P.num(bit32.bnot(-6)))
print("bnot-minus-one " .. P.num(bit32.bnot(-1)))
-- btest: band(...) ~= 0, as a boolean
print("btest-set " .. tostring(bit32.btest(5, 4)))
print("btest-clear " .. tostring(bit32.btest(5, 2)))
print("btest-three-set " .. tostring(bit32.btest(7, 3, 1)))
print("btest-three-clear " .. tostring(bit32.btest(6, 3, 1)))
print("btest-type " .. type(bit32.btest(1, 1)))
-- byteswap: the most significant byte becomes the least significant and so on
print("byteswap " .. P.num(bit32.byteswap(0x12345678)))
print("byteswap-low " .. P.num(bit32.byteswap(0x000000FF)))
print("byteswap-twice " .. P.num(bit32.byteswap(bit32.byteswap(0xDEADBEEF))))
-- countlz and countrz: zero bits from the most (least) significant end, 32 for zero
print("countlz-0 " .. P.num(bit32.countlz(0)))
print("countlz-1 " .. P.num(bit32.countlz(1)))
print("countlz-high " .. P.num(bit32.countlz(0x80000000)))
print("countlz-bit16 " .. P.num(bit32.countlz(0x00010000)))
print("countrz-0 " .. P.num(bit32.countrz(0)))
print("countrz-1 " .. P.num(bit32.countrz(1)))
print("countrz-high " .. P.num(bit32.countrz(0x80000000)))
print("countrz-8 " .. P.num(bit32.countrz(8)))
-- extract: bits field .. field + width - 1, width 1 by default; field in [0, 31], width in [1, 32 - field], else an error
print("extract " .. P.num(bit32.extract(0xF0, 4, 4)))
print("extract-default-width-set " .. P.num(bit32.extract(10, 1)))
print("extract-default-width-clear " .. P.num(bit32.extract(10, 2)))
print("extract-bit31 " .. P.num(bit32.extract(0x80000000, 31)))
print("extract-all " .. P.num(bit32.extract(0xFFFFFFFF, 0, 32)))
print("extract-formula " .. P.num(bit32.extract(0xABCD1234, 8, 12)))
print("extract-field-32-raises " .. Raises(bit32.extract, 1, 32))
print("extract-field-negative-raises " .. Raises(bit32.extract, 1, -1))
print("extract-width-0-raises " .. Raises(bit32.extract, 1, 0, 0))
print("extract-width-past-raises " .. Raises(bit32.extract, 1, 31, 2))
-- replace: the same bits set to v
print("replace " .. P.num(bit32.replace(0, 0xF, 4, 4)))
print("replace-default-width " .. P.num(bit32.replace(0xFF, 0, 0)))
print("replace-bit31 " .. P.num(bit32.replace(0, 1, 31)))
print("replace-middle " .. P.num(bit32.replace(0xFFFFFFFF, 0, 8, 8)))
print("replace-field-32-raises " .. Raises(bit32.replace, 0, 1, 32))
print("replace-width-past-raises " .. Raises(bit32.replace, 0, 1, 30, 3))
-- lrotate and rrotate: rotate(x, disp) == rotate(x, disp % 32); negative displacements rotate the other way
print("lrotate " .. P.num(bit32.lrotate(1, 1)))
print("lrotate-wrap " .. P.num(bit32.lrotate(0x80000000, 1)))
print("lrotate-negative " .. P.num(bit32.lrotate(1, -1)))
print("lrotate-33 " .. P.num(bit32.lrotate(5, 33)))
print("lrotate-32 " .. P.num(bit32.lrotate(5, 32)))
print("lrotate-bytes " .. P.num(bit32.lrotate(0x12345678, 8)))
print("rrotate " .. P.num(bit32.rrotate(2, 1)))
print("rrotate-wrap " .. P.num(bit32.rrotate(1, 1)))
print("rrotate-negative " .. P.num(bit32.rrotate(1, -1)))
print("rrotate-33 " .. P.num(bit32.rrotate(10, 33)))
print("rrotate-bytes " .. P.num(bit32.rrotate(0x12345678, 8)))
-- lshift: (b * 2^disp) % 2^32 for positive disp; past 31 gives zero; negative shifts right
print("lshift " .. P.num(bit32.lshift(1, 3)))
print("lshift-31 " .. P.num(bit32.lshift(1, 31)))
print("lshift-overflow " .. P.num(bit32.lshift(0xFF, 28)))
print("lshift-negative-x " .. P.num(bit32.lshift(-1, 4)))
print("lshift-32 " .. P.num(bit32.lshift(1, 32)))
print("lshift-negative " .. P.num(bit32.lshift(16, -2)))
-- rshift: (b % 2^32 / 2^disp) // 1 for positive disp, a logical shift; past 31 gives zero; negative shifts left
print("rshift " .. P.num(bit32.rshift(100, 3)))
print("rshift-high " .. P.num(bit32.rshift(0x80000000, 31)))
print("rshift-negative-x " .. P.num(bit32.rshift(-1, 28)))
print("rshift-wrapped-x " .. P.num(bit32.rshift(2 ^ 32 + 16, 4)))
print("rshift-32 " .. P.num(bit32.rshift(0xFFFFFFFF, 32)))
print("rshift-negative " .. P.num(bit32.rshift(8, -2)))
