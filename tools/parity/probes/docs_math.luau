-- The math library as Roblox's reference states it (expected/docs_math.txt names the page): the constants and what the
-- page says about math.huge and math.nan, each function on inputs whose result follows exactly from its description
-- (ranges of the inverse trigonometric functions, the quadrant rule of atan2, rounding directions, fmod's quotient toward
-- zero, frexp's mantissa range, lerp's and map's formulas, round's ties away from zero), noise's stated example values,
-- default arguments and period, and random's ranges, empty-interval error and seed rule
-- members: math.e, math.huge, math.nan, math.phi, math.pi, math.sqrt2, math.tau
-- members: math.abs, math.acos, math.asin, math.atan, math.atan2, math.ceil, math.clamp, math.cos, math.cosh, math.deg
-- members: math.exp, math.floor, math.fmod, math.frexp, math.isfinite, math.isinf, math.isnan, math.ldexp, math.lerp
-- members: math.log, math.log10, math.map, math.max, math.min, math.modf, math.noise, math.pow, math.rad, math.random
-- members: math.randomseed, math.round, math.sign, math.sin, math.sinh, math.sqrt, math.tan, math.tanh
local function F(X)
	-- rounded to 5 decimals; + 0 turns a -0 (which the page does not decide) into 0
	return string.format("%.5f", X + 0)
end

-- constants
print("pi " .. F(math.pi))
print("e " .. F(math.e))
-- the golden ratio, (1 + sqrt 5) / 2
print("phi " .. F(math.phi))
print("sqrt2 " .. F(math.sqrt2))
-- "defined as 2 * math.pi"
print("tau " .. F(math.tau) .. " " .. tostring(math.tau == 2 * math.pi))
-- "larger than or equal to any other numerical value ... Dividing a positive number by zero yields this same value"
print("huge " .. P.num(math.huge))
print("huge-ge " .. tostring(math.huge >= 1.7976931348623157e308) .. " " .. tostring(math.huge >= math.huge))
local Zero = 0
print("huge-div-zero " .. tostring(1 / Zero == math.huge) .. " " .. tostring(5.5 / Zero == math.huge))
-- "Comparing directly to math.nan will always return false; use math.isnan() instead"
print("nan " .. P.num(math.nan))
print("nan-eq " .. tostring(math.nan == math.nan) .. " " .. tostring(math.nan == 1))
print("nan-isnan " .. tostring(math.isnan(math.nan)))

-- abs
print("abs " .. P.nums(math.abs(-5), math.abs(3.5), math.abs(-0.25), math.abs(-math.huge)))
-- acos: "in the range [0, pi]"
print("acos " .. F(math.acos(1)) .. " " .. F(math.acos(0)) .. " " .. F(math.acos(-1)) .. " " .. F(math.acos(0.5)))
-- asin: "in the range [-pi/2, pi/2]"
print("asin " .. F(math.asin(1)) .. " " .. F(math.asin(-1)) .. " " .. F(math.asin(0.5)))
-- atan: "in the range [-pi/2, pi/2]"
print("atan " .. F(math.atan(1)) .. " " .. F(math.atan(-1)) .. " " .. F(math.atan(math.huge)) .. " " .. F(math.atan(-math.huge)))
-- atan2: "using the signs of both parameters to find the quadrant ... handles correctly the case of x being zero"
print("atan2-q1 " .. F(math.atan2(1, 1)))
print("atan2-q2 " .. F(math.atan2(1, -1)))
print("atan2-q3 " .. F(math.atan2(-1, -1)))
print("atan2-q4 " .. F(math.atan2(-1, 1)))
print("atan2-x-zero " .. F(math.atan2(1, 0)) .. " " .. F(math.atan2(-1, 0)))
print("atan2-scale " .. F(math.atan2(10, 10)) .. " " .. F(math.atan2(3, -3)))
-- ceil: the smallest integer >= x
print("ceil " .. P.nums(math.ceil(2.1), math.ceil(-2.9), math.ceil(5), math.ceil(0.0001)))
-- clamp: inclusive on both ends
print("clamp " .. P.nums(math.clamp(5, 0, 10), math.clamp(-3, 0, 10), math.clamp(15, 0, 10)))
print("clamp-ends " .. P.nums(math.clamp(0, 0, 10), math.clamp(10, 0, 10), math.clamp(2, 2, 2), math.clamp(-1.5, -2, -1)))
-- cos, sin, tan in radians
print("cos " .. F(math.cos(0)) .. " " .. F(math.cos(math.pi)) .. " " .. F(math.cos(math.pi / 3)))
print("sin " .. F(math.sin(math.pi / 2)) .. " " .. F(math.sin(-math.pi / 2)) .. " " .. F(math.sin(math.pi / 6)))
print("tan " .. F(math.tan(math.pi / 4)) .. " " .. F(math.tan(-math.pi / 4)))
-- hyperbolic: cosh 1 = (e + 1/e) / 2, sinh 1 = (e - 1/e) / 2, tanh 1 = sinh 1 / cosh 1
print("cosh " .. F(math.cosh(0)) .. " " .. F(math.cosh(1)))
print("sinh " .. F(math.sinh(1)) .. " " .. F(math.sinh(-1)))
print("tanh " .. F(math.tanh(1)) .. " " .. F(math.tanh(-1)))
-- deg and rad
print("deg " .. F(math.deg(math.pi)) .. " " .. F(math.deg(math.pi / 2)) .. " " .. F(math.deg(-math.pi)))
print("rad " .. F(math.rad(180)) .. " " .. F(math.rad(90)) .. " " .. F(math.rad(-360)))
-- exp: e^x
print("exp " .. F(math.exp(0)) .. " " .. F(math.exp(1)) .. " " .. F(math.exp(2)))
-- floor: the largest integer <= x
print("floor " .. P.nums(math.floor(2.9), math.floor(-2.1), math.floor(7), math.floor(-0.0001)))
-- fmod: "the remainder of the division of x by y that rounds the quotient towards zero"
print("fmod " .. P.nums(math.fmod(7, 3), math.fmod(-7, 3), math.fmod(7, -3), math.fmod(-7, -3), math.fmod(5.5, 2)))
-- frexp: x = m * 2^e, |m| in [0.5, 1), m zero when x is zero
print("frexp-8 " .. P.nums(math.frexp(8)))
print("frexp-1 " .. P.nums(math.frexp(1)))
print("frexp-neg " .. P.nums(math.frexp(-3)))
print("frexp-small " .. P.nums(math.frexp(0.75)))
print("frexp-fraction " .. P.nums(math.frexp(0.125)))
print("frexp-zero-m " .. P.num((math.frexp(0)) + 0))
-- isfinite, isinf, isnan
print("isfinite " .. tostring(math.isfinite(1)) .. " " .. tostring(math.isfinite(math.huge)) .. " " .. tostring(math.isfinite(-math.huge)) .. " " .. tostring(math.isfinite(math.nan)))
print("isinf " .. tostring(math.isinf(math.huge)) .. " " .. tostring(math.isinf(-math.huge)) .. " " .. tostring(math.isinf(1)) .. " " .. tostring(math.isinf(math.nan)))
print("isnan " .. tostring(math.isnan(1)) .. " " .. tostring(math.isnan(math.huge)) .. " " .. tostring(math.isnan(0)))
-- ldexp: x * 2^e
print("ldexp " .. P.nums(math.ldexp(0.5, 4), math.ldexp(3, -1), math.ldexp(1, 10), math.ldexp(-0.75, 2)))
-- lerp: a + (b - a) * t, t outside [0, 1] allowed
print("lerp " .. P.nums(math.lerp(0, 10, 0.5), math.lerp(2, 4, 0), math.lerp(2, 4, 1), math.lerp(10, 0, 0.25)))
print("lerp-outside " .. P.nums(math.lerp(0, 10, 2), math.lerp(0, 10, -0.5)))
-- log: natural by default, any base given
print("log " .. F(math.log(1)) .. " " .. F(math.log(math.e)) .. " " .. F(math.log(math.exp(3))))
print("log-base " .. F(math.log(8, 2)) .. " " .. F(math.log(100, 10)) .. " " .. F(math.log(81, 3)) .. " " .. F(math.log(0.25, 2)))
print("log10 " .. F(math.log10(1000)) .. " " .. F(math.log10(1)) .. " " .. F(math.log10(0.01)))
-- map: x's relative position in [inmin, inmax] applied to [outmin, outmax]
print("map " .. F(math.map(5, 0, 10, 0, 100)) .. " " .. F(math.map(0, 0, 10, 0, 100)) .. " " .. F(math.map(10, 0, 10, 0, 100)))
print("map-offset " .. F(math.map(2, 0, 10, 100, 200)) .. " " .. F(math.map(15, 10, 20, -1, 1)))
print("map-reversed " .. F(math.map(2.5, 0, 10, 100, 0)))
-- max and min over all arguments
print("max " .. P.nums(math.max(1, 5, 3), math.max(-2), math.max(-1, -7), math.max(2, math.huge, 3)))
print("min " .. P.nums(math.min(1, 5, 3), math.min(-2), math.min(-1, -7), math.min(2, -math.huge, 3)))
-- modf: the integral part and the fractional part
print("modf " .. P.nums(math.modf(3.75)))
print("modf-neg " .. P.nums(math.modf(-3.75)))
print("modf-int-part " .. P.num(math.modf(5)) .. " " .. P.num((select(2, math.modf(5))) + 0))
-- noise: "math.noise(1.158, 5.723) will always return 0.48397532105446 (to 14 digits) and math.noise(1.158, 6) will
-- always return 0.15315161645412"
print("noise-example " .. string.format("%.14g", math.noise(1.158, 5.723)))
print("noise-example-2 " .. string.format("%.14g", math.noise(1.158, 6)))
-- "If you leave arguments out, they will be interpreted as zero"
print("noise-defaults " .. tostring(math.noise(1.158) == math.noise(1.158, 0, 0)) .. " " .. tostring(math.noise(1.158, 5.723) == math.noise(1.158, 5.723, 0)))
-- "If x, y, and z are all integers, the return value will be 0"
print("noise-integers " .. P.nums(math.noise(1, 2, 3) + 0, math.noise(0) + 0, math.noise(-4, 7) + 0, math.noise(100, -3, 12) + 0))
-- "The noise repeats with a period of 256 on each axis ... apart from a small rounding error": the stated
-- 0.48397532105446 to 3 decimals (0.48397532 sits next to a 5-decimal rounding boundary)
local function F3(X)
	return string.format("%.3f", X)
end
print("noise-period " .. F3(math.noise(1.158 + 256, 5.723)) .. " " .. F3(math.noise(1.158, 5.723 + 256)) .. " " .. F3(math.noise(1.158, 5.723, 256)))
-- pow: x^y, the same as the expression x^y
print("pow " .. P.nums(math.pow(2, 10), math.pow(9, 0.5), math.pow(2, -1), math.pow(5, 0)))
print("pow-operator " .. tostring(math.pow(3, 4) == 3 ^ 4) .. " " .. tostring(math.pow(1.5, 2) == 1.5 ^ 2))
-- random: [0, 1) with no arguments; [1, m] with one; [m, n] with two; integers
math.randomseed(12345)
local RealOk, OneOk, TwoOk, Seen = true, true, true, {}
for _ = 1, 2000 do
	local Real = math.random()
	if not (Real >= 0 and Real < 1) then
		RealOk = false
	end
	local One = math.random(6)
	if not (One >= 1 and One <= 6 and One == math.floor(One)) then
		OneOk = false
	end
	Seen[One] = true
	local Two = math.random(-3, 2)
	if not (Two >= -3 and Two <= 2 and Two == math.floor(Two)) then
		TwoOk = false
	end
end
print("random-real-range " .. tostring(RealOk))
print("random-m-range " .. tostring(OneOk) .. " " .. tostring(Seen[1] == true and Seen[6] == true))
print("random-mn-range " .. tostring(TwoOk))
-- a range holding one integer can only return it
print("random-single " .. P.nums(math.random(1), math.random(5, 5), math.random(-2, -2)))
-- "If the range contains no integers, such as math.random(0) or math.random(5, 1), the function raises an
-- "interval is empty" error"
local function EmptyError(...)
	local Ok, Message = pcall(math.random, ...)
	return tostring(not Ok and string.find(tostring(Message), "interval is empty", 1, true) ~= nil)
end
print("random-empty " .. EmptyError(0) .. " " .. EmptyError(5, 1) .. " " .. EmptyError(-3))
-- randomseed: "equal seeds produce equal sequences of numbers"
local function Sequence(Seed)
	math.randomseed(Seed)
	local Out = {}
	for Index = 1, 8 do
		Out[Index] = math.random(1, 1000000)
	end
	Out[9] = math.random()
	return Out
end
local A, B = Sequence(42), Sequence(42)
local Same = true
for Index = 1, 9 do
	if A[Index] ~= B[Index] then
		Same = false
	end
end
print("randomseed-equal " .. tostring(Same))
-- round: "5.8 returns 6"; ".5 ... rounds away from zero"
print("round " .. P.nums(math.round(5.8), math.round(1.4), math.round(-1.4), math.round(-5.8)))
print("round-half " .. P.nums(math.round(0.5), math.round(-0.5), math.round(2.5), math.round(-2.5), math.round(1.5)))
-- sign: -1, 0 or 1
print("sign " .. P.nums(math.sign(-3), math.sign(0), math.sign(7), math.sign(-0.001), math.sign(math.huge), math.sign(-math.huge)))
-- sqrt, the same as x^0.5
print("sqrt " .. P.nums(math.sqrt(16), math.sqrt(0.25), math.sqrt(1)) .. " " .. F(math.sqrt(2)))
print("sqrt-pow " .. F(math.sqrt(10)) .. " " .. F(10 ^ 0.5))
