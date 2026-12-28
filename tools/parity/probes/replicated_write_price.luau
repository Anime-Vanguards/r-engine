-- What a write costs in ReplicatedStorage against out of the DataModel, in a client and a server (cost.rs replicated_write): a server
-- spends more on a change its clients get. os.clock around loops of two writes, every price as a multiple of a "quiet write", one that changes
-- nothing (a part's Transparency written what it holds), timed in the same run: seconds follow the computer, these ratios don't.
-- A Value costs a server 2.7 quiet writes more there and a client 0.5, a part's CFrame 10 and 2.3, an attribute 6 to 7 and 1.2: each limit is
-- midway between the two.
P.sync()
local Inside = Instance.new("Folder")
Inside.Parent = game:GetService("ReplicatedStorage")
local Outside = Instance.new("Folder")
local function Made(Class, Parent)
	local X = Instance.new(Class)
	if Class == "Part" then
		X.Anchored = true
	end
	X.Parent = Parent
	return X
end
local Q = Made("Part", Inside)
Q.Transparency = 0.1
local ValueIn, ValueOut = Made("NumberValue", Inside), Made("NumberValue", Outside)
local PartIn, PartOut = Made("Part", Inside), Made("Part", Outside)
local AttributeIn, AttributeOut = Made("Folder", Inside), Made("Folder", Outside)
local CF1, CF2 = CFrame.new(0, 100, 0), CFrame.new(0, 101, 0)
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
	valueIn = function(N)
		local T = os.clock()
		for _ = 1, N do
			ValueIn.Value = 1
			ValueIn.Value = 2
		end
		return os.clock() - T
	end,
	valueOut = function(N)
		local T = os.clock()
		for _ = 1, N do
			ValueOut.Value = 1
			ValueOut.Value = 2
		end
		return os.clock() - T
	end,
	cframeIn = function(N)
		local T = os.clock()
		for _ = 1, N do
			PartIn.CFrame = CF1
			PartIn.CFrame = CF2
		end
		return os.clock() - T
	end,
	cframeOut = function(N)
		local T = os.clock()
		for _ = 1, N do
			PartOut.CFrame = CF1
			PartOut.CFrame = CF2
		end
		return os.clock() - T
	end,
	attributeIn = function(N)
		local T = os.clock()
		for _ = 1, N do
			AttributeIn:SetAttribute("A", 1)
			AttributeIn:SetAttribute("A", 2)
		end
		return os.clock() - T
	end,
	attributeOut = function(N)
		local T = os.clock()
		for _ = 1, N do
			AttributeOut:SetAttribute("A", 1)
			AttributeOut:SetAttribute("A", 2)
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
local Price = Prices({ "valueIn", "valueOut", "cframeIn", "cframeOut", "attributeIn", "attributeOut" })
print("NumberValue Value in ReplicatedStorage dearer than out of the DataModel by one and a half quiet writes", Price.valueIn - Price.valueOut > 1.5)
print("Part CFrame in ReplicatedStorage dearer than out of the DataModel by six quiet writes", Price.cframeIn - Price.cframeOut > 6)
print("SetAttribute in ReplicatedStorage dearer than out of the DataModel by three and a half quiet writes", Price.attributeIn - Price.attributeOut > 3.5)
