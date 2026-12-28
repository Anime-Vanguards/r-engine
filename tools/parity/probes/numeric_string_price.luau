-- What a numeric string written to a number property costs over the number, in a client and a server (cost.rs numeric_string):
-- os.clock around loops of two writes, every price as a multiple of a "quiet write", one that changes
-- nothing (a part's Transparency written what it holds), timed in the same run: seconds follow the computer, these ratios don't.
-- The string costs 0.7 to 1.3 quiet writes more by member; the limit is a third of one.
P.sync()
local Holder = Instance.new("Folder")
Holder.Parent = workspace
local function Part()
	local X = Instance.new("Part")
	X.Anchored = true
	X.Parent = Holder
	return X
end
local Q = Part()
Q.Transparency = 0.1
local A, B, C, D = Part(), Part(), Instance.new("Frame"), Instance.new("TextLabel")
local Rounds = {
	empty = function(N)
		local T = os.clock()
		for _ = 1, N do
		end
		return os.clock() - T
	end,
	quiet = function(N)
		local T = os.clock()
		for _ = 1, N do
			Q.Transparency = 0.1
			Q.Transparency = 0.1
		end
		return os.clock() - T
	end,
	transparency = function(N)
		local T = os.clock()
		for _ = 1, N do
			A.Transparency = 0.1
			A.Transparency = 0.2
		end
		return os.clock() - T
	end,
	transparencyText = function(N)
		local T = os.clock()
		for _ = 1, N do
			A.Transparency = "0.1"
			A.Transparency = "0.2"
		end
		return os.clock() - T
	end,
	reflectance = function(N)
		local T = os.clock()
		for _ = 1, N do
			B.Reflectance = 0.1
			B.Reflectance = 0.2
		end
		return os.clock() - T
	end,
	reflectanceText = function(N)
		local T = os.clock()
		for _ = 1, N do
			B.Reflectance = "0.1"
			B.Reflectance = "0.2"
		end
		return os.clock() - T
	end,
	background = function(N)
		local T = os.clock()
		for _ = 1, N do
			C.BackgroundTransparency = 0.1
			C.BackgroundTransparency = 0.2
		end
		return os.clock() - T
	end,
	backgroundText = function(N)
		local T = os.clock()
		for _ = 1, N do
			C.BackgroundTransparency = "0.1"
			C.BackgroundTransparency = "0.2"
		end
		return os.clock() - T
	end,
	text = function(N)
		local T = os.clock()
		for _ = 1, N do
			D.TextTransparency = 0.1
			D.TextTransparency = 0.2
		end
		return os.clock() - T
	end,
	textText = function(N)
		local T = os.clock()
		for _ = 1, N do
			D.TextTransparency = "0.1"
			D.TextTransparency = "0.2"
		end
		return os.clock() - T
	end,
}
-- what one write of each row costs, in quiet writes: the least of 40 samples of about 0.4 ms each less an empty loop's, the rows sampled
-- in turn, so all of them share the computer's fast and slow moments and its speed drops out
local function Prices(Names)
	local Count, Least = {}, {}
	table.insert(Names, "empty")
	table.insert(Names, "quiet")
	for _, Name in Names do
		Rounds[Name](50)
		Count[Name] = math.clamp(math.floor(0.0001 / math.max(Rounds[Name](100) / 100, 1e-9)), 20, 4000)
		Least[Name] = math.huge
	end
	for _ = 1, 40 do
		task.wait()
		for _ = 1, 4 do
			for _, Name in Names do
				Least[Name] = math.min(Least[Name], Rounds[Name](Count[Name]) / Count[Name])
			end
		end
	end
	local Price = {}
	for _, Name in Names do
		Price[Name] = (Least[Name] - Least.empty) / (Least.quiet - Least.empty)
	end
	return Price
end
local Price = Prices({ "transparency", "transparencyText", "reflectance", "reflectanceText", "background", "backgroundText", "text", "textText" })
for _, Pair in { { "Part Transparency", "transparency" }, { "Part Reflectance", "reflectance" }, { "Frame BackgroundTransparency", "background" }, { "TextLabel TextTransparency", "text" } } do
	print(Pair[1], "written as a string dearer than as a number by a third of a quiet write", Price[Pair[2] .. "Text"] - Price[Pair[2]] > 1 / 3)
end
