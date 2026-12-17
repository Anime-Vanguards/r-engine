-- parity: loopback
-- A key's versions as the reference and the versioning guide state them: writes in the same UTC hour overwrite each other,
-- RemoveAsync adds a tombstone and keeps the version before it, ListVersionsAsync lists them in either direction, and
-- GetVersionAsync and GetVersionAtTimeAsync read them.
-- members: DataStore:ListVersionsAsync, DataStore:GetVersionAsync, DataStore:GetVersionAtTimeAsync
-- members: DataStoreObjectVersionInfo.CreatedTime, DataStoreObjectVersionInfo.IsDeleted, DataStoreObjectVersionInfo.Version
-- members: Enum.SortDirection.Ascending, Enum.SortDirection.Descending
--- server
local Store = game:GetService("DataStoreService"):GetDataStore("docs_store_versions")
-- (the writes below belong in one UTC hour: not started in an hour's last 30 seconds)
while DateTime.now().UnixTimestamp % 3600 > 3570 do
	task.wait(1)
end
-- docs: https://create.roblox.com/docs/cloud-services/data-stores/versioning-listing-and-caching#versioning: "Successive writes to a key in the same UTC hour permanently overwrite the previous data."
Store:SetAsync("hourly", "a")
Store:SetAsync("hourly", "b")
Store:SetAsync("hourly", "c")
local Hourly = Store:ListVersionsAsync("hourly"):GetCurrentPage()
print("three writes in an hour: " .. #Hourly .. " version, " .. tostring((Store:GetVersionAsync("hourly", Hourly[#Hourly].Version))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#RemoveAsync: "marks the specified key as deleted by creating a new "tombstone" version of the key", "Older versions of the key remain accessible through `Class.DataStore:ListVersionsAsync()` and `Class.DataStore:GetVersionAsync()`"
local First = Store:SetAsync("key", "first")
task.wait(1.5)
Store:RemoveAsync("key")
local Versions = Store:ListVersionsAsync("key", Enum.SortDirection.Ascending):GetCurrentPage()
print("written, then removed: " .. #Versions .. " versions, IsDeleted " .. tostring(Versions[1].IsDeleted) .. " " .. tostring(Versions[2].IsDeleted))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStore#GetVersionAsync: "A version identifier can be found through `Class.DataStore:ListVersionsAsync()` or alternatively be the identifier returned by `Class.GlobalDataStore:SetAsync()`."
print("the first one's Version is what SetAsync returned: " .. tostring(Versions[1].Version == First))
local Value, Info = Store:GetVersionAsync("key", First)
print("GetVersionAsync of it: " .. tostring(Value) .. ", its key info's Version the same: " .. tostring(Info.Version == First))
print("GetAsync of the removed key: " .. tostring((Store:GetAsync("key"))))
-- docs: https://create.roblox.com/docs/reference/engine/enums/SortDirection: "Orders results from lowest to highest value, or from oldest to newest entry.", "Orders results from highest to lowest value, or from newest to oldest entry."
local Down = Store:ListVersionsAsync("key", Enum.SortDirection.Descending):GetCurrentPage()
print("descending: IsDeleted " .. tostring(Down[1].IsDeleted) .. " " .. tostring(Down[2].IsDeleted) .. ", the last one the first version: " .. tostring(Down[2].Version == First))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreObjectVersionInfo#CreatedTime: "when the version was created in milliseconds since epoch"
local Between = Versions[1].CreatedTime + 500
print("the tombstone's CreatedTime later by a second or more: " .. tostring(Versions[2].CreatedTime - Versions[1].CreatedTime >= 1000))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStore#ListVersionsAsync: "It can optionally filter the returned versions by minimum and maximum timestamp."
print("versions after a time between the two: " .. #Store:ListVersionsAsync("key", Enum.SortDirection.Ascending, Between):GetCurrentPage())
print("versions up to a time between the two: " .. #Store:ListVersionsAsync("key", Enum.SortDirection.Ascending, nil, Between):GetCurrentPage())
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStore#GetVersionAtTimeAsync: "The value of the key that was current at the specified time", "`nil` if no available version was current at the requested time."
print("GetVersionAtTimeAsync between the two: " .. tostring((Store:GetVersionAtTimeAsync("key", Between))))
print("GetVersionAtTimeAsync an hour before the first: " .. tostring((Store:GetVersionAtTimeAsync("key", Between - 3600000))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStore#GetVersionAtTimeAsync: "Must be greater than zero. Must not be more than ten minutes in the future."
print("GetVersionAtTimeAsync at 0: " .. (if pcall(Store.GetVersionAtTimeAsync, Store, "key", 0) then "ok" else "error"))
print("GetVersionAtTimeAsync 20 minutes ahead: " .. (if pcall(Store.GetVersionAtTimeAsync, Store, "key", DateTime.now().UnixTimestampMillis + 1200000) then "ok" else "error"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStore#ListVersionsAsync: "Number of items to be returned in each page."
local Pages = Store:ListVersionsAsync("key", Enum.SortDirection.Ascending, nil, nil, 1)
print("a page of one: " .. #Pages:GetCurrentPage() .. ", finished " .. tostring(Pages.IsFinished))
