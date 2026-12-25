local testing = require("@r-engine/testing")
local fs = require("@lune/fs")
local serde = require("@lune/serde")
local process = require("@lune/process")
local roblox = require("@lune/roblox")
local luau = require("@lune/luau")
assert(require("@r-engine/testing") == testing)
local dir = process.args[1] .. "/"

local first, second = testing.clock(), testing.clock()
local original = os.clock
local env = {}
first.install(env)
assert(env.task == first.task and env.wait == first.task.wait)
assert(env.os ~= os and env.os.clock() == 0 and env.elapsedTime() == 0)
local events = {}
local task = first.task
task.spawn(function()
	local elapsed = task.wait(0.5)
	assert(elapsed == 0.5 and first.now() == 0.5)
	task.delay(0.5, function()
		table.insert(events, env.tick())
	end)
end)
task.defer(function() table.insert(events, env.time()) end)
task.delay(1, table.insert, events, "earlier")
task.cancel(task.delay(1, error, "cancelled"))
first.advance(0)
assert(#events == 1 and events[1] == 0)
first.advance(2)
assert(#events == 3 and events[2] == "earlier" and events[3] == 1)
assert(first.now() == 2 and second.now() == 0 and os.clock == original)
assert(not pcall(first.advance, -1))
task.defer(error, "timer failure")
local ok, err = pcall(first.advance)
assert(not ok and string.find(tostring(err), "timer failure", 1, true))
first.advance(1)
assert(first.now() == 3)
task.spawn(function() assert(task.wait() == 1 / 60) end)
first.advance()

-- New work at the current deadline joins the back of the tie, even if
-- the callback that scheduled it fails and drain resumes on another call.
local clock, order = testing.clock(), {}
clock.task.delay(3, table.insert, order, 3)
clock.task.delay(1, function()
	clock.task.defer(table.insert, order, 2)
	error("interrupt the drain")
end)
clock.task.delay(1, table.insert, order, 1)
assert(not pcall(clock.advance, 3) and clock.now() == 1)
clock.advance(0)
assert(table.concat(order, ",") == "1,2")
clock.advance(2)
assert(table.concat(order, ",") == "1,2,3")

local map = {
	name = "Project",
	className = "DataModel",
	children = {
		{
			name = "ReplicatedStorage",
			className = "ReplicatedStorage",
			children = {
				{ name = "Source", className = "ModuleScript", filePaths = { "module.luau" } },
				{
					name = "Fixture",
					className = "Model",
					filePaths = { "fixture.rbxm" },
					children = { { name = "Runner", className = "Script" } },
				},
			},
		},
	},
}
fs.writeFile(dir .. "map.json", serde.encode("json", map))
fs.writeFile(dir .. "module.luau", "return 3")
local transforms = 0
local project = testing.project("map.json", {
	root = dir,
	transform = function(source, file)
		assert(file == "module.luau")
		transforms += 1
		return source .. " + 1"
	end,
})
-- The binary is deliberately absent. A script-only mount must not read it.
local a = project:mount()
local service = a.game:GetService("ReplicatedStorage")
assert(service == a.services.ReplicatedStorage)
assert(service.Fixture.Runner.ClassName == "Script")
service.Source:Destroy()
a.files["ReplicatedStorage/Source"] = nil
local model = roblox.Instance.new("Model")
local part = roblox.Instance.new("Part")
part.Name = "Sample"
part.Anchored = true
part.Parent = model
fs.writeFile(dir .. "fixture.rbxm", roblox.serializeModel({ model }))
local b = project:mount({ "ReplicatedStorage/Fixture" })
assert(b.game ~= a.game and b.services.ReplicatedStorage.Source.ClassName == "ModuleScript")
assert(b.services.ReplicatedStorage.Fixture.Sample.Anchored)
local file = b.files["ReplicatedStorage/Source"]
assert(file == "module.luau" and luau.load(project:bytecode(file))() == 4)
assert(luau.load(project:bytecode(file))() == 4 and transforms == 1)
assert(not project:mount().services.ReplicatedStorage.Fixture:FindFirstChild("Sample"))
assert(not pcall(project.mount, project, { "missing" }))
print("OK")
