-- parity: sources
-- printidentity as a game's scripts meet it (identity 2, the script's own and that of everything it starts): its line in Output
-- (LogService.MessageOut, so the engines' own lines are read, not a collector's) from the script's own thread, a module chunk it requires
-- and that module's function, what it spawns, defers, delays and wraps, a handler it connects (fired by it and by another script), a
-- callback it sets (invoked by the other script), the other script itself, a module that script required first, and that script's handler
-- fired from here; the prefix's forms and what the call returns. Lines are sorted (deferred threads may run in either order); each names
-- its scope. (The number Studio's own code gets, a command bar's or a plugin's, is no part of a game: no line asks it.)
local RS = game:GetService("ReplicatedStorage")
local IS_SERVER = game:GetService("RunService"):IsServer()
local Holder = game:GetService(if IS_SERVER then "ServerScriptService" else "ReplicatedFirst")
for _, Old in { "PiLog", "PiMod", "PiShared", "PiGameMod", "PiEvent", "PiFn", "PiGame" } do
	local Found = RS:FindFirstChild(Old) or Holder:FindFirstChild(Old)
	if Found then
		Found:Destroy()
	end
end
local Seen, Format, Case = {}, {}, nil
local Listen = game:GetService("LogService").MessageOut:Connect(function(Message, Kind)
	local Marker = string.match(Message, "^pi%-case (%S+)")
	if Marker then
		Case = if Marker == "end" then nil else Marker
	elseif string.find(Message, "^pi ") then
		table.insert(Seen, Message .. " [" .. tostring(Kind) .. "]")
	elseif Case then
		table.insert(Format, Case .. ": " .. Message .. " [" .. tostring(Kind) .. "]")
	end
end)
local Log = Instance.new("Folder")
Log.Name = "PiLog"
Log.Parent = RS
local function waitFor(Name)
	local Since = os.clock()
	while Log:GetAttribute(Name) == nil and os.clock() - Since < 8 do
		task.wait()
	end
	return Log:GetAttribute(Name)
end

-- the prefix's forms, each after a marker line of its own (printidentity's: a capture's print and warn are collectors)
local function case(Name, ...)
	printidentity("pi-case " .. Name)
	print(Name .. " " .. P.try(printidentity, ...))
end
case("none")
case("prefix", "pi-form prefix")
case("empty", "")
case("number", 7)
case("boolean", true)
case("table", {})
case("nil", nil)
case("extra", "pi-form extra", "more")
case("nil-then", nil, "after")
case("same", "pi-form same")
case("same", "pi-form same")
printidentity("pi-case returns")
print("returns " .. select("#", printidentity("pi-form returns")))
printidentity("pi-case end")

-- this script's own scopes
printidentity("pi root")
task.spawn(function()
	printidentity("pi spawn")
end)
task.defer(function()
	printidentity("pi defer")
end)
task.delay(0, function()
	printidentity("pi delay")
end)
coroutine.wrap(function()
	printidentity("pi wrap")
end)()
coroutine.resume(coroutine.create(function()
	printidentity("pi create")
end))
pcall(function()
	printidentity("pi pcall")
end)
xpcall(function()
	error("x")
end, function()
	printidentity("pi xpcall-handler")
end)
local Mod = P.script("ModuleScript", [[
printidentity("pi modtop")
return function(Tag)
	printidentity("pi modfn " .. Tag)
end
]])
Mod.Name = "PiMod"
Mod.Parent = RS
local ModFn = require(Mod)
ModFn("here")
local Event = Instance.new("BindableEvent")
Event.Name = "PiEvent"
Event.Event:Connect(function(Tag)
	printidentity("pi handler " .. Tag)
end)
Event.Parent = RS
Event:Fire("here")
local Fn = Instance.new("BindableFunction")
Fn.Name = "PiFn"
Fn.OnInvoke = function(Tag)
	printidentity("pi invoke " .. Tag)
	return ModFn
end
Fn.Parent = RS
game:GetService("RunService").Heartbeat:Once(function()
	printidentity("pi heartbeat")
end)

-- another script of the game
local Shared = P.script("ModuleScript", [[
printidentity("pi sharedtop")
return true
]])
Shared.Name = "PiShared"
Shared.Parent = RS
local GameMod = P.script("ModuleScript", [[
printidentity("pi gamemodtop")
return function(Tag)
	printidentity("pi gamemodfn " .. Tag)
end
]])
GameMod.Name = "PiGameMod"
GameMod.Parent = RS
local Game = P.script(if IS_SERVER then "Script" else "LocalScript", [[
local RS = game:GetService("ReplicatedStorage")
local Log = RS:WaitForChild("PiLog")
printidentity("pi game")
require(RS.PiShared)
local GameFn = require(RS.PiGameMod)
GameFn("game")
RS.PiEvent:Fire("game")
local Back = RS.PiFn:Invoke("game")
pcall(Back, "game-held")
local GameEvent = Instance.new("BindableEvent")
GameEvent.Name = "PiGameEvent"
GameEvent.Event:Connect(function(Tag)
	printidentity("pi gamehandler " .. Tag)
end)
GameEvent.Parent = RS
task.defer(function()
	printidentity("pi gamedefer")
end)
Log:SetAttribute("GameDone", true)
]])
Game.Name = "PiGame"
Game.Parent = Holder
waitFor("GameDone")
require(Shared)
local GameEvent = RS:FindFirstChild("PiGameEvent")
if GameEvent then
	GameEvent:Fire("here")
end
task.wait()
task.wait()
task.wait(0.1)
Listen:Disconnect()
for _, Line in Format do
	print("form " .. Line)
end
table.sort(Seen)
for _, Line in Seen do
	print(Line)
end
for _, Made in { Log, Mod, Event, Fn, Shared, GameMod, Game, GameEvent } do
	Made:Destroy()
end
