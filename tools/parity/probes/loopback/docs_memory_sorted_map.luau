-- parity: loopback
-- A memory store sorted map as the reference states it: SetAsync says whether the key was there, GetAsync returns the value and the
-- sort key, UpdateAsync hands its callback both and keeps what it returns, RemoveAsync takes the key out and GetSizeAsync counts
-- the items.
-- members: MemoryStoreService:GetSortedMap, MemoryStoreSortedMap:SetAsync, MemoryStoreSortedMap:GetAsync, MemoryStoreSortedMap:UpdateAsync
-- members: MemoryStoreSortedMap:RemoveAsync, MemoryStoreSortedMap:GetSizeAsync
--- server
local Memory = game:GetService("MemoryStoreService")
local Map = Memory:GetSortedMap("docs_sorted_map")
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#GetAsync: "Key value, or `nil` if there's no item with the specified key.", "Sort key, or `nil` if there's no sort key associated with the specified key."
local Value, Sort = Map:GetAsync("User_1234")
print("GetAsync of no item: " .. tostring(Value) .. " " .. tostring(Sort))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#SetAsync: "`true` if the value of an existing key was overwritten, or `false` if a new key was added to the sorted map."
print("SetAsync of a new key: " .. tostring(Map:SetAsync("User_1234", 1000, 30, 3.5)))
Value, Sort = Map:GetAsync("User_1234")
print("GetAsync: " .. P.num(Value) .. " " .. P.num(Sort))
print("SetAsync of it again: " .. tostring(Map:SetAsync("User_1234", 2000, 30)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#SetAsync: "overwriting any existing key value and sort key"
Value, Sort = Map:GetAsync("User_1234")
print("GetAsync after it: " .. P.num(Value) .. " " .. tostring(Sort))
-- docs: https://create.roblox.com/docs/cloud-services/memory-stores/sorted-map#get-a-sorted-map: "The name is global within the game, so you can access the same sorted map on any script using the name."
print("GetSortedMap of the same name: " .. P.num((Memory:GetSortedMap("docs_sorted_map"):GetAsync("User_1234"))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#UpdateAsync: "If the key does not exist, the old value and old sort key passed to the function will be `nil`.", "The return value is a tuple of the last value and sort key returned by the transform function."
local OldValue, OldSort
local NewValue, NewSort = Map:UpdateAsync("new", function(...)
	OldValue, OldSort = ...
	return 5, "b"
end, 30)
print("UpdateAsync of a new key: the callback got " .. tostring(OldValue) .. " " .. tostring(OldSort) .. ", the call returned " .. P.num(NewValue) .. " " .. tostring(NewSort))
NewValue, NewSort = Map:UpdateAsync("new", function(Old, OldKey)
	return Old + 1, OldKey .. "c"
end, 30)
print("UpdateAsync of it again: " .. P.num(NewValue) .. " " .. tostring(NewSort))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#UpdateAsync: "If the function returns `nil`, the update is canceled."
Map:UpdateAsync("new", function()
	return nil
end, 30)
Value, Sort = Map:GetAsync("new")
print("GetAsync after a callback that returned nil: " .. P.num(Value) .. " " .. tostring(Sort))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#GetSizeAsync: "The number of items currently stored in the sorted map."
print("GetSizeAsync: " .. P.num(Map:GetSizeAsync()))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#RemoveAsync: "Removes the provided key from the sorted map."
Map:RemoveAsync("new")
print("after RemoveAsync: " .. tostring((Map:GetAsync("new"))) .. ", size " .. P.num(Map:GetSizeAsync()))
