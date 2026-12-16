-- BindableFunction as Roblox's reference states it (expected/docs_bindable_function.txt names the page): Invoke passes its
-- arguments to OnInvoke and returns what the callback returns; only the last assigned callback is used; OnInvoke cannot be
-- called directly; an Invoke made before any callback is set does not resume until one is set
-- members: BindableFunction:Invoke, BindableFunction.OnInvoke
local Function = Instance.new("BindableFunction")
print("classname " .. Function.ClassName)

-- "returning any values returned by the callback"; the callback "receives the arguments that you passed to Invoke()"
local Target = Instance.new("Folder")
local SeenTarget = false
Function.OnInvoke = function(A, B, Object)
	SeenTarget = Object == Target
	return A + B, A * B, "done"
end
local Results = table.pack(Function:Invoke(3, 4, Target))
print("invoke-count " .. Results.n)
print("invoke-values " .. P.num(Results[1]) .. " " .. P.num(Results[2]) .. " " .. tostring(Results[3]))
print("invoke-instance-arg " .. tostring(SeenTarget))
-- a callback returning nothing: no values
Function.OnInvoke = function() end
print("invoke-empty " .. select("#", Function:Invoke()))

-- "Only one function can be bound to Invoke() at a time. If you assign multiple functions, only the last one assigned will be used"
local FirstCalls = 0
Function.OnInvoke = function()
	FirstCalls += 1
	return "first"
end
Function.OnInvoke = function()
	return "last"
end
print("invoke-last-assigned " .. tostring(Function:Invoke()) .. " " .. FirstCalls)

-- OnInvoke "can be set multiple times but cannot be called directly"
print("callback-direct-call-ok " .. tostring((pcall(function()
	(Function :: any).OnInvoke(1)
end))))

-- "Invocations will yield until this callback is found and, if it is never set, the script that invoked it will not resume"
local Unset = Instance.new("BindableFunction")
local Got = nil
local Waiting = task.spawn(function()
	Got = Unset:Invoke(5)
end)
P.sync()
task.wait(0.1)
print("invoke-unset " .. coroutine.status(Waiting) .. " " .. tostring(Got))
Unset.OnInvoke = function(X)
	return X * 2
end
P.sync()
task.wait(0.1)
print("invoke-after-set " .. coroutine.status(Waiting) .. " " .. tostring(Got))
