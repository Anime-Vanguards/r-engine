-- parity: loopback
-- RemoteFunction:InvokeClient as the documentation states it (RemoteFunction, scripting/events/remote#server-client-server):
-- the server's call yields until the client's OnClientInvoke returns, gets back the values it returns, and throws when the
-- client's callback throws. Only whether a call errors is printed, never its message.
-- members: RemoteFunction:InvokeClient, RemoteFunction.OnClientInvoke
local Storage = game:GetService("ReplicatedStorage")
--- server
local Player = P.player()
local Function = Instance.new("RemoteFunction")
Function.Name = "DocsInvokeClient"
Function.Parent = Storage
P.meet("ready")
local Returned = table.pack(Function:InvokeClient(Player, "values", 3, "four"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/RemoteFunction#OnClientInvoke: "When the bound function returns, the returned values are sent back to the calling server."
print("returned: " .. Returned.n .. " values, " .. tostring(Returned[1]) .. " " .. tostring(Returned[2]) .. " " .. tostring(Returned[3]))
local Ok = pcall(Function.InvokeClient, Function, Player, "throw")
-- docs: https://create.roblox.com/docs/reference/engine/classes/RemoteFunction#InvokeClient: "If the client throws an error, the server throws the error too."
print("client's callback throws: " .. (if Ok then "ok" else "error"))
-- (a call from a thread of its own: whether it is still waiting when resume returns)
local Thread = coroutine.create(function()
	Function:InvokeClient(Player, "values", 1, "one")
end)
coroutine.resume(Thread)
-- docs: https://create.roblox.com/docs/reference/engine/classes/RemoteFunction: "The code invoking the function **yields** until it receives a response from the recipient."
print("InvokeClient from a new thread, when resume returns: " .. coroutine.status(Thread))
local Deadline = os.clock() + 20
while coroutine.status(Thread) ~= "dead" and os.clock() < Deadline do
	task.wait()
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/RemoteFunction: "The code invoking the function **yields** until it receives a response from the recipient."
print("InvokeClient from a new thread, once the client answered: " .. coroutine.status(Thread))
P.meet("done")
--- client
local Function = Storage:WaitForChild("DocsInvokeClient")
Function.OnClientInvoke = function(Case, A, B)
	if Case == "throw" then
		error("thrown on the client")
	end
	return A + 1, B .. "!", Case
end
P.meet("ready")
P.meet("done")
