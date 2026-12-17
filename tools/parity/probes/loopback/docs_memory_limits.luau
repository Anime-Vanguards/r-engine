-- parity: loopback
-- Expiration and size limits of the memory stores as the reference and the guides state them: an item is gone once its
-- expiration passes, an expiration is at most 3,888,000 seconds, a sorted map's and a hash map's key is at most 128 characters,
-- a sorted map's string sort key at most 128 and a value at most 32 KB.
-- members: MemoryStoreSortedMap:SetAsync, MemoryStoreHashMap:SetAsync, MemoryStoreQueue:AddAsync
--- server
local Memory = game:GetService("MemoryStoreService")
local Sorted, Hash, Queue = Memory:GetSortedMap("docs_limits"), Memory:GetHashMap("docs_limits"), Memory:GetQueue("docs_limits")
Sorted:SetAsync("short", 1, 1)
Hash:SetAsync("short", 1, 1)
Queue:AddAsync("short", 1)
Queue:AddAsync("long", 60)
task.wait(3)
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#SetAsync: "The item is automatically removed from the sorted map once the expiration duration is reached."
print("after its expiration, in a sorted map: " .. tostring((Sorted:GetAsync("short"))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#SetAsync: "after which the item is automatically removed from the hash map"
print("in a hash map: " .. tostring(Hash:GetAsync("short")))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue: "Expired items simply disappear from the queue as if they were never added."
print("in a queue: " .. P.num(Queue:GetSizeAsync()) .. " item left, " .. table.concat(Queue:ReadAsync(5, false, 0), " "))
local function Try(Object, ...)
	return if pcall(Object.SetAsync, Object, ...) then "ok" else "error"
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#SetAsync: "The maximum expiration time is 45 days (3,888,000 seconds)."
print("a sorted map's expiration of 3888000: " .. Try(Sorted, "e", 1, 3888000) .. ", 3888001: " .. Try(Sorted, "e", 1, 3888001))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#SetAsync: "The maximum expiration time is 45 days (3,888,000 seconds)."
print("a hash map's expiration of 3888000: " .. Try(Hash, "e", 1, 3888000) .. ", 3888001: " .. Try(Hash, "e", 1, 3888001))
-- docs: https://create.roblox.com/docs/cloud-services/memory-stores/sorted-map#limits: "sorted maps have a key size limit of 128 characters, a value size limit of 32 KB, and a sort key size limit of 128 characters"
print("a sorted map's key of 128: " .. Try(Sorted, string.rep("k", 128), 1, 30) .. ", 129: " .. Try(Sorted, string.rep("k", 129), 1, 30))
print("a sort key of 128: " .. Try(Sorted, "s", 1, 30, string.rep("s", 128)) .. ", 129: " .. Try(Sorted, "s", 1, 30, string.rep("s", 129)))
-- (well inside and well past 32 KB, read as 32,000 or as 32,768 bytes)
print("a sorted map's value of 31,000 characters: " .. Try(Sorted, "v", string.rep("v", 31000), 30) .. ", 33,000: " .. Try(Sorted, "v", string.rep("v", 33000), 30))
-- docs: https://create.roblox.com/docs/cloud-services/memory-stores/hash-map#limits: "Hash maps have a key size limit of 128 characters and a value size limit of 32 KB."
print("a hash map's key of 128: " .. Try(Hash, string.rep("k", 128), 1, 30) .. ", 129: " .. Try(Hash, string.rep("k", 129), 1, 30))
print("a hash map's value of 31,000 characters: " .. Try(Hash, "v", string.rep("v", 31000), 30) .. ", 33,000: " .. Try(Hash, "v", string.rep("v", 33000), 30))
