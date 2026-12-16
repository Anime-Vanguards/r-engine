-- SharedTableRegistry as Roblox's reference states it (expected/docs_shared_table_registry.txt names the page):
-- GetSharedTable creating and registering a SharedTable for an unknown name and returning the registered one after,
-- SetSharedTable registering a given table and unregistering on nil
-- members: SharedTableRegistry:GetSharedTable, SharedTableRegistry:SetSharedTable
local Registry = game:GetService("SharedTableRegistry")

-- "If no SharedTable with that name exists, a new SharedTable is created with that name and is returned"
local Fresh = Registry:GetSharedTable("DocsFresh")
print("fresh " .. typeof(Fresh) .. " " .. tostring(Fresh.Key))
Fresh.Key = 7
-- the registered one comes back
print("registered " .. tostring(Registry:GetSharedTable("DocsFresh").Key))

-- SetSharedTable "Registers the provided SharedTable with the specified name"
Registry:SetSharedTable("DocsGiven", SharedTable.new({ Word = "hello" }))
print("given " .. tostring(Registry:GetSharedTable("DocsGiven").Word))
-- replacing a registration
Registry:SetSharedTable("DocsGiven", SharedTable.new({ Word = "again" }))
print("replaced " .. tostring(Registry:GetSharedTable("DocsGiven").Word))
-- "If the provided SharedTable is nil, any existing SharedTable with the specified name is unregistered"
Registry:SetSharedTable("DocsGiven", nil)
local After = Registry:GetSharedTable("DocsGiven")
print("unregistered " .. typeof(After) .. " " .. tostring(After.Word))
Registry:SetSharedTable("DocsFresh", nil)
print("unregistered-fresh " .. tostring(Registry:GetSharedTable("DocsFresh").Key))
Registry:SetSharedTable("DocsFresh", nil)
Registry:SetSharedTable("DocsGiven", nil)
