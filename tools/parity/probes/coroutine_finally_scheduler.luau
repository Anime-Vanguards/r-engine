-- coroutine.finally on threads the task scheduler resumes (task.spawn, task.defer, a resumption after task.wait, an event's
-- handler) rather than coroutine.resume: whether and when a callback runs when such a thread returns or raises, what it is
-- given, whether the error is logged before it runs, and what coroutine.status and coroutine.close answer for the thread after.
local LogService = game:GetService("LogService")
P.sync()
local Escaped = string.gsub(P.chunk(), "[%^%$%(%)%%%.%[%]%*%+%-%?]", "%%%0")
local Seen = {}
local Listener = LogService.MessageOut:Connect(function(Message, Kind)
	if Kind == Enum.MessageType.MessageError or Kind == Enum.MessageType.MessageWarning then
		local Text = string.split(Message, "\n")[1]
		Text = string.gsub(Text, Escaped .. ":(%d+):", function(Line)
			return "@" .. (tonumber(Line) - P.base) .. ":"
		end)
		table.insert(Seen, Text)
	end
end)
local function Logged()
	for _ = 1, 4 do
		task.wait()
	end
	local Text = table.concat(Seen, " | ")
	table.clear(Seen)
	return "[" .. Text .. "]"
end
local function Show(...)
	local Parts = table.pack(...)
	for Index = 1, Parts.n do
		local Value = Parts[Index]
		Parts[Index] = if type(Value) == "string" then P.err(Value) else (string.gsub(tostring(Value), "0x%x+", "ADDR"))
	end
	return "(" .. table.concat(Parts, ",", 1, Parts.n) .. ")"
end
-- whether the last message logged so far holds Marker (the thread's error, logged before the callback ran)
local function LoggedYet(Marker)
	local Ok, History = pcall(function()
		return LogService:GetLogHistory()
	end)
	if not Ok then
		return "history-error"
	end
	local Last = History[#History]
	return if Last and string.find(Last.message, Marker, 1, true) then "logged" else "not-logged"
end

local Order = {}
local function Note(Text)
	table.insert(Order, Text)
end
local function Finally(Name, Marker)
	return function(...)
		Note(Name .. " " .. Show(...) .. (if Marker then " " .. LoggedYet(Marker) else ""))
	end
end
-- a call's outcome, its values as Show writes them (an error's position as the probe's line)
local function Try(Function, ...)
	local Results = table.pack(pcall(Function, ...))
	if Results[1] then
		return "ok " .. Show(table.unpack(Results, 2, Results.n))
	end
	return "error " .. P.err(Results[2])
end
local function Report(Name, Thread)
	Note("status " .. coroutine.status(Thread))
	Note("close " .. Try(coroutine.close, Thread))
	Note("status-after " .. coroutine.status(Thread))
	Note("close-again " .. Try(coroutine.close, Thread))
	print(Name .. ": " .. table.concat(Order, "; ") .. " " .. Logged())
	table.clear(Order)
end

-- task.spawn, raising before it first yields (with the error's position, and without)
local Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), Finally("finally", "spawn-error-a"))
	Note("body")
	error("spawn-error-a")
end)
Note("spawned")
Report("spawn-error", Thread)

Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), Finally("finally", "spawn-error-b"))
	error("spawn-error-b", 0)
end)
Note("spawned")
Report("spawn-error-plain", Thread)

-- without a callback, for comparison: raising before it first yields, and after task.wait
Thread = task.spawn(function()
	error("plain-error")
end)
Report("spawn-error-no-callback", Thread)

Thread = task.spawn(function()
	task.wait()
	error("plain-wait-error", 0)
end)
task.wait(0.1)
Report("wait-error-no-callback", Thread)

-- task.spawn, raising a value that is no string
Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), Finally("finally"))
	error({ "table" })
end)
Note("spawned")
Report("spawn-error-table", Thread)

-- task.spawn, returning values
Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), Finally("finally"))
	return 1, "two"
end)
Note("spawned")
Report("spawn-return", Thread)

-- task.spawn, two callbacks: their order
Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), Finally("first"))
	coroutine.finally(coroutine.running(), Finally("second"))
	error("spawn-error-c", 0)
end)
Report("spawn-two", Thread)

-- raising after task.wait (resumed by the scheduler), and returning after it
Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), Finally("finally", "wait-error"))
	task.wait()
	Note("woke")
	error("wait-error", 0)
end)
Note("spawned")
task.wait(0.1)
Note("waited")
Report("wait-error", Thread)

Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), Finally("finally"))
	task.wait()
	return 3
end)
task.wait(0.1)
Report("wait-return", Thread)

-- task.defer, raising
Thread = task.defer(function()
	coroutine.finally(coroutine.running(), Finally("finally", "defer-error"))
	error("defer-error", 0)
end)
Note("deferred")
task.wait(0.1)
Report("defer-error", Thread)

-- a callback registered from another thread, on a thread waiting in task.wait that then raises
Thread = task.spawn(function()
	task.wait()
	error("outside-error", 0)
end)
coroutine.finally(Thread, Finally("finally", "outside-error"))
task.wait(0.1)
Report("outside-error", Thread)

-- an event's handler, raising
local Event = Instance.new("BindableEvent")
local Handler
Event.Event:Connect(function()
	Handler = coroutine.running()
	coroutine.finally(Handler, Finally("finally", "handler-error"))
	error("handler-error", 0)
end)
Event:Fire()
task.wait(0.1)
Report("handler-error", Handler)

-- an event's handler, returning: the callback, and whether the next run of a handler reuses the thread
local Returning = Instance.new("BindableEvent")
local Runs = {}
Returning.Event:Connect(function(Run)
	table.insert(Runs, coroutine.running())
	Note("run " .. Run)
	if Run == 1 then
		coroutine.finally(coroutine.running(), Finally("finally"))
	end
	return Run
end)
Returning:Fire(1)
task.wait(0.1)
Returning:Fire(2)
task.wait(0.1)
Note("same-thread " .. tostring(Runs[1] == Runs[2]))
Report("handler-return", Runs[1])

-- task.cancel on a thread waiting in task.wait
Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), Finally("finally"))
	task.wait(10)
end)
Note("cancel " .. Try(task.cancel, Thread))
Report("cancel-waiting", Thread)

-- a callback that raises, on a thread that returns
Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), function(...)
		Note("raising " .. Show(...))
		error("callback-error", 0)
	end)
	return 4
end)
Note("spawned")
Report("callback-error", Thread)

-- a callback that yields, on a thread that raises
Thread = task.spawn(function()
	coroutine.finally(coroutine.running(), function(...)
		Note("yielding " .. Show(...))
		task.wait()
		Note("yield-resumed")
	end)
	error("yield-error", 0)
end)
Note("spawned")
task.wait(0.1)
Report("callback-yield", Thread)

-- coroutine.resume, for comparison: Luau's own path
Thread = coroutine.create(function()
	coroutine.finally(coroutine.running(), Finally("finally"))
	error("resume-error", 0)
end)
Note("resume " .. Try(coroutine.resume, Thread))
Report("resume-error", Thread)

Listener:Disconnect()
