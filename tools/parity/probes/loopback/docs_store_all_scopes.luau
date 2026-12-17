-- parity: loopback
-- DataStoreOptions.AllScopes as the reference and the guide state it: an all-scopes store's keys are "scope/key", listed with
-- their scope; a key without one raises, and so does a scope beside AllScopes.
-- members: DataStoreOptions.AllScopes
--- server
local Stores = game:GetService("DataStoreService")
local Options = Instance.new("DataStoreOptions")
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreOptions#AllScopes: "Default value is `false`."
print("AllScopes by default: " .. tostring(Options.AllScopes))
Options.AllScopes = true
Stores:GetDataStore("docs_scopes", "houses"):SetAsync("house3", "blue")
-- docs: https://create.roblox.com/docs/cloud-services/data-stores/versioning-listing-and-caching#scopes: "The default scope (if no scope is given) is `global`."
Stores:GetDataStore("docs_scopes"):SetAsync("player_data_1234", "saved")
local All = Stores:GetDataStore("docs_scopes", "", Options)
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreOptions#AllScopes: "`Class.DataStore:ListKeysAsync()` returns keys such as `global/player_data_1234` or `houses/house3`."
local Names = {}
for _, Key in All:ListKeysAsync():GetCurrentPage() do
	table.insert(Names, Key.KeyName)
end
table.sort(Names)
print("ListKeysAsync: " .. table.concat(Names, " "))
-- docs: https://create.roblox.com/docs/cloud-services/data-stores/versioning-listing-and-caching#allscopes-property: "You can then use the `Class.DataStoreKey.KeyName|KeyName` property of a list item for common data store operations like"
print("GetAsync(houses/house3): " .. tostring((All:GetAsync("houses/house3"))))
print("RemoveAsync(houses/house3): " .. tostring((All:RemoveAsync("houses/house3"))))
-- docs: https://create.roblox.com/docs/cloud-services/data-stores/versioning-listing-and-caching#allscopes-property: "`gold/player_34545` is acceptable with gold as the scope, but `player_34545` leads to an error"
print("SetAsync(gold/player_34545): " .. (if pcall(All.SetAsync, All, "gold/player_34545", 1) then "ok" else "error"))
print("the scope gold then holds player_34545: " .. tostring((Stores:GetDataStore("docs_scopes", "gold"):GetAsync("player_34545"))))
print("SetAsync(player_34545): " .. (if pcall(All.SetAsync, All, "player_34545", 1) then "ok" else "error"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreOptions#AllScopes: "passing a non-empty scope throws an error"
print("GetDataStore with a scope and AllScopes: " .. (if pcall(Stores.GetDataStore, Stores, "docs_scopes", "houses", Options) then "ok" else "error"))
