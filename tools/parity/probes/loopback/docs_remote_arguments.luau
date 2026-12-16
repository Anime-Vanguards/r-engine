-- parity: loopback
-- What the documentation's "Argument limitations" for remotes states, each way, printed only as far as the page decides it
-- (https://create.roblox.com/docs/scripting/events/remote#argument-limitations): a table's non-string keys arrive as
-- strings, a function arrives as nil, an array and a dictionary arrive whole, a table arrives (and returns) as a copy,
-- a metatable is lost, and an instance the receiver cannot see arrives as nil.
local Storage = game:GetService("ReplicatedStorage")
local ServerStorage = game:GetService("ServerStorage")
local function Pairs(Value)
	if type(Value) ~= "table" then
		return typeof(Value)
	end
	local Keys = {}
	for K, V in Value do
		table.insert(Keys, tostring(K) .. "=" .. tostring(V))
	end
	table.sort(Keys)
	return table.concat(Keys, " ")
end
--- server
local Player = P.player()
local Event = Instance.new("RemoteEvent")
Event.Name = "Docs"
Event.Parent = Storage
local Function = Instance.new("RemoteFunction")
Function.Name = "DocsFunction"
Function.Parent = Storage
local Seen = {}
Event.OnServerEvent:Connect(function(_, Case, Value)
	if Case == "array" or Case == "dictionary" then
		Seen[Case] = Pairs(Value)
	elseif Case == "function" then
		Seen[Case] = typeof(Value)
	elseif Case == "metatable" then
		Seen[Case] = `Name {tostring(Value.Name)} NumWheels {tostring(Value.NumWheels)} metatable {tostring(getmetatable(Value) ~= nil)}`
	elseif Case == "client part" then
		Seen[Case] = typeof(Value)
	end
end)
Function.OnServerInvoke = function(_, Value)
	return Value
end
P.meet("ready")
local Stored = Instance.new("Part")
Stored.Name = "Stored"
Stored.Parent = ServerStorage
local Key = Instance.new("Folder")
Key.Name = "Key"
Key.Parent = Storage
Event:FireClient(Player, "keys", { [Key] = true })
Event:FireClient(Player, "function", function() end)
Event:FireClient(Player, "server part", Stored)
P.meet("client sent")
-- (a few frames for the handlers of what arrived before the meeting, which run deferred)
for _ = 1, 10 do
	task.wait()
end
print("array from the client: " .. tostring(Seen.array))
print("dictionary from the client: " .. tostring(Seen.dictionary))
print("function from the client: " .. tostring(Seen["function"]))
print("metatable from the client: " .. tostring(Seen.metatable))
print("part made on the client: " .. tostring(Seen["client part"]))
P.meet("done")
--- client
local Event = Storage:WaitForChild("Docs")
local Function = Storage:WaitForChild("DocsFunction")
local Seen = {}
Event.OnClientEvent:Connect(function(Case, Value)
	if Case == "keys" then
		local Kinds = {}
		for K in Value do
			table.insert(Kinds, typeof(K))
		end
		Seen[Case] = table.concat(Kinds, " ")
	else
		Seen[Case] = typeof(Value)
	end
end)
P.meet("ready")
local Car = {}
Car.NumWheels = 4
Car.__index = Car
local Truck = setmetatable({ Name = "MyTruck" }, Car)
local Part = Instance.new("Part")
Part.Parent = workspace
Event:FireServer("array", { "Sword", "Bow" })
Event:FireServer("dictionary", { CharName = "Diva Dragonslayer", CharClass = "Rogue" })
Event:FireServer("function", function() end)
Event:FireServer("metatable", Truck)
Event:FireServer("client part", Part)
local Inventory = { "Sword", "Bow" }
local Returned = Function:InvokeServer(Inventory)
P.meet("client sent")
for _ = 1, 10 do
	task.wait()
end
print("table key from the server: " .. tostring(Seen.keys))
print("function from the server: " .. tostring(Seen["function"]))
print("part in ServerStorage from the server: " .. tostring(Seen["server part"]))
print("returned table is a copy: " .. tostring(Returned ~= Inventory and type(Returned) == "table"))
print("returned array: " .. Pairs(Returned))
P.meet("done")
