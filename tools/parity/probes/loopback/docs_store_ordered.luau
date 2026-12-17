-- parity: loopback
-- An ordered data store as the reference and the data store guide state it: the guide's CharacterAges example (pages of three,
-- descending), the lowest and highest value kept, integers alone, and BatchGetAsync's dictionary, limits and refusal on a
-- standard store.
-- members: DataStoreService:GetOrderedDataStore, OrderedDataStore:GetSortedAsync, GlobalDataStore:BatchGetAsync
--- server
local Stores = game:GetService("DataStoreService")
local Ages = Stores:GetOrderedDataStore("CharacterAges")
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#GetOrderedDataStore: "Subsequent calls to this method with the same name/scope will return the same object."
print("GetOrderedDataStore again, the same object: " .. tostring(Stores:GetOrderedDataStore("CharacterAges") == Ages))
for Name, Age in { Mars = 19, Janus = 20, Diana = 18, Venus = 25, Neptune = 62 } do
	Ages:SetAsync(Name, Age)
end
-- docs: https://create.roblox.com/docs/cloud-services/data-stores#ordered-data-stores: "The following example sorts character data into pages with three entries, each in descending order, then loops through the pages and outputs each character's name and age."
local Pages = Ages:GetSortedAsync(false, 3)
while true do
	for _, Entry in Pages:GetCurrentPage() do
		print(Entry.key .. " : " .. tostring(Entry.value))
	end
	if Pages.IsFinished then
		break
	end
	print("----------")
	Pages:AdvanceToNextPageAsync()
end
local function Names(...)
	local List = {}
	for _, Entry in Ages:GetSortedAsync(...):GetCurrentPage() do
		table.insert(List, Entry.key)
	end
	return table.concat(List, " ")
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/OrderedDataStore#GetSortedAsync: "A boolean indicating whether the returned data pages are in ascending order."
print("ascending: " .. Names(true, 10))
-- docs: https://create.roblox.com/docs/reference/engine/classes/OrderedDataStore#GetSortedAsync: "data pages with a value less than **minValue** will be excluded", "data pages with a value greater than **maxValue** will be excluded"
print("from 19: " .. Names(true, 10, 19))
print("from 19 to 25: " .. Names(true, 10, 19, 25))
-- docs: https://create.roblox.com/docs/reference/engine/classes/OrderedDataStore#GetSortedAsync: "The max allowed value is 100."
print("a page size of 100: " .. (if pcall(Ages.GetSortedAsync, Ages, true, 100) then "ok" else "error"))
print("a page size of 101: " .. (if pcall(Ages.GetSortedAsync, Ages, true, 101) then "ok" else "error"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/OrderedDataStore: "stored values must be **integers**"
print("SetAsync(\"old\"): " .. (if pcall(Ages.SetAsync, Ages, "Pluto", "old") then "ok" else "error"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#RemoveAsync: "on an `Class.OrderedDataStore` key will permanently delete it"
Ages:RemoveAsync("Janus")
print("after RemoveAsync(Janus): " .. Names(true, 10))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#BatchGetAsync: "The returned dictionary maps each key to a table with a `value` field.", "Keys that do not exist in the data store or have empty values are omitted from the result"
local Batch = Ages:BatchGetAsync({ "Mars", "Venus", "Pluto" })
print("BatchGetAsync: Mars " .. P.num(Batch.Mars.value) .. ", Venus " .. P.num(Batch.Venus.value) .. ", Pluto " .. tostring(Batch.Pluto))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#BatchGetAsync: "The `keys` array must contain at least one key and no more than the server-configured maximum (default 100). Exceeding the limit will throw an error."
local function Keys(Count)
	local List = {}
	for Index = 1, Count do
		List[Index] = "k" .. Index
	end
	return List
end
print("BatchGetAsync of 100 keys: " .. (if pcall(Ages.BatchGetAsync, Ages, Keys(100)) then "ok" else "error"))
print("BatchGetAsync of 101 keys: " .. (if pcall(Ages.BatchGetAsync, Ages, Keys(101)) then "ok" else "error"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#BatchGetAsync: "Calling it on a standard `Class.GlobalDataStore` or `Class.DataStore` will throw an error."
local Standard = Stores:GetDataStore("CharacterAges")
print("BatchGetAsync on a standard store: " .. (if pcall(Standard.BatchGetAsync, Standard, { "Mars" }) then "ok" else "error"))
