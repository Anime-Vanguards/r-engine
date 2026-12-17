-- parity: loopback
-- Listing keys and data stores as the reference states it: by prefix, in pages, a removed key left out when asked, and a cursor
-- that is empty once the last page is reached and goes on from the page it was read at.
-- members: DataStore:ListKeysAsync, DataStoreKey.KeyName, DataStoreKeyPages.Cursor, DataStoreService:ListDataStoresAsync
-- members: DataStoreInfo.DataStoreName, DataStoreInfo.CreatedTime, DataStoreInfo.UpdatedTime, DataStoreListingPages.Cursor
--- server
local Stores = game:GetService("DataStoreService")
local Store = Stores:GetDataStore("docs_list_keys")
for _, Key in { "dog1", "dog2", "dog3", "cat1" } do
	Store:SetAsync(Key, 1)
end
-- (the names on every page, sorted: the order they come in is not documented)
local function All(Pages, Field)
	local Names = {}
	while true do
		for _, Item in Pages:GetCurrentPage() do
			table.insert(Names, Item[Field])
		end
		if Pages.IsFinished then
			break
		end
		Pages:AdvanceToNextPageAsync()
	end
	table.sort(Names)
	return "[" .. table.concat(Names, " ") .. "]"
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStore#ListKeysAsync: "This function returns a `Class.DataStoreKeyPages` object for enumerating through keys of a data store. It accepts an optional `prefix` parameter to only locate keys whose names start with the provided prefix."
print("every key: " .. All(Store:ListKeysAsync(), "KeyName"))
print("prefix do: " .. All(Store:ListKeysAsync("do"), "KeyName"))
print("prefix cow: " .. All(Store:ListKeysAsync("cow"), "KeyName"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStore#ListKeysAsync: "Number of items to be returned in each page."
local Pages = Store:ListKeysAsync("", 3)
print("pages of 3: " .. #Pages:GetCurrentPage() .. " keys, finished " .. tostring(Pages.IsFinished))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreKeyPages#Cursor: "a non-empty cursor is sent as the exclusive start key so the request returns the keys that follow the current page"
local Got = {}
for _, Item in Pages:GetCurrentPage() do
	Got[Item.KeyName] = true
end
local Rest = Store:ListKeysAsync("", 3, Pages.Cursor):GetCurrentPage()
print("a new listing from its Cursor: " .. #Rest .. " key, one the first page had: " .. tostring(Got[Rest[1].KeyName] == true))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreKeyPages#Cursor: "The cursor is cleared once there are no more keys to return, at which point `Class.Pages.IsFinished` becomes `true`."
print("the first page's Cursor empty: " .. tostring(Pages.Cursor == ""))
Pages:AdvanceToNextPageAsync()
print("the last page: " .. #Pages:GetCurrentPage() .. " key, finished " .. tostring(Pages.IsFinished) .. ", Cursor empty: " .. tostring(Pages.Cursor == ""))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStore#ListKeysAsync: "Exclude deleted keys from being returned."
Store:RemoveAsync("dog2")
print("with deleted keys excluded: " .. All(Store:ListKeysAsync("", 0, "", true), "KeyName"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#ListDataStoresAsync: "It accepts an optional `prefix` parameter to only locate data stores whose names start with the provided prefix.", "Only data stores containing at least one object will be listed via this function."
local Before = DateTime.now().UnixTimestampMillis
for _, Name in { "docs_shop_a", "docs_shop_b", "docs_shop_c" } do
	Stores:GetDataStore(Name):SetAsync("key", 1)
end
Stores:GetDataStore("docs_shop_empty")
print("data stores with prefix docs_shop: " .. All(Stores:ListDataStoresAsync("docs_shop"), "DataStoreName"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#ListDataStoresAsync: "Number of items to be returned in each page."
local Listing = Stores:ListDataStoresAsync("docs_shop", 2)
print("pages of 2: " .. #Listing:GetCurrentPage() .. " stores, finished " .. tostring(Listing.IsFinished) .. ", Cursor empty: " .. tostring(Listing.Cursor == ""))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreListingPages#Cursor: "The cursor is cleared once there are no more data stores to return, at which point `Class.Pages.IsFinished` becomes `true`."
Listing:AdvanceToNextPageAsync()
print("the last page: " .. #Listing:GetCurrentPage() .. " store, finished " .. tostring(Listing.IsFinished) .. ", Cursor empty: " .. tostring(Listing.Cursor == ""))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreInfo#CreatedTime: "when the data store was created in milliseconds since epoch"
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreInfo#UpdatedTime: "the last time the data store was updated in milliseconds since epoch"
local function Shop()
	return Stores:ListDataStoresAsync("docs_shop_a"):GetCurrentPage()[1]
end
local First = Shop()
print("CreatedTime and UpdatedTime in milliseconds since the epoch: " .. tostring(math.abs(First.CreatedTime - Before) < 600000) .. " " .. tostring(math.abs(First.UpdatedTime - Before) < 600000))
task.wait(0.5)
Stores:GetDataStore("docs_shop_a"):SetAsync("key", 2)
local Second = Shop()
print("after another write: CreatedTime the same " .. tostring(Second.CreatedTime == First.CreatedTime) .. ", UpdatedTime later " .. tostring(Second.UpdatedTime > First.UpdatedTime))
