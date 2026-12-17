-- parity: loopback
-- RemoteFunction:InvokeServer as the documentation states it (scripting/events/remote#client-server-client and
-- #remotefunctions, RemoteFunction): the client's call yields until the callback returns, the callback gets the invoking
-- player first, only the last callback assigned runs, and an invocation made before any callback is assigned waits for one.
-- members: RemoteFunction:InvokeServer, RemoteFunction.OnServerInvoke
local Storage = game:GetService("ReplicatedStorage")
--- server
local Player = P.player()
local Function = Instance.new("RemoteFunction")
Function.Name = "DocsInvokeServer"
local FirstArgument = nil
Function.OnServerInvoke = function()
	return "first callback"
end
Function.OnServerInvoke = function(From, Value)
	FirstArgument = From
	return "last callback", Value
end
Function.Parent = Storage
-- (assigned no callback until the client has invoked it)
local Queued = Instance.new("RemoteFunction")
Queued.Name = "DocsInvokeQueued"
Queued.Parent = Storage
P.meet("ready")
P.meet("invoked")
for _ = 1, 10 do
	task.wait()
end
Queued.OnServerInvoke = function(_, Value)
	return "answered " .. tostring(Value)
end
P.meet("answered")
-- docs: https://create.roblox.com/docs/scripting/events/remote#client-server: "the first parameter of the event handler on the server is always the `Class.Player` object of the client that calls it" (remote callbacks: `RemoteFunction.OnServerInvoke = function(player, args)`)
print("callback's first argument is the invoking player: " .. tostring(FirstArgument == Player))
P.meet("done")
--- client
local Function = Storage:WaitForChild("DocsInvokeServer")
local Queued = Storage:WaitForChild("DocsInvokeQueued")
P.meet("ready")
local QueuedResult = nil
task.spawn(function()
	QueuedResult = Queued:InvokeServer(7)
end)
P.meet("invoked")
local Deadline = os.clock() + 20
while QueuedResult == nil and os.clock() < Deadline do
	task.wait()
end
-- docs: https://create.roblox.com/docs/scripting/events/remote#remotefunctions: "If no callback is assigned to `Class.RemoteFunction.OnServerInvoke|OnServerInvoke` or `Class.RemoteFunction.OnClientInvoke|OnClientInvoke`, Roblox queues invocations until one is."
print("invoked before a callback was assigned: " .. tostring(QueuedResult))
local Returned = table.pack(Function:InvokeServer("sent"))
-- docs: https://create.roblox.com/docs/scripting/events/remote#client-server-client: "Note that if you define multiple callbacks to the same `Class.RemoteFunction`, only the last definition executes."
print("returned: " .. Returned.n .. " values, " .. tostring(Returned[1]) .. ", " .. tostring(Returned[2]))
local Thread = coroutine.create(function()
	Function:InvokeServer("again")
end)
coroutine.resume(Thread)
-- docs: https://create.roblox.com/docs/scripting/events/remote#client-server-client: "the `Class.LocalScript` that invokes the `Class.RemoteFunction` yields until the callback returns"
print("InvokeServer from a new thread, when resume returns: " .. coroutine.status(Thread))
Deadline = os.clock() + 20
while coroutine.status(Thread) ~= "dead" and os.clock() < Deadline do
	task.wait()
end
-- docs: https://create.roblox.com/docs/scripting/events/remote#client-server-client: "the `Class.LocalScript` that invokes the `Class.RemoteFunction` yields until the callback returns"
print("InvokeServer from a new thread, once the callback returned: " .. coroutine.status(Thread))
P.meet("answered")
P.meet("done")
