-- parity: loopback
-- A memory store hash map as the reference states it: SetAsync says whether the key was there, GetAsync, UpdateAsync and
-- RemoveAsync act on one key, and ListItemsAsync pages through the items, 1 to 200 a page.
-- members: MemoryStoreService:GetHashMap, MemoryStoreHashMap:SetAsync, MemoryStoreHashMap:GetAsync, MemoryStoreHashMap:UpdateAsync
-- members: MemoryStoreHashMap:RemoveAsync, MemoryStoreHashMap:ListItemsAsync
--- server
local Memory = game:GetService("MemoryStoreService")
local Map = Memory:GetHashMap("docs_hash_map")
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#GetAsync: "The value, or `nil` if the key doesn't exist."
print("GetAsync of no key: " .. tostring(Map:GetAsync("User_1234")))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#SetAsync: "`true` if the key already had a value that was overwritten, or `false` if the key was newly created."
print("SetAsync of a new key: " .. tostring(Map:SetAsync("User_1234", 1000, 30)))
print("SetAsync of it again: " .. tostring(Map:SetAsync("User_1234", 2000, 30)))
-- docs: https://create.roblox.com/docs/cloud-services/memory-stores/hash-map#get-a-hash-map: "The name is global within the game, so you can access the same hash map on any script using this name."
print("GetHashMap of the same name: " .. P.num(Memory:GetHashMap("docs_hash_map"):GetAsync("User_1234")))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#UpdateAsync: "If the key does not exist, the old value passed to the function is `nil`.", "The last value returned by the transform function."
local Seen = "nothing"
local New = Map:UpdateAsync("new", function(Old)
	Seen = Old
	return 5
end, 30)
print("UpdateAsync of a new key: the callback got " .. tostring(Seen) .. ", the call returned " .. P.num(New))
print("UpdateAsync of it again: " .. P.num(Map:UpdateAsync("new", function(Old)
	return Old + 1
end, 30)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#UpdateAsync: "If the function returns `nil`, the update is canceled."
Map:UpdateAsync("new", function()
	return nil
end, 30)
print("GetAsync after a callback that returned nil: " .. P.num(Map:GetAsync("new")))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#RemoveAsync: "Removes an item from the hash map."
Map:RemoveAsync("new")
print("after RemoveAsync: " .. tostring(Map:GetAsync("new")))
-- docs: https://create.roblox.com/docs/cloud-services/memory-stores/hash-map#get-data-with-multiple-key-value-pairs: "This function lists all existing keys in a paginated manner."
Map:SetAsync("a", 1, 30)
Map:SetAsync("b", 2, 30)
local Items = {}
local Largest = 0
local Pages = Map:ListItemsAsync(2)
while true do
	local Page = Pages:GetCurrentPage()
	Largest = math.max(Largest, #Page)
	for _, Entry in Page do
		table.insert(Items, Entry.key .. " " .. tostring(Entry.value))
	end
	if Pages.IsFinished then
		break
	end
	Pages:AdvanceToNextPageAsync()
end
table.sort(Items)
print("ListItemsAsync(2): " .. table.concat(Items, ", "))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#ListItemsAsync: "Maximum possible number of items that can be returned."
print("a page larger than 2: " .. tostring(Largest > 2))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreHashMap#ListItemsAsync: "The valid range is 1 to 200 inclusive."
local Out = {}
for _, Count in { 0, 1, 200, 201 } do
	table.insert(Out, if pcall(Map.ListItemsAsync, Map, Count) then "ok" else "error")
end
print("ListItemsAsync of 0, 1, 200, 201: " .. table.concat(Out, " "))
