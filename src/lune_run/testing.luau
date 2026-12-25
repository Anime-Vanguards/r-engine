--!nonstrict
-- Helpers for isolated tests under r-engine lune and standalone Lune.
local fs = require("@lune/fs")
local luau = require("@lune/luau")
local roblox = require("@lune/roblox")
local serde = require("@lune/serde")

local testing = {}

-- A clock belongs to one environment. Advancing it never drains other
-- clocks or changes the host scheduler (including its timeout watchdog).
function testing.clock()
	local now = 0
	local queue = {}
	local tails = {}
	local tasks = {}
	local frame = 1 / 60
	local advancing = false

	local function schedule(seconds, callback, ...)
		assert(seconds == seconds and seconds < math.huge, "expected a finite delay")
		local thread = if type(callback) == "thread" then callback else coroutine.create(callback)
		local due = now + math.max(0, seconds)
		local event = { due = due, thread = thread, args = table.pack(...) }
		-- A min-heap of ordered lists. Each deadline belongs to just one list,
		-- so its tail lets us append ties in submission order without a search.
		local tail = tails[due]
		tails[due] = event
		if tail then
			event.next = tail.next
			tail.next = event
		elseif queue[1] and due < queue[1].due then
			-- A new earliest timer can go straight in front of the root.
			event.next = queue[1]
			queue[1] = event
		else
			local i = #queue + 1
			while i > 1 do
				local parent = math.floor(i / 2)
				if queue[parent].due < due then break end
				queue[i] = queue[parent]
				i = parent
			end
			queue[i] = event
		end
		return thread
	end

	function tasks.spawn(callback, ...)
		local thread = if type(callback) == "thread" then callback else coroutine.create(callback)
		local ok, err = coroutine.resume(thread, ...)
		if not ok then
			error(debug.traceback(thread, tostring(err)), 0)
		end
		return thread
	end

	function tasks.defer(callback, ...)
		return schedule(0, callback, ...)
	end
	tasks.delay = schedule

	function tasks.cancel(thread)
		coroutine.close(thread)
	end

	function tasks.wait(seconds)
		local duration = if seconds and seconds > 0 then seconds else frame
		schedule(duration, coroutine.running(), duration)
		return coroutine.yield()
	end

	local function pop()
		local event = queue[1]
		if event.next and event.next.due == event.due then
			queue[1] = event.next
		else
			tails[event.due] = nil
			-- The next distinct deadline in this list (or the last heap entry
			-- if the list is empty) must compete with the other lists again.
			local last = event.next or table.remove(queue)
			local i = 1
			while 2 * i <= #queue do
				local child = 2 * i
				if child < #queue and queue[child + 1].due < queue[child].due then
					child += 1
				end
				if last.due < queue[child].due then break end
				queue[i] = queue[child]
				i = child
			end
			if #queue > 0 then queue[i] = last end
		end
		return event
	end

	local function drain(target)
		while #queue > 0 and queue[1].due <= target do
			local event = pop()
			now = event.due
			if coroutine.status(event.thread) ~= "dead" then
				tasks.spawn(event.thread, table.unpack(event.args, 1, event.args.n))
			end
		end
		now = target
	end

	local function advance(seconds)
		assert(not advancing, "cannot advance the clock inside a timer")
		local target = now + (seconds or frame)
		assert(target >= now and target < math.huge, "expected a finite nonnegative advance")
		advancing = true
		local ok, err = pcall(drain, target)
		advancing = false
		if not ok then
			error(err, 0)
		end
	end

	local function read()
		return now
	end

	local function install(env)
		env.task = tasks
		env.wait = tasks.wait
		env.tick = read
		env.time = read
		env.elapsedTime = read
		env.os = table.clone(env.os or os)
		env.os.clock = read
	end

	return { task = tasks, advance = advance, now = read, install = install }
end

local function newInstance(className)
	local ok, instance = pcall(roblox.Instance.new, className)
	return if ok then instance else roblox.Instance.new("Folder")
end

-- Keep the template private. A mount never returns its instances, its
-- path tables or a module result from a previous mount.
local function template(map)
	local files, models, roots = {}, {}, {}
	local function build(node, path)
		local instance = newInstance(node.className)
		instance.Name = node.name
		for _, file in node.filePaths or {} do
			file = file:gsub("\\", "/")
			if file:match("%.luau?$") then
				files[path] = file
			elseif file:match("%.rbxmx?$") then
				models[path] = file
			end
		end
		for _, child in node.children or {} do
			build(child, path .. "/" .. child.name).Parent = instance
		end
		return instance
	end
	for _, node in map.children or {} do
		table.insert(roots, build(node, node.name))
	end
	return { files = files, models = models, roots = roots }
end

local function mount(tree)
	local game = roblox.Instance.new("DataModel")
	local services = {}
	for _, root in tree.roots do
		local ok, service = pcall(game.GetService, game, root.ClassName)
		if ok then
			service.Name = root.Name
			for _, child in root:GetChildren() do
				child:Clone().Parent = service
			end
		else
			service = root:Clone()
			service.Parent = game
		end
		services[root.Name] = service
	end
	return { game = game, services = services, files = table.clone(tree.files) }
end

-- The sourcemap and its filePaths are relative to the project root.
function testing.project(sourcemap, options)
	options = options or {}
	local root = options.root
	local transform = options.transform
	local tree
	local bytecode = {}
	local project = {}

	local function read(file)
		return fs.readFile(if root then root .. "/" .. file else file)
	end

	function project:mount(models)
		tree = tree or template(serde.decode("json", read(sourcemap)))
		local ctx = mount(tree)
		for _, path in models or {} do
			local file = assert(tree.models[path], "no model in sourcemap at " .. path)
			local old
			for name in path:gmatch("[^/]+") do
				old = if old then old:FindFirstChild(name) else ctx.services[name]
				assert(old, "missing model at " .. path)
			end
			local model = assert(roblox.deserializeModel(read(file))[1], "empty model at " .. path)
			model.Name = old.Name
			model.Parent = old.Parent
			if old.Parent == ctx.game then
				ctx.services[path] = model
			end
			old:Destroy()
		end
		return ctx
	end

	-- Cache the compiled script, never its environment or return value.
	function project:bytecode(file)
		local cached = bytecode[file]
		if not cached then
			local source = read(file)
			if transform then
				source = transform(source, file)
			end
			cached = luau.compile(source, { optimizationLevel = 1, debugLevel = 1 })
			bytecode[file] = cached
		end
		return cached
	end

	return project
end

return table.freeze(testing)
