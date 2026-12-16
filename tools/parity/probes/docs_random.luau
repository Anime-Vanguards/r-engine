-- Random as Roblox's reference states it, with no specific random values: seeds that the page says give identical
-- generators (0, 0.99, math.random(), out-of-range seeds clamped to 0), the same seed giving the same sequence in two
-- generators, NextInteger's inclusive range, swapped bounds and truncated arguments, NextNumber's ranges, Shuffle
-- keeping the elements and the hash part and refusing holes, NextUnitVector's unit length, and Clone's shared future
-- members: Random.new, Random:NextInteger, Random:NextNumber, Random:Shuffle, Random:NextUnitVector, Random:Clone
local function Seq(Generator, Count)
	local Out = table.create(Count)
	for Index = 1, Count do
		Out[Index] = Generator:NextNumber()
	end
	return Out
end
local function Same(A, B)
	for Index = 1, math.max(#A, #B) do
		if A[Index] ~= B[Index] then
			return false
		end
	end
	return true
end

print("new-type " .. typeof(Random.new()))
print("new-seeded-type " .. typeof(Random.new(42)))
-- "seeds of 0, 0.99, and math.random() all produce identical generators"
print("seed-0-vs-0.99 " .. tostring(Same(Seq(Random.new(0), 8), Seq(Random.new(0.99), 8))))
print("seed-0-vs-math-random " .. tostring(Same(Seq(Random.new(0), 8), Seq(Random.new(math.random()), 8))))
-- "values outside this range are clamped to 0"
print("seed-out-of-range " .. tostring(Same(Seq(Random.new(0), 8), Seq(Random.new(2 ^ 60), 8))))
print("seed-out-of-range-negative " .. tostring(Same(Seq(Random.new(0), 8), Seq(Random.new(-2 ^ 60), 8))))
-- made a whole number (down or toward zero: the same for 5.5)
print("seed-fraction " .. tostring(Same(Seq(Random.new(5), 8), Seq(Random.new(5.5), 8))))
-- two generators with the same seed give the same sequence
print("same-seed " .. tostring(Same(Seq(Random.new(12345), 16), Seq(Random.new(12345), 16))))

-- NextInteger: uniform over [min, max], both ends included
do
	local Generator = Random.new(1)
	local InRange, SawMin, SawMax = true, false, false
	for _ = 1, 2000 do
		local Value = Generator:NextInteger(1, 4)
		if Value < 1 or Value > 4 or Value % 1 ~= 0 then
			InRange = false
		end
		SawMin = SawMin or Value == 1
		SawMax = SawMax or Value == 4
	end
	print("int-in-range " .. tostring(InRange))
	print("int-hits-min " .. tostring(SawMin))
	print("int-hits-max " .. tostring(SawMax))
end
print("int-equal-bounds " .. P.num(Random.new(3):NextInteger(5, 5)))
print("int-negative-equal " .. P.num(Random.new(3):NextInteger(-7, -7)))
-- "If min is greater than max, the two values are swapped so the call still succeeds"
do
	local A, B = Random.new(9), Random.new(9)
	local Swapped, InRange = true, true
	for _ = 1, 50 do
		local X, Y = A:NextInteger(10, 5), B:NextInteger(5, 10)
		Swapped = Swapped and X == Y
		InRange = InRange and X >= 5 and X <= 10
	end
	print("int-swapped-same " .. tostring(Swapped))
	print("int-swapped-in-range " .. tostring(InRange))
end
-- "Both arguments are truncated toward zero to whole numbers before sampling"
do
	local A, B = Random.new(4), Random.new(4)
	local Truncated, InRange = true, true
	for _ = 1, 50 do
		local X, Y = A:NextInteger(1.9, 3.9), B:NextInteger(1, 3)
		Truncated = Truncated and X == Y
		InRange = InRange and X >= 1 and X <= 3 and X % 1 == 0
	end
	print("int-truncated-same " .. tostring(Truncated))
	print("int-truncated-in-range " .. tostring(InRange))
	local C = Random.new(4)
	local NegativeInRange = true
	for _ = 1, 200 do
		local X = C:NextInteger(-2.5, -0.5)
		NegativeInRange = NegativeInRange and X >= -2 and X <= 0 and X % 1 == 0
	end
	print("int-truncated-negative-in-range " .. tostring(NegativeInRange))
end

-- NextNumber: [0, 1] and [min, max], inclusive
do
	local Generator = Random.new(2)
	local Unit, Ranged = true, true
	for _ = 1, 2000 do
		local X = Generator:NextNumber()
		Unit = Unit and X >= 0 and X <= 1
		local Y = Generator:NextNumber(-3, 5)
		Ranged = Ranged and Y >= -3 and Y <= 5
	end
	print("number-unit-in-range " .. tostring(Unit))
	print("number-in-range " .. tostring(Ranged))
	print("number-type " .. type(Generator:NextNumber()))
end
print("number-equal-bounds " .. P.num(Random.new(6):NextNumber(3, 3)))

-- Shuffle: the array part's elements stay, the hash part is ignored, holes throw, returns ()
do
	local Values = { 1, 2, 3, 4, 5, 6, 7, 8 }
	Values.Key = "kept"
	local Returned = table.pack(Random.new(8):Shuffle(Values))
	print("shuffle-returns " .. P.num(Returned.n))
	print("shuffle-length " .. P.num(#Values))
	print("shuffle-hash " .. tostring(Values.Key))
	local Sorted = table.clone(Values)
	Sorted.Key = nil
	table.sort(Sorted)
	print("shuffle-elements " .. table.concat(Sorted, ","))
	local A, B = { 1, 2, 3, 4, 5, 6, 7, 8 }, { 1, 2, 3, 4, 5, 6, 7, 8 }
	Random.new(77):Shuffle(A)
	Random.new(77):Shuffle(B)
	print("shuffle-same-seed " .. tostring(table.concat(A, ",") == table.concat(B, ",")))
	-- "If there are any nil holes in the array part of the table, Shuffle throws an error"
	local Holed = { 1, 2, nil, 4 }
	print("shuffle-hole-throws " .. tostring(not pcall(function()
		Random.new(1):Shuffle(Holed)
	end)))
	local Empty = {}
	print("shuffle-empty " .. tostring(pcall(function()
		Random.new(1):Shuffle(Empty)
	end)) .. " " .. P.num(#Empty))
end

-- NextUnitVector: a Vector3 of length 1
do
	local Generator = Random.new(5)
	local Unit = true
	for _ = 1, 200 do
		local Vector = Generator:NextUnitVector()
		Unit = Unit and typeof(Vector) == "Vector3" and math.abs(Vector.Magnitude - 1) < 1e-5
	end
	print("unit-vector " .. tostring(Unit))
end

-- Clone: the same sequence going forward, advancing independently
do
	local Original = Random.new(31)
	Original:NextNumber()
	local Copy = Original:Clone()
	print("clone-type " .. typeof(Copy))
	local First = Original:NextNumber()
	Original:NextNumber()
	Original:NextNumber()
	print("clone-same-next " .. tostring(Copy:NextNumber() == First))
	local A = Random.new(32)
	local B = A:Clone()
	print("clone-same-sequence " .. tostring(Same(Seq(A, 12), Seq(B, 12))))
	local C = Random.new(33)
	local D = C:Clone()
	print("clone-same-integers " .. tostring(C:NextInteger(1, 1000000) == D:NextInteger(1, 1000000)))
end
