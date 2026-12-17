-- parity: identity=4
-- Actor messages and parallel execution as Roblox's reference states them (expected/docs_parallel_luau.txt names the pages):
-- BindToMessage's callback runs "in a serial execution context", BindToMessageParallel's "in a parallel" one, SendMessage sends a
-- topic's message to the Actor "asynchronously"; ConnectParallel's callback "is executed in a desynchronized state"; synchronize
-- goes on "in the next serial execution phase", and does nothing in one; "if a script outside of an Actor calls this method, an
-- error will be raised". A phase is told by desynchronize, which suspends a serial thread and "returns immediately" in a parallel
-- one. The Actor's script is a LocalScript the probe writes (identity 4 writes Source).
-- members: Actor:BindToMessage, Actor:BindToMessageParallel, Actor:SendMessage, RBXScriptSignal:ConnectParallel
-- members: task.synchronize
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Home = game:GetService("Players").LocalPlayer:WaitForChild("PlayerScripts")
local Shared = SharedTable.new()
game:GetService("SharedTableRegistry"):SetSharedTable("DocsParallel", Shared)
local Actor = Instance.new("Actor")
local Worker = Instance.new("LocalScript")
Worker.Source = [[
local Shared = game:GetService("SharedTableRegistry"):GetSharedTable("DocsParallel")
local Actor = script:GetActor()
-- whether a call let deferred threads run before it returned
local function Waits(Function)
	local Later = false
	task.defer(function()
		Later = true
	end)
	Function()
	return Later
end
-- (a serial thread is parallel after it)
local function Phase()
	return if Waits(task.desynchronize) then "serial" else "parallel"
end
Actor:BindToMessage("Serial", function(A, B)
	Shared.Serial = Phase() .. " " .. tostring(A) .. " " .. tostring(B)
end)
Actor:BindToMessageParallel("Parallel", function(A, B)
	Shared.Parallel = Phase() .. " " .. tostring(A) .. " " .. tostring(B)
end)
-- two callbacks of one message, both parallel: what follows synchronize comes after every parallel part
local Order = {}
for _ = 1, 2 do
	Actor:BindToMessageParallel("Order", function()
		table.insert(Order, "parallel")
		task.synchronize()
		table.insert(Order, "serial")
		local Again = Waits(task.synchronize)
		if #Order == 4 then
			Shared.Synchronized = `{table.concat(Order, " ")}; again waits {Again}`
		end
	end)
end
local Connection
Connection = game:GetService("RunService").Heartbeat:ConnectParallel(function()
	Shared.Connected = Phase()
	task.synchronize()
	Connection:Disconnect()
end)
Shared.Ready = true
]]
Worker.Parent = Actor
Actor.Parent = Home
while not Shared.Ready do
	task.wait()
end
Show("send", function()
	Actor:SendMessage("Serial", 1, "a")
	local Now = Shared.Serial
	Actor:SendMessage("Parallel", 2, "b")
	Actor:SendMessage("Order")
	Actor:SendMessage("Nobody", 3)
	task.wait(0.2)
	return `asynchronous {Now == nil}`
end)
for _, Name in { "Serial", "Parallel", "Synchronized", "Connected" } do
	Show(string.lower(Name), function()
		return Shared[Name]
	end)
end
Show("outside-an-actor", function()
	return `raises {not pcall(task.synchronize)}`
end)
