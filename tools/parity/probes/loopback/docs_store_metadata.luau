-- parity: loopback
-- A key's user ids, metadata and times as the data store guide states them: what SetAsync was given is what GetUserIds and
-- GetMetadata return, a write that gives none clears them, UpdateAsync keeps what its callback returns, and CreatedTime and
-- UpdatedTime are milliseconds since the epoch. An ordered store has no key info.
-- members: DataStoreKeyInfo:GetUserIds, DataStoreKeyInfo:GetMetadata, DataStoreKeyInfo.CreatedTime, DataStoreKeyInfo.UpdatedTime
-- members: DataStoreSetOptions:SetMetadata, DataStoreSetOptions:GetMetadata, DataStoreIncrementOptions:SetMetadata, DataStoreIncrementOptions:GetMetadata
--- server
local Stores = game:GetService("DataStoreService")
local Store = Stores:GetDataStore("docs_store_metadata")
local function Show(Info)
	local Ids = {}
	for _, Id in Info:GetUserIds() do
		table.insert(Ids, tostring(Id))
	end
	return "user ids [" .. table.concat(Ids, " ") .. "], GameElement " .. tostring(Info:GetMetadata().GameElement)
end
-- docs: https://create.roblox.com/docs/cloud-services/data-stores#metadata: "fetches the table of `Class.Player.UserId|UserIds` that you passed to", "fetches user-defined metadata that you passed to"
local Options = Instance.new("DataStoreSetOptions")
Options:SetMetadata({ GameElement = "Fire" })
print("DataStoreSetOptions:GetMetadata: " .. tostring(Options:GetMetadata().GameElement))
local Before = DateTime.now().UnixTimestampMillis
Store:SetAsync("User_1234", 50, { 1234, 5678 }, Options)
local _, Info = Store:GetAsync("User_1234")
print("SetAsync with ids and metadata: " .. Show(Info))
-- docs: https://create.roblox.com/docs/cloud-services/data-stores#metadata: "fetches the time the key was created, formatted as the number of milliseconds since epoch", "fetches the last time the key was updated, formatted as the number of milliseconds since epoch"
-- (the service's clock and the server's need not agree to the second: within ten minutes of it)
local function Near(Millis)
	return math.abs(Millis - Before) < 600000
end
print("CreatedTime and UpdatedTime in milliseconds since the epoch: " .. tostring(Near(Info.CreatedTime)) .. " " .. tostring(Near(Info.UpdatedTime)))
local Created, Updated = Info.CreatedTime, Info.UpdatedTime
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#UpdateAsync: "`Class.DataStoreKeyInfo:GetUserIds()` should be returned unless the existing IDs are being changed", "`Class.DataStoreKeyInfo:GetMetadata()` should be returned unless the existing metadata is being changed"
task.wait(0.5)
local _, Kept = Store:UpdateAsync("User_1234", function(Old, OldInfo)
	return Old + 1, OldInfo:GetUserIds(), OldInfo:GetMetadata()
end)
print("UpdateAsync that returns them: " .. Show(Kept))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreKeyInfo#UpdatedTime: "the date and time the object was last updated"
print("after the update, UpdatedTime later: " .. tostring(Kept.UpdatedTime > Updated))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreKeyInfo#CreatedTime: "the date and time the object was created"
print("after the update, CreatedTime the same: " .. tostring(Kept.CreatedTime == Created))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#UpdateAsync: "otherwise all existing IDs will be cleared", "otherwise all existing metadata will be cleared"
local _, Cleared = Store:UpdateAsync("User_1234", function(Old)
	return Old + 1
end)
print("UpdateAsync that returns the value alone: " .. Show(Cleared))
-- docs: https://create.roblox.com/docs/reference/engine/classes/GlobalDataStore#IncrementAsync: "`Class.DataStoreIncrementOptions` instance that combines multiple additional parameters as custom metadata"
local Increment = Instance.new("DataStoreIncrementOptions")
Increment:SetMetadata({ GameElement = "Water" })
print("DataStoreIncrementOptions:GetMetadata: " .. tostring(Increment:GetMetadata().GameElement))
Store:IncrementAsync("User_1234", 1, { 42 }, Increment)
_, Info = Store:GetAsync("User_1234")
print("IncrementAsync with ids and metadata: " .. Show(Info))
-- docs: https://create.roblox.com/docs/cloud-services/data-stores#metadata: "you must always update metadata definitions with a value, even when there are no changes to the current value. If you don't, you lose the current value."
Store:SetAsync("User_1234", 50)
_, Info = Store:GetAsync("User_1234")
print("SetAsync with no metadata: GameElement " .. tostring(Info:GetMetadata().GameElement))
-- docs: https://create.roblox.com/docs/reference/engine/classes/OrderedDataStore: "`Class.DataStoreKeyInfo` is always `nil` for keys in an `Class.OrderedDataStore`"
local Ordered = Stores:GetOrderedDataStore("docs_store_metadata")
Ordered:SetAsync("User_1234", 5)
local Value, NoInfo = Ordered:GetAsync("User_1234")
print("an ordered store's GetAsync: " .. P.num(Value) .. " " .. tostring(NoInfo))
