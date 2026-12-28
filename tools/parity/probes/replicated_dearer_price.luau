-- Which members cost a server more to replicate than others (cost.rs REPLICATED_DEARER): each write in ReplicatedStorage against the
-- same in ServerStorage (a client, which has no ServerStorage of its own to write in, against one with no parent), less what a
-- part's Transparency or a NumberValue's Value costs more there. os.clock around loops of two writes, every price as a multiple of a "quiet write", one that changes
-- nothing (a part's Transparency written what it holds), timed in the same run: seconds follow the computer, these ratios don't.
-- With a client a server spends about 2.4 quiet writes more on a part's Color and its Anchored than on its Transparency, and 1.3 more on
-- an ObjectValue's Value than on a NumberValue's.
P.sync()
local Server = game:GetService("RunService"):IsServer()
local Replicated = Instance.new("Folder")
Replicated.Parent = game:GetService("ReplicatedStorage")
local Other = Instance.new("Folder")
Other.Parent = if Server then game:GetService("ServerStorage") else nil
local Q = Instance.new("Part")
Q.Anchored = true
Q.Parent = workspace
Q.Transparency = 0.1
local Target = Instance.new("Folder")
local C1, C2 = Color3.new(1, 0, 0), Color3.new(0, 1, 0)
local function Writes(Class, Parent, Property, A, B)
	local X = Instance.new(Class)
	if Class == "Part" then
		X.Anchored = true
	end
	X.Parent = Parent
	return function(N)
		local T = os.clock()
		for _ = 1, N do
			X[Property] = A
			X[Property] = B
		end
		return os.clock() - T
	end
end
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
}
for _, Row in {
	{ "transparency", "Part", "Transparency", 0.1, 0.2 },
	{ "color", "Part", "Color", C1, C2 },
	{ "anchored", "Part", "Anchored", true, false },
	{ "number", "NumberValue", "Value", 1, 2 },
	{ "object", "ObjectValue", "Value", Target, nil },
} do
	Rounds[Row[1] .. "Replicated"] = Writes(Row[2], Replicated, Row[3], Row[4], Row[5])
	Rounds[Row[1] .. "Other"] = Writes(Row[2], Other, Row[3], Row[4], Row[5])
end
-- what one write of each row costs, in quiet writes: the least of 40 samples of about 0.4 ms each less an empty loop's, the rows sampled
-- in turn, so all of them share the computer's fast and slow moments and its speed drops out
local function Prices(Names)
	local Count, Least = {}, {}
	table.insert(Names, "empty")
	table.insert(Names, "quiet")
	for _, Name in Names do
		Rounds[Name](50)
		Count[Name] = math.clamp(math.floor(0.0004 / math.max(Rounds[Name](100) / 100, 1e-9)), 50, 4000)
		Least[Name] = math.huge
	end
	for _ = 1, 40 do
		task.wait()
		for _, Name in Names do
			Least[Name] = math.min(Least[Name], Rounds[Name](Count[Name]) / Count[Name])
		end
	end
	local Price = {}
	for _, Name in Names do
		Price[Name] = (Least[Name] - Least.empty) / (Least.quiet - Least.empty)
	end
	return Price
end
local Names = {}
for Name in Rounds do
	if Name ~= "empty" and Name ~= "quiet" then
		table.insert(Names, Name)
	end
end
table.sort(Names)
local Price = Prices(Names)
local function More(Row)
	return Price[Row .. "Replicated"] - Price[Row .. "Other"]
end
print("Part Color dearer in ReplicatedStorage than its Transparency by 1.2 quiet writes", More("color") - More("transparency") > 1.2)
print("Part Anchored dearer in ReplicatedStorage than its Transparency by 1.2 quiet writes", More("anchored") - More("transparency") > 1.2)
print("ObjectValue Value dearer in ReplicatedStorage than a NumberValue's by 0.65 quiet writes", More("object") - More("number") > 0.65)
