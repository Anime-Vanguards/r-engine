-- Color3 as Roblox's reference states it (expected/docs_color3.txt names the page): the constructors' 0 defaults,
-- fromRGB's 0-255 scale, fromHex's six- and three-digit forms (case-insensitive, optional #), ToHex's six digits with no #
-- and its round trip, fromHSV and ToHSV as inverses, Lerp's ends, and the WCAG helpers' stated limits: luminance in [0, 1]
-- with components clamped, a contrast ratio of 1 for equal colors and 21 for black against white, symmetric, and
-- GetContrastingColor's black-then-white default and earliest-wins ties
-- members: Color3.new, Color3.fromRGB, Color3.fromHSV, Color3.fromHex, Color3.R, Color3.G, Color3.B
-- members: Color3:Lerp, Color3:ToHSV, Color3:ToHex, Color3:GetLuminance, Color3:GetContrastRatio, Color3:GetContrastingColor
local function F(Value)
	if Value ~= Value or Value == math.huge or Value == -math.huge then
		return P.num(Value)
	end
	local Text = string.format("%.5f", Value)
	return if Text == "-0.00000" then "0.00000" else Text
end
local function Show(Color)
	return F(Color.R) .. " " .. F(Color.G) .. " " .. F(Color.B)
end
-- one line per check, so a missing member costs only its own lines
local function Line(Label, Function)
	local Ok, Text = pcall(Function)
	print(Label .. " " .. (if Ok then Text else "error " .. P.err(Text)))
end
local Black = Color3.new(0, 0, 0)
local White = Color3.new(1, 1, 1)

-- red, green and blue default to 0
print("new-defaults " .. Show(Color3.new()))
print("new-one " .. Show(Color3.new(0.5)))
print("new " .. Show(Color3.new(0.25, 0.5, 0.75)))
print("new-exact " .. P.nums(Color3.new(0.25, 0.5, 0.75).R, Color3.new(0.25, 0.5, 0.75).G, Color3.new(0.25, 0.5, 0.75).B))
print("from-rgb-defaults " .. Show(Color3.fromRGB()))
print("from-rgb-one " .. Show(Color3.fromRGB(255)))
-- "the parameters for this function should be within the range of 0 to 255"
print("from-rgb " .. Show(Color3.fromRGB(51, 102, 153)))
print("from-rgb-white " .. Show(Color3.fromRGB(255, 255, 255)))
-- "#FFAA00 produces an orange color and is the same as #FA0"; case insensitive; a preceding # is ignored
print("from-hex " .. Show(Color3.fromHex("#FFAA00")))
print("from-hex-short " .. Show(Color3.fromHex("#FA0")))
print("from-hex-same " .. tostring(Color3.fromHex("#FFAA00") == Color3.fromHex("#FA0")))
print("from-hex-no-hash " .. Show(Color3.fromHex("FFAA00")))
print("from-hex-lower " .. Show(Color3.fromHex("#ffaa00")))
print("from-hex-short-lower " .. Show(Color3.fromHex("fa0")))
print("from-hex-blue " .. Show(Color3.fromHex("0000FF")))
-- "a six-character hexadecimal string ... in the format RRGGBB. It is not prefixed with an octothorpe"
local Hex = Color3.fromRGB(255, 170, 0):ToHex()
print("to-hex " .. string.upper(Hex) .. " length " .. #Hex .. " hash " .. tostring(string.find(Hex, "#", 1, true) ~= nil))
print("to-hex-black " .. string.upper(Black:ToHex()))
print("to-hex-white " .. string.upper(White:ToHex()))
print("to-hex-mixed " .. string.upper(Color3.fromRGB(18, 52, 86):ToHex()))
-- "The returned string can be provided to Color3.fromHex() to produce the original color"
local Original = Color3.fromRGB(18, 52, 86)
print("to-hex-round-trip " .. tostring(Color3.fromHex(Original:ToHex()) == Original))
-- hue, saturation and value; ToHSV is the inverse of fromHSV
print("from-hsv-red " .. Show(Color3.fromHSV(0, 1, 1)))
print("from-hsv-gray " .. Show(Color3.fromHSV(0, 0, 0.5)))
print("from-hsv-black " .. Show(Color3.fromHSV(0.4, 0.7, 0)))
-- (red's hue is left out: 0 and 1 both name it, and the page gives the range as 0 to 1)
local H, S, V = Color3.new(1, 0, 0):ToHSV()
print("to-hsv-red-saturation-value " .. F(S) .. " " .. F(V))
H, S, V = Color3.new(0, 0, 1):ToHSV()
print("to-hsv-blue-saturation-value " .. F(S) .. " " .. F(V))
H, S, V = Color3.new(0.5, 0.5, 0.5):ToHSV()
print("to-hsv-gray-saturation-value " .. F(S) .. " " .. F(V))
H, S, V = Color3.fromHSV(0.3, 0.6, 0.8):ToHSV()
print("hsv-round-trip " .. F(H) .. " " .. F(S) .. " " .. F(V))
H, S, V = Color3.fromHSV(0.75, 0.25, 0.5):ToHSV()
print("hsv-round-trip-2 " .. F(H) .. " " .. F(S) .. " " .. F(V))
-- "0 returns this color and 1 returns the target color"
local From = Color3.new(0.2, 0.4, 0.6)
local To = Color3.new(1, 0, 0.5)
print("lerp-0 " .. Show(From:Lerp(To, 0)))
print("lerp-1 " .. Show(From:Lerp(To, 1)))
print("lerp-half " .. Show(Black:Lerp(Color3.new(1, 0.5, 0.25), 0.5)))
-- the relative luminance is in [0, 1]: 0 for black, 1 for white; components are clamped to [0, 1] first
Line("luminance-black", function()
	return F(Black:GetLuminance())
end)
Line("luminance-white", function()
	return F(White:GetLuminance())
end)
Line("luminance-clamped-high", function()
	return tostring(Color3.new(2, 3, 4):GetLuminance() == White:GetLuminance())
end)
Line("luminance-clamped-low", function()
	return tostring(Color3.new(-1, -2, -3):GetLuminance() == Black:GetLuminance())
end)
Line("luminance-clamped-red", function()
	return tostring(Color3.new(5, 0, 0):GetLuminance() == Color3.new(1, 0, 0):GetLuminance())
end)
-- "A ratio of 1 means the colors are indistinguishable ... 21 is the maximum possible contrast (pure black against pure white)"
Line("contrast-black-white", function()
	return F(Black:GetContrastRatio(White))
end)
Line("contrast-white-black", function()
	return F(White:GetContrastRatio(Black))
end)
Line("contrast-same", function()
	return F(Color3.new(0.3, 0.6, 0.9):GetContrastRatio(Color3.new(0.3, 0.6, 0.9)))
end)
-- "colorA:GetContrastRatio(colorB) always equals colorB:GetContrastRatio(colorA)"
local A, B = Color3.new(0.9, 0.2, 0.1), Color3.new(0.1, 0.3, 0.8)
Line("contrast-symmetric", function()
	return tostring(A:GetContrastRatio(B) == B:GetContrastRatio(A))
end)
-- with no candidates: black, then white
Line("contrasting-white", function()
	return Show(White:GetContrastingColor())
end)
Line("contrasting-black", function()
	return Show(Black:GetContrastingColor())
end)
Line("contrasting-picks-darkest", function()
	return Show(White:GetContrastingColor(Color3.new(0.9, 0.9, 0.9), Black, Color3.new(0.5, 0.5, 0.5)))
end)
-- "If two or more candidates tie, the earliest one is returned" (clamping makes (2, 0, 0) tie with (1, 0, 0))
Line("contrasting-tie", function()
	return Show(Black:GetContrastingColor(Color3.new(2, 0, 0), Color3.new(1, 0, 0)))
end)
Line("contrasting-tie-swapped", function()
	return Show(Black:GetContrastingColor(Color3.new(1, 0, 0), Color3.new(2, 0, 0)))
end)
Line("typeof", function()
	return typeof(Color3.new())
end)
