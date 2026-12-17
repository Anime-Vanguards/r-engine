-- parity: loopback
-- A data store's reads and writes as the reference states them (GlobalDataStore): a key nothing wrote reads nil and nil, SetAsync
-- returns the version identifier its key info then has, IncrementAsync adds and returns the new value, UpdateAsync writes what
-- its callback returns and nothing when that is nil, and RemoveAsync returns the value it removed, then nil.
-- members: DataStoreService:GetDataStore, GlobalDataStore:GetAsync, GlobalDataStore:SetAsync, GlobalDataStore:IncrementAsync
-- members: GlobalDataStore:UpdateAsync, GlobalDataStore:RemoveAsync, DataStoreKeyInfo.Version
--- server
local Stores = game:GetService("DataStoreService")
local Store = Stores:GetDataStore("docs_store_values")
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#GetDataStore: "Subsequent calls to this method with the same name/scope will return the same object."
print("GetDataStore again, the same object: " .. tostring(Stores:GetDataStore("docs_store_values") == Store))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#GetAsync: "If the key does not exist or if the latest version has been marked as deleted, both return values will be `nil`."
local Value, Info = Store:GetAsync("none")
print("GetAsync of a key nothing wrote: " .. tostring(Value) .. " " .. tostring(Info))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#SetAsync: "The version identifier of the newly created version."
local Version = Store:SetAsync("coins", 50)
Value, Info = Store:GetAsync("coins")
print("GetAsync after SetAsync(50): " .. P.num(Value) .. ", its Version is what SetAsync returned: " .. tostring(Info.Version == Version))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#IncrementAsync: "This function increments the value of a key by the provided amount", "The updated value of the entry in the data store with the given key."
print("IncrementAsync(7): " .. P.num((Store:IncrementAsync("coins", 7))) .. ", then GetAsync: " .. P.num((Store:GetAsync("coins"))))
print("IncrementAsync(-10): " .. P.num((Store:IncrementAsync("coins", -10))) .. ", then GetAsync: " .. P.num((Store:GetAsync("coins"))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#UpdateAsync: "Current value of the key prior to the update.", "The updated value of the entry in the data store with the given key and a `Class.DataStoreKeyInfo` instance"
local Seen
local New, NewInfo = Store:UpdateAsync("coins", function(Old)
	Seen = Old
	return Old * 2
end)
print("UpdateAsync: the callback got " .. P.num(Seen) .. ", the call returned " .. P.num(New) .. " and a " .. NewInfo.ClassName)
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#UpdateAsync: "If the callback returns `nil`, the write operation is cancelled and the value remains unchanged."
Store:UpdateAsync("coins", function()
	return nil
end)
print("GetAsync after a callback that returned nil: " .. P.num((Store:GetAsync("coins"))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#RemoveAsync: "it returns the latest version prior to the remove call"
local Removed, RemovedInfo = Store:RemoveAsync("coins")
print("RemoveAsync: " .. P.num(Removed) .. " and a " .. RemovedInfo.ClassName)
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#RemoveAsync: "`Class.GlobalDataStore:GetAsync()` calls for the key will return `nil`"
Value, Info = Store:GetAsync("coins")
print("GetAsync after RemoveAsync: " .. tostring(Value) .. " " .. tostring(Info))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#RemoveAsync: "If the previous values were already deleted ... the function will return `nil`, `nil`"
Removed, RemovedInfo = Store:RemoveAsync("coins")
print("RemoveAsync again: " .. tostring(Removed) .. " " .. tostring(RemovedInfo))
