-- Roblox's globals as Roblox's reference states them (expected/docs_roblox_globals.txt names the page): Enum the Enums
-- type, game the DataModel at the root, plugin absent outside a plugin, shared a table, workspace the Workspace service,
-- PluginManager and settings functions, UserSettings() the UserSettings object, tick and time numbers (time counting up in
-- a running game), typeof naming Roblox types, and warn returning nothing and writing its arguments joined by spaces as a
-- warning
-- members: game, plugin, workspace, time, typeof, warn
P.sync()

-- Enum: the Enums data type
print("Enum-typeof " .. typeof(Enum))
-- game: the DataModel, the root of the hierarchy
print("game " .. game.ClassName .. " root " .. tostring(game.Parent == nil))
-- plugin: there only where a script runs as a plugin
print("plugin " .. tostring(plugin))
-- shared: a table shared at the same context level
print("shared-type " .. type(shared))
-- workspace: the Workspace service
print("workspace " .. workspace.ClassName .. " service " .. tostring(workspace == game:GetService("Workspace")))
-- PluginManager and settings: functions returning those singletons; UserSettings() the UserSettings object
print("PluginManager-type " .. type(PluginManager))
print("settings-type " .. type(settings))
print("UserSettings " .. UserSettings().ClassName)

-- tick: seconds since the Unix epoch, a number
local Tick = tick()
print("tick " .. type(Tick) .. " positive " .. tostring(Tick > 0))
-- time: seconds since the game instance started running, which in a running game counts up
local Before = time()
print("time " .. type(Before) .. " not-negative " .. tostring(Before >= 0))
task.wait(0.1)
print("time-advances " .. tostring(time() > Before))

-- typeof: Roblox types by name, where type() says "userdata"
print("typeof-Vector3 " .. typeof(Vector3.new(1, 2, 3)))
print("typeof-CFrame " .. typeof(CFrame.new()))
print("typeof-proxy " .. typeof(newproxy()))

-- warn: returns nothing, and writes its arguments joined by spaces, as a warning
local LogService = game:GetService("LogService")
local Warned
local Connection = LogService.MessageOut:Connect(function(Message, Kind)
	if Warned == nil and string.find(Message, "docs-probe-warning", 1, true) then
		Warned = { Message, Kind }
	end
end)
print("warn-returns " .. P.num(select("#", warn("docs-probe-warning", 1, true))))
for _ = 1, 30 do
	if Warned then
		break
	end
	task.wait()
end
Connection:Disconnect()
print("warn-joined " .. tostring(Warned ~= nil and string.sub(Warned[1], -#"docs-probe-warning 1 true") == "docs-probe-warning 1 true"))
print("warn-is-warning " .. tostring(Warned ~= nil and Warned[2] == Enum.MessageType.MessageWarning))
-- not counted (only type, existence, no-error or a read-back): Enum, shared, PluginManager, settings, tick, UserSettings
