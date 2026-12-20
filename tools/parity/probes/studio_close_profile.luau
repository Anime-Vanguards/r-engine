-- debug.profileend "Stops profiling for the most recent MicroProfiler label that debug.profilebegin() opened": what a script sees of
-- it, which the reference leaves open: its results, a call with no label open, more ends than begins, ends after a yield and in
-- another thread, and arguments it does not take, of any type. What it writes to the Output window comes back through LogService.MessageOut.
-- members: debug.profileend
local LogService = game:GetService("LogService")
P.sync()
local Logged = {}
local Connection = LogService.MessageOut:Connect(function(Message, Kind)
	if string.find(Message, "profile", 1, true) or string.find(Message, "Profile", 1, true) then
		table.insert(Logged, Kind.Name .. " " .. Message)
	end
end)
print("results " .. P.try(function()
	debug.profilebegin("DocsProbeA")
	return select("#", debug.profileend())
end))
print("nothing open " .. P.try(function()
	return select("#", debug.profileend())
end))
print("nested " .. P.try(function()
	debug.profilebegin("DocsProbeOuter")
	debug.profilebegin("DocsProbeInner")
	debug.profileend()
	debug.profileend()
	return "closed both"
end))
print("one more " .. P.try(function()
	debug.profilebegin("DocsProbeB")
	debug.profileend()
	debug.profileend()
	return "closed"
end))
print("arguments " .. P.try(function()
	debug.profilebegin("DocsProbeC")
	return select("#", debug.profileend("DocsProbeC", 5))
end))
print("wrong types " .. P.try(function()
	debug.profilebegin("DocsProbeF")
	local A = select("#", debug.profileend({}))
	debug.profilebegin("DocsProbeG")
	local B = select("#", debug.profileend(nil, true))
	return A, B
end))
print("after a yield " .. P.try(function()
	debug.profilebegin("DocsProbeD")
	task.wait()
	return select("#", debug.profileend())
end))
local Other = "not run"
task.spawn(function()
	Other = P.try(function()
		return select("#", debug.profileend())
	end)
end)
print("another thread " .. Other)
print("coroutine " .. P.try(function()
	debug.profilebegin("DocsProbeE")
	local Ok, Result = coroutine.resume(coroutine.create(function()
		debug.profileend()
		return "ended"
	end))
	debug.profileend()
	return Ok, Result
end))
for _ = 1, 3 do
	task.wait()
end
Connection:Disconnect()
print("logged " .. #Logged)
for _, Line in Logged do
	print("log " .. P.err(Line))
end
