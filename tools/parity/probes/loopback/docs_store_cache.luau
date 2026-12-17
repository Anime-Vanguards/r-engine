-- parity: loopback
-- The data stores' read cache as the caching guide states it: each data store instance keeps what it read for four seconds, so a
-- key another instance (here an all-scopes one) wrote stays as it was, unless DataStoreGetOptions.UseCache is false; its own writes
-- show at once.
-- members: DataStoreGetOptions.UseCache, GlobalDataStore:GetAsync
--- server
local Stores = game:GetService("DataStoreService")
local Options = Instance.new("DataStoreOptions")
Options.AllScopes = true
local Houses = Stores:GetDataStore("docs_cache", "houses")
local All = Stores:GetDataStore("docs_cache", "", Options)
All:SetAsync("houses/house3", "blue")
local Fresh = Instance.new("DataStoreGetOptions")
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreGetOptions#UseCache: "It defaults to `true`."
print("UseCache by default: " .. tostring(Fresh.UseCache))
Fresh.UseCache = false
print("the first read: " .. tostring((Houses:GetAsync("house3"))))
-- docs: https://create.roblox.com/docs/cloud-services/data-stores/versioning-listing-and-caching#caching: "Caching is local to a particular data store instance", "If you change the value of that key in one data store instance and not the other, you end up with inconsistent data."
All:SetAsync("houses/house3", "red")
print("after another instance's write: " .. tostring((Houses:GetAsync("house3"))))
print("in the instance that wrote it: " .. tostring((All:GetAsync("houses/house3"))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreGetOptions#UseCache: "When `false`, the cache is bypassed and the call always retrieves the latest value from the data store backend."
print("with UseCache false: " .. tostring((Houses:GetAsync("house3", Fresh))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#GetAsync: "Keys are cached locally for 4 seconds after the first read."
All:SetAsync("houses/house3", "green")
task.wait(4.5)
print("more than 4 seconds on: " .. tostring((Houses:GetAsync("house3"))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#GetAsync: "Modifications to the key by `Class.GlobalDataStore:SetAsync()` or `Class.GlobalDataStore:UpdateAsync()` apply to the cache immediately"
Houses:SetAsync("house3", "white")
print("after its own SetAsync: " .. tostring((Houses:GetAsync("house3"))))
Houses:UpdateAsync("house3", function(Old)
	return Old .. "r"
end)
print("after its own UpdateAsync: " .. tostring((Houses:GetAsync("house3"))))
