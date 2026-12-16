-- coroutine as Roblox's reference states it (expected/docs_coroutine.txt names the page): create's suspended thread that
-- runs nothing until resumed, resume's arguments, results and errors, yield's values both ways, the four status strings,
-- running inside and outside a coroutine, isyieldable in a coroutine, through pcall, in a metamethod and in a C function's
-- callback, wrap's results without the boolean and its raised error, close's results and dead state, and finally's
-- callbacks: their status strings and values, LIFO order, at most once, on the calling thread before resume returns, a
-- callback's error, a dead coroutine and a wrapped one
-- members: coroutine.close, coroutine.create, coroutine.finally, coroutine.isyieldable, coroutine.resume, coroutine.running
-- members: coroutine.status, coroutine.wrap, coroutine.yield
local function Values(...)
	local Parts = table.pack(...)
	for Index = 1, Parts.n do
		local Value = Parts[Index]
		Parts[Index] = if type(Value) == "number" then P.num(Value) else tostring(Value)
	end
	return table.concat(Parts, " ", 1, Parts.n)
end

-- create: a thread in the suspended state that does not run until resumed
local Ran = false
local Co = coroutine.create(function(A, B)
	Ran = true
	return A + B
end)
print("create-type " .. type(Co))
print("create-status " .. coroutine.status(Co))
print("create-not-run " .. tostring(Ran))
-- resume: the arguments go to the body; true plus the body's results
print("resume-return " .. Values(coroutine.resume(Co, 2, 3)))
print("resume-ran " .. tostring(Ran))
print("status-finished " .. coroutine.status(Co))
-- a dead coroutine cannot be used further: resume returns false and an error message
local DeadOk, DeadMessage = coroutine.resume(Co)
print("resume-dead " .. tostring(DeadOk) .. " " .. type(DeadMessage))

-- yield: its arguments are resume's extra results, and the next resume's arguments are yield's results
local Got = {}
local Yielder = coroutine.create(function(First)
	table.insert(Got, First)
	local Second, Third = coroutine.yield(First * 2, "y")
	table.insert(Got, Second)
	table.insert(Got, Third)
	return "end"
end)
print("yield-first " .. Values(coroutine.resume(Yielder, 5)))
print("status-yielded " .. coroutine.status(Yielder))
print("yield-second " .. Values(coroutine.resume(Yielder, "a", "b")))
print("yield-received " .. table.concat(Got, " "))
print("status-returned " .. coroutine.status(Yielder))

-- an error: resume returns false plus the error (level 0 adds no position)
local Failing = coroutine.create(function()
	error("boom", 0)
end)
print("resume-error " .. Values(coroutine.resume(Failing)))
print("status-errored " .. coroutine.status(Failing))

-- status: "running" for the coroutine that calls it, "normal" for one that resumed another
local Outer
local Seen = {}
Outer = coroutine.create(function()
	table.insert(Seen, coroutine.status(Outer))
	local Inner = coroutine.create(function()
		table.insert(Seen, coroutine.status(Outer))
	end)
	coroutine.resume(Inner)
end)
coroutine.resume(Outer)
print("status-running-normal " .. table.concat(Seen, " "))

-- running: the coroutine itself inside one made by create or wrap; outside any coroutine, a thread, never nil
local Main = coroutine.running()
print("running-outside " .. type(Main))
local Self
Self = coroutine.create(function()
	return coroutine.running() == Self
end)
print("running-inside " .. Values(coroutine.resume(Self)))
local Wrapped = coroutine.wrap(function()
	local Running = coroutine.running()
	return type(Running), Running ~= Main, coroutine.status(Running)
end)
print("running-wrap " .. Values(Wrapped()))

-- isyieldable: true in a coroutine, through pcall too; false in a metamethod and in a C function's callback
local Yieldable = {}
coroutine.resume(coroutine.create(function()
	table.insert(Yieldable, tostring(coroutine.isyieldable()))
	pcall(function()
		table.insert(Yieldable, tostring(coroutine.isyieldable()))
	end)
	local Meta = setmetatable({}, {
		__index = function()
			return coroutine.isyieldable()
		end,
	})
	table.insert(Yieldable, tostring(Meta.anything))
	local InSort
	table.sort({ 2, 1 }, function(A, B)
		InSort = coroutine.isyieldable()
		return A < B
	end)
	table.insert(Yieldable, tostring(InSort))
end))
print("isyieldable coroutine " .. Yieldable[1] .. " pcall " .. Yieldable[2] .. " metamethod " .. Yieldable[3] .. " c-callback " .. Yieldable[4])

-- wrap: the arguments act as resume's, the values come back without the boolean, and an error is raised on the call
local Counter = coroutine.wrap(function(Start)
	local Step = coroutine.yield(Start)
	coroutine.yield(Start + Step)
	return "done"
end)
print("wrap-type " .. type(Counter))
print("wrap-first " .. Values(Counter(10)))
print("wrap-second " .. Values(Counter(5)))
print("wrap-return " .. Values(Counter()))
local Thrown = { "error object" }
local Raising = coroutine.wrap(function()
	error(Thrown)
end)
local RaisedOk, Raised = pcall(Raising)
print("wrap-error " .. tostring(RaisedOk) .. " same-object " .. tostring(Raised == Thrown))

-- close: true and dead for a suspended coroutine; false plus the error for one in an error state; never resumed after
local Closable = coroutine.create(function()
	coroutine.yield()
	print("closed coroutine resumed")
end)
coroutine.resume(Closable)
print("close-suspended " .. Values(coroutine.close(Closable)))
print("close-status " .. coroutine.status(Closable))
print("close-then-resume " .. tostring((coroutine.resume(Closable))))
local Erroring = coroutine.create(function()
	error("bad", 0)
end)
coroutine.resume(Erroring)
print("close-errored " .. Values(coroutine.close(Erroring)))
local Finished = coroutine.create(function() end)
coroutine.resume(Finished)
print("close-finished " .. Values(coroutine.close(Finished)))
local Fresh = coroutine.create(function() end)
print("close-fresh " .. Values(coroutine.close(Fresh)) .. " " .. coroutine.status(Fresh))
-- a running coroutine cannot be closed
local SelfClose
SelfClose = coroutine.create(function()
	return pcall(coroutine.close, SelfClose)
end)
local _, SelfCloseOk = coroutine.resume(SelfClose)
print("close-running " .. tostring(SelfCloseOk))

-- finally: callback("finished", ...results), LIFO, before resume returns, on the calling thread
local Log = {}
local Watched = coroutine.create(function()
	return 1, "two"
end)
coroutine.finally(Watched, function(...)
	table.insert(Log, "first:" .. Values(...))
end)
coroutine.finally(Watched, function(...)
	table.insert(Log, "second:" .. Values(...))
	table.insert(Log, "caller:" .. tostring(coroutine.running() == Main))
end)
local WatchedResult = Values(coroutine.resume(Watched))
table.insert(Log, "resume:" .. WatchedResult)
print("finally-finished " .. table.concat(Log, " | "))
-- callback("error", err)
local ErrorLog = {}
local WatchedError = coroutine.create(function()
	error("fail", 0)
end)
coroutine.finally(WatchedError, function(...)
	table.insert(ErrorLog, Values(...) .. " n=" .. select("#", ...))
end)
coroutine.resume(WatchedError)
print("finally-error " .. table.concat(ErrorLog, " | "))
-- callback("cancelled"), with no extra values, after coroutine.close; at most once
local CloseLog = {}
local WatchedClose = coroutine.create(function()
	coroutine.yield()
end)
coroutine.resume(WatchedClose)
coroutine.finally(WatchedClose, function(...)
	table.insert(CloseLog, Values(...) .. " n=" .. select("#", ...))
end)
coroutine.close(WatchedClose)
coroutine.close(WatchedClose)
print("finally-close " .. table.concat(CloseLog, " | "))
-- a callback that errors: the remaining callbacks are not invoked, and resume returns false and the callback's error
local StopLog = {}
local WatchedStop = coroutine.create(function()
	return "ok"
end)
coroutine.finally(WatchedStop, function()
	table.insert(StopLog, "earlier")
end)
coroutine.finally(WatchedStop, function()
	error("callback failed", 0)
end)
local StopResult = Values(coroutine.resume(WatchedStop))
print("finally-callback-error " .. StopResult .. " earlier-ran " .. tostring(#StopLog > 0))
-- registering on a dead coroutine raises an error
print("finally-dead-raises " .. tostring(not pcall(coroutine.finally, Watched, function() end)))
-- a wrapped coroutine with callbacks: "cannot run finalizers from a wrapped coroutine"
local WrappedThread
local WrappedFinal = coroutine.wrap(function()
	WrappedThread = coroutine.running()
	coroutine.yield()
end)
WrappedFinal()
coroutine.finally(WrappedThread, function() end)
local WrappedOk, WrappedMessage = pcall(WrappedFinal)
print("finally-wrapped " .. tostring(WrappedOk) .. " " .. tostring(string.find(tostring(WrappedMessage), "cannot run finalizers from a wrapped coroutine", 1, true) ~= nil))
