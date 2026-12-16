-- NumberSequence and NumberSequenceKeypoint as Roblox's reference states them (expected/docs_number_sequence.txt names the
-- pages): the one- and two-number constructors' keypoints, the keypoint list kept as given, a keypoint's Envelope
-- defaulting to 0, equality by keypoints rather than by the graph, and the page's evaluation example
-- members: NumberSequence.new, NumberSequence.Keypoints
-- members: NumberSequenceKeypoint.new, NumberSequenceKeypoint.Time, NumberSequenceKeypoint.Value, NumberSequenceKeypoint.Envelope
local KP = NumberSequenceKeypoint.new
local function Keypoint(Point)
	return P.nums(Point.Time, Point.Value, Point.Envelope)
end
local function Show(Sequence)
	local Parts = { tostring(#Sequence.Keypoints) }
	for _, Point in Sequence.Keypoints do
		table.insert(Parts, "[" .. Keypoint(Point) .. "]")
	end
	return table.concat(Parts, " ")
end

-- "with Envelope defaulting to 0"
print("keypoint " .. Keypoint(KP(0.5, 2)))
print("keypoint-negative-value " .. Keypoint(KP(0.25, -3)))
print("keypoint-envelope " .. Keypoint(KP(0.25, -3, 1.5)))
print("keypoint-typeof " .. typeof(KP(0, 0)))
-- NumberSequence.new(n) is NumberSequence.new{ KP(0, n), KP(1, n) }
print("single " .. Show(NumberSequence.new(4)))
-- NumberSequence.new(n0, n1) is NumberSequence.new{ KP(0, n0), KP(1, n1) }
print("pair " .. Show(NumberSequence.new(2, 8)))
-- the page's keypoint-list example
print("list " .. Show(NumberSequence.new({ KP(0, 0), KP(0.5, 0.5, 0.25), KP(1, 1) })))
print("list-two " .. Show(NumberSequence.new({ KP(0, 3, 1), KP(1, 6, 2) })))
print("typeof " .. typeof(NumberSequence.new(1)))
-- "equivalent only if the values of their NumberSequenceKeypoint are equivalent, even if both would result in similar graphs"
print("equal-single-list " .. tostring(NumberSequence.new(1) == NumberSequence.new({ KP(0, 1), KP(1, 1) })))
print("equal-pair-list " .. tostring(NumberSequence.new(0, 1) == NumberSequence.new({ KP(0, 0), KP(1, 1) })))
print("equal-same-graph " .. tostring(NumberSequence.new(0, 1) == NumberSequence.new({ KP(0, 0), KP(0.5, 0.5), KP(1, 1) })))
print("equal-other-envelope " .. tostring(NumberSequence.new({ KP(0, 1, 0), KP(1, 1, 0) }) == NumberSequence.new({ KP(0, 1, 0.5), KP(1, 1, 0) })))

-- the page's evaluation function and example ("--> 0.7")
local function evalNumberSequence(sequence: NumberSequence, time: number)
	if time == 0 then
		return sequence.Keypoints[1].Value
	elseif time == 1 then
		return sequence.Keypoints[#sequence.Keypoints].Value
	end
	for i = 1, #sequence.Keypoints - 1 do
		local currKeypoint = sequence.Keypoints[i]
		local nextKeypoint = sequence.Keypoints[i + 1]
		if time >= currKeypoint.Time and time < nextKeypoint.Time then
			local alpha = (time - currKeypoint.Time) / (nextKeypoint.Time - currKeypoint.Time)
			return currKeypoint.Value + (nextKeypoint.Value - currKeypoint.Value) * alpha
		end
	end
	return nil
end
local Sequence = NumberSequence.new({ KP(0, 0), KP(0.5, 1), KP(1, 0) })
print("eval-0.65 " .. string.format("%.5f", evalNumberSequence(Sequence, 0.65)))
print("eval-0 " .. P.num(evalNumberSequence(Sequence, 0)))
print("eval-0.25 " .. P.num(evalNumberSequence(Sequence, 0.25)))
print("eval-0.5 " .. P.num(evalNumberSequence(Sequence, 0.5)))
print("eval-1 " .. P.num(evalNumberSequence(Sequence, 1)))
