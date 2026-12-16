-- The exact error messages that Roblox's reference says are raised but does not quote, for bit32, coroutine, task,
-- utf8, vector, debug and the Luau globals, for Studio to record (each call's outcome through P.try)
-- members: bit32.extract, bit32.replace, coroutine.resume, coroutine.close, coroutine.finally, coroutine.wrap, task.cancel
-- members: task.desynchronize, utf8.codepoint, utf8.codes, utf8.char, vector.clamp, debug.dumpcodesize, assert, error
-- members: rawlen, setmetatable, unpack, require
P.sync()

print("extract-field-32 " .. P.try(bit32.extract, 1, 32))
print("extract-width-0 " .. P.try(bit32.extract, 1, 0, 0))
print("replace-width-past " .. P.try(bit32.replace, 0, 1, 30, 3))
-- coroutine
local Dead = coroutine.create(function() end)
coroutine.resume(Dead)
print("resume-dead " .. P.try(function()
	return coroutine.resume(Dead)
end))
local SelfClose
SelfClose = coroutine.create(function()
	return P.try(coroutine.close, SelfClose)
end)
print("close-running " .. select(2, coroutine.resume(SelfClose)))
print("finally-dead " .. P.try(coroutine.finally, Dead, function() end))
print("wrap-string-error " .. P.try(coroutine.wrap(function()
	error("wrapped failure")
end)))
print("wrap-dead " .. P.try(function()
	local Once = coroutine.wrap(function() end)
	Once()
	Once()
end))
local WrappedThread
local WrappedFinal = coroutine.wrap(function()
	WrappedThread = coroutine.running()
	coroutine.yield()
end)
WrappedFinal()
coroutine.finally(WrappedThread, function() end)
print("finally-wrapped " .. P.try(WrappedFinal))
-- task
local CancelSelf = coroutine.create(function()
	return P.try(task.cancel, coroutine.running())
end)
print("cancel-running " .. tostring(select(2, coroutine.resume(CancelSelf))))
local DesyncResult = "suspended"
task.spawn(function()
	DesyncResult = P.try(task.desynchronize)
end)
for _ = 1, 3 do
	task.wait()
end
print("desynchronize-outside-actor " .. DesyncResult)
-- utf8
print("codepoint-invalid " .. P.try(utf8.codepoint, "\xFF"))
print("codes-invalid " .. P.try(function()
	for _ in utf8.codes("ab\xFF") do
	end
end))
print("char-out-of-range " .. P.try(utf8.char, 0x110000))
print("char-negative " .. P.try(utf8.char, -1))
-- vector
print("clamp-max-below-min " .. P.try(vector.clamp, vector.create(0, 0, 0), vector.create(1, 0, 0), vector.create(0, 1, 1)))
-- debug
print("dumpcodesize " .. P.try(debug.dumpcodesize))
-- globals
print("assert-default " .. P.try(function()
	assert(false)
end))
print("assert-pcall-direct " .. P.try(assert, false))
print("error-nil " .. P.try(error))
print("rawlen-number " .. P.try(rawlen, 5))
print("setmetatable-locked " .. P.try(setmetatable, setmetatable({}, { __metatable = "locked" }), {}))
print("unpack-too-large " .. P.try(unpack, {}, 1, 1e8))
print("require-missing " .. P.try(require, "./DocsProbeModuleThatDoesNotExist"))
