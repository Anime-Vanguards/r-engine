-- What a write costs in the DataModel against out of it, in a client and a server alike (cost.rs DATA_MODEL_WRITE, part_in_data_model,
-- ATTRIBUTE_OUT_OF_DATA_MODEL): an instance in a Folder of ReplicatedStorage on a client and ServerStorage on a server (where nothing
-- replicates) against one with no parent. os.clock around loops of two writes, every price as a multiple of a "quiet write", one that changes
-- nothing (a part's Transparency written what it holds), timed in the same run: seconds follow the computer, these ratios don't.
-- Each limit is about half of what Roblox showed: a Value 0.6 quiet writes more in the DataModel, a part's CFrame 2.5-2.8, an attribute
-- 1.5-1.6.
P.sync()
local Store = game:GetService(if game:GetService("RunService"):IsServer() then "ServerStorage" else "ReplicatedStorage")
local Inside = Instance.new("Folder")
Inside.Parent = Store
local Q = Instance.new("Part")
Q.Anchored = true
Q.Parent = workspace
Q.Transparency = 0.1
local function Made(Class, Parent)
	local X = Instance.new(Class)
	if Class == "Part" then
		X.Anchored = true
	end
	X.Parent = Parent
	return X
end
local ValueIn, ValueOut = Made("NumberValue", Inside), Made("NumberValue", nil)
local PartIn, PartOut = Made("Part", Inside), Made("Part", nil)
local AttributeIn, AttributeOut = Made("Folder", Inside), Made("Folder", nil)
local CF1, CF2 = CFrame.new(0, 100, 0), CFrame.new(0, 101, 0)
local function Values(X)
	return function(N)
		local T = os.clock()
		for _ = 1, N do
			X.Value = 1
			X.Value = 2
		end
		return os.clock() - T
	end
end
local function CFrames(X)
	return function(N)
		local T = os.clock()
		for _ = 1, N do
			X.CFrame = CF1
			X.CFrame = CF2
		end
		return os.clock() - T
	end
end
local function Attributes(X)
	return function(N)
		local T = os.clock()
		for _ = 1, N do
			X:SetAttribute("A", 1)
			X:SetAttribute("A", 2)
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
	valueIn = Values(ValueIn),
	valueOut = Values(ValueOut),
	cframeIn = CFrames(PartIn),
	cframeOut = CFrames(PartOut),
	attributeIn = Attributes(AttributeIn),
	attributeOut = Attributes(AttributeOut),
}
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
local Price = Prices({ "valueIn", "valueOut", "cframeIn", "cframeOut", "attributeIn", "attributeOut" })
print("NumberValue Value in the DataModel dearer than out of it by a quarter of a quiet write", Price.valueIn - Price.valueOut > 0.25)
print("Part CFrame out of the Workspace in the DataModel dearer than out of it by 1.25 quiet writes", Price.cframeIn - Price.cframeOut > 1.25)
print("SetAttribute in the DataModel dearer than out of it by 0.75 quiet writes", Price.attributeIn - Price.attributeOut > 0.75)
