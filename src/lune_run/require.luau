--!nonstrict
-- One cache and one wait graph per script. Each file gets its own relative path resolver.
local builtins, load = ...
local spawn, defer = builtins["@lune/task"].spawn, builtins["@lune/task"].defer
local running, yield, yieldable = coroutine.running, coroutine.yield, coroutine.isyieldable
local xpcall, error, insert = xpcall, error, table.insert
local traceback, type = debug.traceback, type
local modules, waiting = {}, {}

local function report(message)
	return if type(message) == "string" then traceback(message, 2) else message
end

-- Resume in registration order. A caller may already have resumed independently.
local function wake(module)
	for _, thread in module.waiters do
		if waiting[thread] == module then
			waiting[thread] = nil
			spawn(thread)
		end
	end
	module.waiters = nil
end

-- A module may wait on another task or a child process. Run it on a Luau thread so the wait
-- never crosses a call from Rust, and cancelling a caller leaves the other callers alone.
local function initialize(path, module, chunk)
	module.owner = running()
	module.ok, module.value = xpcall(chunk, report)
	module.owner = nil
	if not module.ok then
		modules[path] = nil
	end
	if module.waiters then
		defer(wake, module)
	end
end

return function(resolve)
	return function(target)
		local builtin = builtins[target]
		if builtin then
			return builtin
		end
		local path = resolve(target)
		local module = modules[path]
		if not module then
			local chunk = load(path)
			module = {}
			modules[path] = module
			local caller = running()
			waiting[caller] = module
			spawn(initialize, path, module, chunk)
			waiting[caller] = nil
		end

		if module.ok == nil then
			local caller = running()
			local dependency = module
			while dependency do
				if dependency.owner == caller then
					error("cyclic require of '" .. path .. "'", 0)
				end
				dependency = waiting[dependency.owner]
			end
			-- A C callback can catch a refused yield and go on to wait for something else.
			if not yieldable() then
				error("attempt to yield across metamethod/C-call boundary", 0)
			end
			waiting[caller] = module
			module.waiters = module.waiters or {}
			insert(module.waiters, caller)
			repeat yield() until module.ok ~= nil
			waiting[caller] = nil
		end
		if not module.ok then
			error(module.value, 0)
		end
		return module.value
	end
end
