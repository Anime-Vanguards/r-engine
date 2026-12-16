-- parity: loopback
-- What replicates where, as the container services' pages state it (ServerStorage, ServerScriptService, ReplicatedStorage,
-- ReplicatedFirst): what the server puts in ServerStorage or ServerScriptService never reaches the client; what it puts in
-- ReplicatedStorage or ReplicatedFirst does; a change the client makes to a replicated object stays on the client and does
-- not reach the server; and an object the client makes in ReplicatedStorage or ReplicatedFirst does not reach the server.
local Storage = game:GetService("ReplicatedStorage")
local First = game:GetService("ReplicatedFirst")
local function Folder(Name, Parent)
	local Made = Instance.new("Folder")
	Made.Name = Name
	Made.Parent = Parent
	return Made
end
--- server
local ServerStorage = game:GetService("ServerStorage")
local ServerScriptService = game:GetService("ServerScriptService")
Folder("DocsServerStorage", ServerStorage)
Folder("DocsServerScripts", ServerScriptService)
Folder("DocsFirst", First)
local Shared = Instance.new("StringValue")
Shared.Name = "DocsShared"
Shared.Value = "server"
Shared.Parent = Storage
P.player()
P.meet("ready")
-- (the client has changed DocsShared and made its own objects)
P.meet("changed")
for _ = 1, 20 do
	task.wait()
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/ReplicatedStorage: "Any changes that are made on the client persist but aren't replicated to the server."
print("ReplicatedStorage value the client changed, on the server: " .. Shared.Value)
-- docs: https://create.roblox.com/docs/reference/engine/classes/ReplicatedStorage: "Any changes that are made on the client persist but aren't replicated to the server."
print("folder the client made in ReplicatedStorage, on the server: " .. tostring(Storage:FindFirstChild("DocsClientMade") ~= nil))
-- docs: https://create.roblox.com/docs/reference/engine/classes/ReplicatedFirst: "a container whose contents are replicated to all clients (but not back to the server)"
print("folder the client made in ReplicatedFirst, on the server: " .. tostring(First:FindFirstChild("DocsClientMade") ~= nil))
P.meet("done")
--- client
local Shared = Storage:WaitForChild("DocsShared", 30)
local FirstFolder = First:WaitForChild("DocsFirst", 30)
P.meet("ready")
for _ = 1, 20 do
	task.wait()
end
local ServerStorage = game:FindService("ServerStorage")
local ServerScriptService = game:FindService("ServerScriptService")
-- docs: https://create.roblox.com/docs/reference/engine/classes/ServerStorage: "Objects descending from ServerStorage will not replicate to the client"
print("ServerStorage folder on the client: " .. tostring(ServerStorage ~= nil and ServerStorage:FindFirstChild("DocsServerStorage") ~= nil))
-- docs: https://create.roblox.com/docs/reference/engine/classes/ServerScriptService: "The contents are never replicated to player clients at all"
print("ServerScriptService folder on the client: " .. tostring(ServerScriptService ~= nil and ServerScriptService:FindFirstChild("DocsServerScripts") ~= nil))
-- docs: https://create.roblox.com/docs/reference/engine/classes/ReplicatedStorage: "Objects parented to this service are fully replicated to clients"
print("ReplicatedStorage value on the client: " .. tostring(Shared and Shared.Value))
-- docs: https://create.roblox.com/docs/reference/engine/classes/ReplicatedFirst: "a container whose contents are replicated to all clients"
print("ReplicatedFirst folder on the client: " .. tostring(FirstFolder ~= nil))
Shared.Value = "client"
Folder("DocsClientMade", Storage)
Folder("DocsClientMade", First)
P.meet("changed")
for _ = 1, 20 do
	task.wait()
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/ReplicatedStorage: "Any changes that are made on the client persist but aren't replicated to the server."
print("ReplicatedStorage value the client changed, on the client: " .. Shared.Value)
P.meet("done")
