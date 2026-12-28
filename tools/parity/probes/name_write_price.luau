-- What a Name write costs by class and by whether the instance is in the DataModel, in a client and a server (cost.rs name_write):
-- os.clock around loops of two writes, every price as a multiple of a "quiet write", one that changes
-- nothing (a part's Transparency written what it holds), timed in the same run: seconds follow the computer, these ratios don't.
-- A Folder's Name costs a client 1 quiet write more in the Workspace than out of the DataModel and a server, which replicates it, 3.5.
-- A Part's costs what a Folder's beside it does within about half a quiet write: too close to say which is dearer.
P.sync()
local Holder = Instance.new("Folder")
Holder.Parent = workspace
local Q = Instance.new("Part")
Q.Anchored = true
Q.Parent = Holder
Q.Transparency = 0.1
local FolderIn, FolderOut = Instance.new("Folder"), Instance.new("Folder")
FolderIn.Parent = Holder
local PartIn = Instance.new("Part")
PartIn.Anchored = true
PartIn.Parent = Holder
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
	folderIn = function(N)
		local T = os.clock()
		for _ = 1, N do
			FolderIn.Name = "a"
			FolderIn.Name = "b"
		end
		return os.clock() - T
	end,
	partIn = function(N)
		local T = os.clock()
		for _ = 1, N do
			PartIn.Name = "a"
			PartIn.Name = "b"
		end
		return os.clock() - T
	end,
	folderOut = function(N)
		local T = os.clock()
		for _ = 1, N do
			FolderOut.Name = "a"
			FolderOut.Name = "b"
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
local Price = Prices({ "folderIn", "folderOut", "partIn" })
print("Folder Name in the DataModel dearer than out of it by half a quiet write", Price.folderIn - Price.folderOut > 0.5)
print("Folder Name in the DataModel dearer than out of it by two quiet writes", Price.folderIn - Price.folderOut > 2)
print("Part Name in the Workspace within one and a half quiet writes of a Folder's", math.abs(Price.partIn - Price.folderIn) < 1.5)
