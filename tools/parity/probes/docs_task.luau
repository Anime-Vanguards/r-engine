-- task as Roblox's reference states it (expected/docs_task.txt names the page): spawn calling a function or resuming a
-- thread immediately, with its arguments; defer running at the end of the current resumption point, before the next
-- Heartbeat; delay not before the caller yields, on the very next Heartbeat for a zero duration, after a defer, in the order
-- its durations fall due, with its arguments; wait's default of one step and the elapsed time it returns; cancel stopping a
-- delayed, a deferred and a waiting thread, returning nothing, and refusing the running thread and one that resumed
-- another; desynchronize outside an Actor raising an error
-- members: task.spawn, task.defer, task.delay, task.desynchronize, task.wait, task.cancel
local Log = {}
local function Note(Text)
	table.insert(Log, Text)
end
local function Take()
	local Text = table.concat(Log, ",")
	table.clear(Log)
	return Text
end
local function WaitUntil(Condition)
	for _ = 1, 600 do
		if Condition() then
			return
		end
		task.wait()
	end
end
P.sync()

-- spawn: calls the function immediately, with the arguments after the first, and returns a thread
Note("before")
local Spawned = task.spawn(function(A, B)
	Note("spawned " .. A .. B)
end, "x", "y")
Note("after")
print("spawn-order " .. Take())
print("spawn-returns " .. type(Spawned))
-- a spawned function that yields gives control back to the caller
local Resumed = false
task.spawn(function()
	Note("s1")
	task.wait()
	Note("s2")
	Resumed = true
end)
Note("caller")
WaitUntil(function()
	return Resumed
end)
print("spawn-yield " .. Take())
-- spawn resumes a thread made by coroutine.create, with the arguments
local Co = coroutine.create(function(A)
	Note("co " .. A)
	local B = coroutine.yield()
	Note("co-resumed " .. B)
end)
task.spawn(Co, "1")
Note("between")
task.spawn(Co, "2")
print("spawn-thread " .. Take() .. " status " .. coroutine.status(Co))

-- defer: not now, but at the end of the current resumption point, within the current frame (no Heartbeat between)
local Count, Connection = P.frames()
Note("a")
local Deferred = task.defer(function(V)
	Note("deferred " .. V .. " heartbeats " .. Count())
end, "v")
Note("b")
print("defer-returns " .. type(Deferred))
task.wait()
Note("waited")
Connection:Disconnect()
print("defer-order " .. Take())
-- defer resumes a thread too
local DeferCo = coroutine.create(function(A)
	Note("defer-co " .. A)
end)
task.defer(DeferCo, "z")
Note("now")
task.wait()
print("defer-thread " .. Take())

-- delay: not before the caller yields; zero runs on the very next Heartbeat, so after a defer made later
local DelayDone = false
local Delayed = task.delay(0, function(A, B)
	Note("delayed " .. A .. B)
	DelayDone = true
end, "p", "q")
task.defer(function()
	Note("deferred")
end)
task.spawn(function()
	Note("spawned")
end)
Note("caller")
print("delay-returns " .. type(Delayed))
WaitUntil(function()
	return DelayDone
end)
print("delay-order " .. Take())
-- a zero delay scheduled from a zero delay runs one Heartbeat later
local DelayCount, DelayConnection = P.frames()
local First, Second
task.delay(0, function()
	First = DelayCount()
	task.delay(0, function()
		Second = DelayCount()
	end)
end)
WaitUntil(function()
	return Second ~= nil
end)
DelayConnection:Disconnect()
print("delay-zero-chain-heartbeats " .. P.num(Second - First))
-- delays run in the order their durations fall due
local Due = 0
task.delay(0.3, function()
	Note("late")
	Due += 1
end)
task.delay(0.04, function()
	Note("early")
	Due += 1
end)
WaitUntil(function()
	return Due == 2
end)
print("delay-due-order " .. Take())
-- delay resumes a thread too
local DelayCo = coroutine.create(function(A)
	Note("delay-co " .. A)
end)
task.delay(0, DelayCo, "w")
WaitUntil(function()
	return coroutine.status(DelayCo) == "dead"
end)
print("delay-thread " .. Take())

-- wait: no duration resumes on the very next step; the actual elapsed time is returned, at least the duration
local WaitCount, WaitConnection = P.frames()
task.wait()
local AfterOne = WaitCount()
task.wait()
local AfterTwo = WaitCount()
WaitConnection:Disconnect()
print("wait-default-heartbeats " .. P.num(AfterTwo - AfterOne))
local Elapsed = task.wait(0.1)
print("wait-returns " .. type(Elapsed) .. " at-least-duration " .. tostring(Elapsed >= 0.1))
print("wait-zero-returns " .. type(task.wait(0)))

-- cancel: a delayed thread never runs, and is dead; cancel returns nothing
local CancelledRan = false
local ToCancel = task.delay(0, function()
	CancelledRan = true
end)
local CancelResults = select("#", task.cancel(ToCancel))
print("cancel-returns " .. P.num(CancelResults))
print("cancel-status " .. coroutine.status(ToCancel))
-- a deferred thread never runs
local DeferCancelledRan = false
task.cancel(task.defer(function()
	DeferCancelledRan = true
end))
-- a thread waiting in task.wait never resumes
local WaiterResumed = false
local Waiter = task.spawn(function()
	task.wait()
	WaiterResumed = true
end)
task.cancel(Waiter)
for _ = 1, 5 do
	task.wait()
end
print("cancel-delayed-ran " .. tostring(CancelledRan))
print("cancel-deferred-ran " .. tostring(DeferCancelledRan))
print("cancel-waiting-resumed " .. tostring(WaiterResumed) .. " status " .. coroutine.status(Waiter))
-- the currently executing thread, and one that resumed another coroutine, cannot be cancelled: an error
local SelfResult = "killed"
local SelfThread = coroutine.create(function()
	SelfResult = tostring((pcall(task.cancel, coroutine.running())))
end)
coroutine.resume(SelfThread)
print("cancel-running " .. SelfResult)
local NormalResult = "none"
local OuterThread
OuterThread = coroutine.create(function()
	local Inner = coroutine.create(function()
		NormalResult = tostring((pcall(task.cancel, OuterThread)))
	end)
	coroutine.resume(Inner)
end)
coroutine.resume(OuterThread)
print("cancel-normal " .. NormalResult)

-- desynchronize: a script outside an Actor raises an error
-- (in a thread of its own, so a run where it suspends instead still ends)
local Desynchronized = "suspended"
task.spawn(function()
	Desynchronized = tostring(not pcall(task.desynchronize))
end)
for _ = 1, 3 do
	task.wait()
end
print("desynchronize-outside-actor-raises " .. Desynchronized)
