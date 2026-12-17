-- parity: loopback
-- A memory store queue as the reference states it: higher priorities come first and equal ones in the order added, a read hides
-- its items until the invisibility timeout, RemoveAsync takes them out before it and does nothing after it, allOrNothing returns
-- nothing from too few, and at most 100 items are read at a time.
-- members: MemoryStoreService:GetQueue, MemoryStoreQueue:AddAsync, MemoryStoreQueue:ReadAsync, MemoryStoreQueue:RemoveAsync
-- members: MemoryStoreQueue:GetSizeAsync
--- server
local Memory = game:GetService("MemoryStoreService")
local Queue = Memory:GetQueue("docs_queue", 2)
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#AddAsync: "Items with a higher `priority` are retrieved from the queue before items with a lower priority, and items with the same priority are retrieved in the order they were added; `priority` defaults to 0."
Queue:AddAsync("a", 60)
Queue:AddAsync("b", 60, 0)
Queue:AddAsync("c", 60, 5)
Queue:AddAsync("d", 60, -1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#GetSizeAsync: "The number of items currently in the queue."
print("GetSizeAsync: " .. P.num(Queue:GetSizeAsync()))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#ReadAsync: "The first element is an array of item values read from the queue. The second element is a string identifier"
local Items, Id = Queue:ReadAsync(3, false, 0)
print("ReadAsync(3): " .. table.concat(Items, " ") .. ", id a " .. type(Id))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#GetSizeAsync: "By default the returned count includes invisible items", "Set the `excludeInvisible` parameter to `true` to omit these items from the count"
print("GetSizeAsync: " .. P.num(Queue:GetSizeAsync()) .. ", without the invisible: " .. P.num(Queue:GetSizeAsync(true)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#ReadAsync: "makes them invisible to other ReadAsync calls for the period of the invisibility timeout"
print("ReadAsync(10) meanwhile: " .. table.concat(Queue:ReadAsync(10, false, 0), " "))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#RemoveAsync: "If called after the invisibility timeout has expired, the call has no effect."
task.wait(2.5)
pcall(Queue.RemoveAsync, Queue, Id)
print("RemoveAsync after the timeout: " .. P.num(Queue:GetSizeAsync()) .. " items")
-- docs: https://create.roblox.com/docs/cloud-services/memory-stores/queue#get-a-queue: "the items become visible for processing again"
Items, Id = Queue:ReadAsync(10, false, 0)
print("ReadAsync(10) after the timeout: " .. table.concat(Items, " "))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#RemoveAsync: "Removes an item or items previously read from the queue."
Queue:RemoveAsync(Id)
print("RemoveAsync before the timeout: " .. P.num(Queue:GetSizeAsync()) .. " items")
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#ReadAsync: "if set to false the method returns all available items; if set to true, it returns no items"
Queue:AddAsync("e", 60)
Queue:AddAsync("f", 60)
print("ReadAsync(3, allOrNothing) of 2: " .. #Queue:ReadAsync(3, true, 0) .. " items")
print("ReadAsync(2, allOrNothing) of 2: " .. #Queue:ReadAsync(2, true, 0) .. " items")
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreQueue#ReadAsync: "The maximum allowed value of this parameter is 100."
local Other = Memory:GetQueue("docs_queue_count")
print("ReadAsync(100): " .. (if pcall(Other.ReadAsync, Other, 100, false, 0) then "ok" else "error"))
print("ReadAsync(101): " .. (if pcall(Other.ReadAsync, Other, 101, false, 0) then "ok" else "error"))
