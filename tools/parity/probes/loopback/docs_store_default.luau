-- parity: loopback
-- The default data store as the reference states it (GetGlobalDataStore: one store, apart from the named ones), and
-- DataStoreOptions:SetExperimentalFeatures, which changes nothing about a store made with the options.
-- members: DataStoreService:GetGlobalDataStore, DataStoreOptions:SetExperimentalFeatures
--- server
local Stores = game:GetService("DataStoreService")
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#GetGlobalDataStore: "Returns the default data store."
Stores:GetGlobalDataStore():SetAsync("docs_default", "kept")
print("the default store, gotten again: " .. tostring((Stores:GetGlobalDataStore():GetAsync("docs_default"))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreService#GetGlobalDataStore: "If you want to access a specific **named** data store instead, you should use the `Class.DataStoreService:GetDataStore()|GetDataStore()` function."
print("the same key in a named store: " .. tostring((Stores:GetDataStore("docs_named"):GetAsync("docs_default"))))
-- docs: https://create.roblox.com/docs/reference/engine/classes/DataStoreOptions#SetExperimentalFeatures: "Calling this method has no observable effect on runtime behavior."
local Options = Instance.new("DataStoreOptions")
Options:SetExperimentalFeatures({ docsFeature = true })
local Made = Stores:GetDataStore("docs_experimental", "global", Options)
Made:SetAsync("key", 12)
print("a store made with experimental features reads " .. tostring((Made:GetAsync("key"))) .. ", the store made without " .. tostring((Stores:GetDataStore("docs_experimental"):GetAsync("key"))))
P.meet("done")
--- client
P.meet("done")
