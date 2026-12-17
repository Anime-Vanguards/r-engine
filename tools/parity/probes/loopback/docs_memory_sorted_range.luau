-- parity: loopback
-- MemoryStoreSortedMap:GetRangeAsync as the guide's sorted example states it (numeric sort keys, then string ones, then items with
-- none, equal sort keys by key), in both directions, with a count, with exclusive bounds, and its largest count of 200.
-- members: MemoryStoreSortedMap:GetRangeAsync, Enum.SortDirection.Ascending, Enum.SortDirection.Descending
--- server
local Map = game:GetService("MemoryStoreService"):GetSortedMap("docs_sorted_range")
Map:SetAsync("player0", "someValue7", 60)
Map:SetAsync("player1", "someValue1", 60, -1)
Map:SetAsync("player2", "someValue2", 60, 0)
Map:SetAsync("player3", "someValue5", 60, 3.14)
Map:SetAsync("player4", "someValue3", 60, 1)
Map:SetAsync("player5", "someValue4", 60, 1)
Map:SetAsync("player6", "someValue6", 60, "someString")
Map:SetAsync("player7", "someValue8", 60)
local function Keys(...)
	local Names = {}
	for _, Item in Map:GetRangeAsync(...) do
		table.insert(Names, Item.key)
	end
	return table.concat(Names, " ")
end
-- docs: https://create.roblox.com/docs/cloud-services/memory-stores/sorted-map#add-or-overwrite-data: "Example of some data sorted in ascending order"
print("ascending: " .. Keys(Enum.SortDirection.Ascending, 20))
-- docs: https://create.roblox.com/docs/reference/engine/enums/SortDirection: "Orders results from highest to lowest value, or from newest to oldest entry."
print("descending: " .. Keys(Enum.SortDirection.Descending, 20))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#GetRangeAsync: "Item keys, values and sort keys in the requested range."
local First = Map:GetRangeAsync(Enum.SortDirection.Ascending, 1)[1]
print("an item: " .. First.key .. " " .. First.value .. " " .. P.num(First.sortKey))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#GetRangeAsync: "The number of items to retrieve"
print("a count of 3: " .. Keys(Enum.SortDirection.Ascending, 3))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#GetRangeAsync: "Lower bound, exclusive, for the returned keys.", "Upper bound, exclusive, for the returned keys."
print("above player4 at 1: " .. Keys(Enum.SortDirection.Ascending, 20, { key = "player4", sortKey = 1 }))
print("between player2 at 0 and player3 at 3.14: " .. Keys(Enum.SortDirection.Ascending, 20, { key = "player2", sortKey = 0 }, { key = "player3", sortKey = 3.14 }))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MemoryStoreSortedMap#GetRangeAsync: "the maximum allowed value for this parameter is 200"
print("a count of 200: " .. (if pcall(Map.GetRangeAsync, Map, Enum.SortDirection.Ascending, 200) then "ok" else "error"))
print("a count of 201: " .. (if pcall(Map.GetRangeAsync, Map, Enum.SortDirection.Ascending, 201) then "ok" else "error"))
