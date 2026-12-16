-- ColorSequence and ColorSequenceKeypoint as Roblox's reference states them (expected/docs_color_sequence.txt names the
-- pages): the one- and two-color constructors' keypoints, the keypoint list kept as given, equality by keypoints rather
-- than by the gradient, and the page's evaluation example with its printed output
-- members: ColorSequence.new, ColorSequence.Keypoints
-- members: ColorSequenceKeypoint.new, ColorSequenceKeypoint.Time, ColorSequenceKeypoint.Value
local KP = ColorSequenceKeypoint.new
local function Color(Value)
	return string.format("%.5f %.5f %.5f", Value.R, Value.G, Value.B)
end
local function Keypoint(Point)
	return P.num(Point.Time) .. " " .. Color(Point.Value)
end
local function Show(Sequence)
	local Parts = { tostring(#Sequence.Keypoints) }
	for _, Point in Sequence.Keypoints do
		table.insert(Parts, "[" .. Keypoint(Point) .. "]")
	end
	return table.concat(Parts, " ")
end
local Red = Color3.new(1, 0, 0)
local Blue = Color3.new(0, 0, 1)

print("keypoint " .. Keypoint(KP(0.5, Color3.new(1, 0.5, 0.25))))
print("keypoint-start " .. Keypoint(KP(0, Blue)))
print("keypoint-typeof " .. typeof(KP(0, Red)))
print("keypoint-value-typeof " .. typeof(KP(0, Red).Value))
-- ColorSequence.new(c) is ColorSequence.new{ KP(0, c), KP(1, c) }
print("single " .. Show(ColorSequence.new(Red)))
-- ColorSequence.new(c0, c1) is ColorSequence.new{ KP(0, c0), KP(1, c1) }
print("pair " .. Show(ColorSequence.new(Red, Blue)))
-- the ColorSequenceKeypoint page's list example: red, green and blue by Color3.fromRGB
print("list " .. Show(ColorSequence.new({
	KP(0, Color3.fromRGB(255, 0, 0)),
	KP(0.5, Color3.fromRGB(0, 255, 0)),
	KP(1, Color3.fromRGB(0, 0, 255)),
})))
print("typeof " .. typeof(ColorSequence.new(Red)))
-- "equivalent only if the values of their ColorSequenceKeypoint are equivalent, even if both would result in similar gradients"
print("equal-single-list " .. tostring(ColorSequence.new(Red) == ColorSequence.new({ KP(0, Red), KP(1, Red) })))
print("equal-pair-list " .. tostring(ColorSequence.new(Red, Blue) == ColorSequence.new({ KP(0, Red), KP(1, Blue) })))
print("equal-same-gradient " .. tostring(ColorSequence.new(Red) == ColorSequence.new({ KP(0, Red), KP(0.5, Red), KP(1, Red) })))

-- the page's evaluation function and example ("--> 0.372549, 0.372549, 0.892157")
local function evalColorSequence(sequence: ColorSequence, time: number)
	if time == 0 then
		return sequence.Keypoints[1].Value
	elseif time == 1 then
		return sequence.Keypoints[#sequence.Keypoints].Value
	end
	for i = 1, #sequence.Keypoints - 1 do
		local thisKeypoint = sequence.Keypoints[i]
		local nextKeypoint = sequence.Keypoints[i + 1]
		if time >= thisKeypoint.Time and time < nextKeypoint.Time then
			local alpha = (time - thisKeypoint.Time) / (nextKeypoint.Time - thisKeypoint.Time)
			return Color3.new(
				(nextKeypoint.Value.R - thisKeypoint.Value.R) * alpha + thisKeypoint.Value.R,
				(nextKeypoint.Value.G - thisKeypoint.Value.G) * alpha + thisKeypoint.Value.G,
				(nextKeypoint.Value.B - thisKeypoint.Value.B) * alpha + thisKeypoint.Value.B
			)
		end
	end
	return nil
end
local colorSequence = ColorSequence.new({
	KP(0, Color3.fromRGB(255, 0, 0)),
	KP(0.5, Color3.fromRGB(0, 190, 200)),
	KP(1, Color3.fromRGB(190, 0, 255)),
})
print("eval-0.75 " .. tostring(evalColorSequence(colorSequence, 0.75)))
print("eval-0.75-rounded " .. Color(evalColorSequence(colorSequence, 0.75)))
print("eval-0 " .. Color(evalColorSequence(colorSequence, 0)))
print("eval-1 " .. Color(evalColorSequence(colorSequence, 1)))
