-- What a server's data stores, memory stores and MessagingService make of a table that nests too deep, holds itself or stands for a
-- huge copy (table_depth.luau and table_breadth.luau have the copies inside one process): the deepest nesting each call takes
-- (found by bisection) and the error one level past it, which error wins beside a value a store cannot hold, a cycle after 4 MB
-- of a value, and values past the documented limits.
-- not measured (not-recordable): Roblox opens these stores only in a published place, and our recordings run in one that is not.
if not game:GetService("RunService"):IsServer() then
	print("a client")
	return
end
local function Nest(Depth, Key)
	local Root = {}
	local At = Root
	for _ = 2, Depth do
		local Inner = {}
		At[Key or 1] = Inner
		At = Inner
	end
	return Root
end
-- a chain of Depth tables whose innermost holds the outermost
local function Ring(Depth)
	local Root = {}
	local At = Root
	for _ = 2, Depth do
		local Inner = {}
		At[1] = Inner
		At = Inner
	end
	At[1] = Root
	return Root
end
-- one table of Size ones, held Count times
local function Fan(Count, Size)
	return table.create(Count, table.create(Size, 1))
end
-- the deepest nesting in [Low, High] that Works takes, given that Low does
local function Deepest(Works, Low, High)
	while Low < High do
		local Middle = (Low + High + 1) // 2
		if Works(Middle) then
			Low = Middle
		else
			High = Middle - 1
		end
	end
	return Low
end
local function Bounded(Call)
	local Result = "did not return in 600 frames"
	local Done = false
	task.spawn(function()
		Result = P.try(Call)
		Done = true
	end)
	for _ = 1, 600 do
		if Done then
			break
		end
		task.wait()
	end
	return Result
end

-- (a store the place may not open: its line says why, and the cases, which need all four, don't run)
local function Open(Label, Get)
	local Ok, Opened = pcall(Get)
	if Ok then
		return Opened
	end
	print(Label .. " error " .. P.err(Opened))
	return nil
end
local Memory = game:GetService("MemoryStoreService")
local Store = Open("open datastore", function() return game:GetService("DataStoreService"):GetDataStore("ParityStores") end)
local Map = Open("open sortedmap", function() return Memory:GetSortedMap("ParityStores") end)
local Hash = Open("open hashmap", function() return Memory:GetHashMap("ParityStores") end)
local Queue = Open("open queue", function() return Memory:GetQueue("ParityStores") end)
local Messaging = game:GetService("MessagingService")
if not (Store and Map and Hash and Queue) then
	return
end

-- how deep
for _, Case in {
	{ "datastore-set", function(T) Store:SetAsync("k", T) end },
	{ "datastore-set-dict", function(_, D) Store:SetAsync("k", D) end },
	{ "datastore-set-options", function(T) Store:SetAsync("k", T, { 1 }, Instance.new("DataStoreSetOptions")) end },
	{ "datastore-update", function(T) Store:UpdateAsync("k", function() return T end) end },
	{ "datastore-update-dict", function(_, D) Store:UpdateAsync("k", function() return D end) end },
	{ "datastore-update-3", function(T) Store:UpdateAsync("k", function() return T, { 1 }, nil end) end },
	{ "sortedmap-set", function(T) Map:SetAsync("k", T, 30) end },
	{ "sortedmap-set-dict", function(_, D) Map:SetAsync("k", D, 30) end },
	{ "sortedmap-update", function(T) Map:UpdateAsync("k", function() return T end, 30) end },
	{ "hashmap-set", function(T) Hash:SetAsync("k", T, 30) end },
	{ "hashmap-update", function(T) Hash:UpdateAsync("k", function() return T end, 30) end },
	{ "queue-add", function(T) Queue:AddAsync(T, 30) end },
	{ "queue-add-priority", function(T) Queue:AddAsync(T, 30, 1) end },
	{ "messaging", function(T) Messaging:PublishAsync("ParityStores", T) end },
	{ "messaging-dict", function(_, D) Messaging:PublishAsync("ParityStores", D) end },
} do
	local Name, Run = Case[1], Case[2]
	local function Works(Depth)
		return (pcall(Run, Nest(Depth), Nest(Depth, "a")))
	end
	local Deep = Deepest(Works, 100, 400)
	print(Name .. " deepest " .. Deep .. "; one more: " .. Bounded(function() Run(Nest(Deep + 1), Nest(Deep + 1, "a")) end))
end
print("datastore-set-ring-small " .. Bounded(function() Store:SetAsync("k", Ring(3)) end))
print("datastore-set-function-then-deep " .. Bounded(function() Store:SetAsync("k", { print, Nest(400) }) end))
print("datastore-set-deep-then-function " .. Bounded(function() Store:SetAsync("k", { Nest(400), print }) end))
print("datastore-set-function-then-ring " .. Bounded(function() Store:SetAsync("k", { print, Ring(3) }) end))
print("datastore-set-ring-then-function " .. Bounded(function() Store:SetAsync("k", { Ring(3), print }) end))
print("datastore-set-deep-ring " .. Bounded(function() Store:SetAsync("k", Ring(300)) end))
print("messaging-ring " .. Bounded(function() Messaging:PublishAsync("ParityStores", Ring(3)) end))
print("sortedmap-ring " .. Bounded(function() Map:SetAsync("k", Ring(3), 30) end))
print("datastore-set-huge " .. Bounded(function() Store:SetAsync("k", Nest(100000)) end))

-- how wide (a table of 1,000 ones is 2,001 bytes of JSON: 2,100 of them are 4,204,101 bytes, past 4 MB)
print("datastore-set fan 2100x1000 then ring: " .. Bounded(function() Store:SetAsync("k", { Fan(2100, 1000), Ring(1) }) end))
print("messaging fan 1000x1000 then ring: " .. Bounded(function() Messaging:PublishAsync("ParityStores", { Fan(1000, 1000), Ring(1) }) end))
print("datastore-set fan 2100x1000: " .. Bounded(function() Store:SetAsync("k", Fan(2100, 1000)) end))
print("sortedmap-set fan 20x1000: " .. Bounded(function() Map:SetAsync("k", Fan(20, 1000), 30) end))
print("messaging fan 1x600: " .. Bounded(function() Messaging:PublishAsync("ParityStores", Fan(1, 600)) end))
