-- parity: loopback web capture=hand
-- ConfigService's testing values on a server whose config loads: what SetTestingValue and ClearTestingValue do to a
-- ConfigSnapshot already made (GetValue, Outdated, UpdateAvailable), what Refresh brings (the value, GetValueChangedSignal),
-- what a new snapshot has, which values a config takes and how it copies a table, what a key that is no string is, the order the
-- snapshots hear of a write in, and what is left of one that was collected. The keys are the probe's own and hold nothing before it.
-- Captured by hand through Studio's own MCP server (run.mjs's wrapping, `print` a collector) in a play test's server of a
-- published place, an unpublished one having no config to load. The client only waits.
--- server
local Service = game:GetService("ConfigService")
local KEY = "parity_probe"
local function Text(Value)
	return if type(Value) == "table" then game:GetService("HttpService"):JSONEncode(Value) else tostring(Value)
end
local Snapshot = Service:GetConfigAsync()
print("made", typeof(Snapshot), tostring(Snapshot), Snapshot.Error.Name, Snapshot.Outdated, Text(Snapshot:GetValue(KEY)))

local Updates, Arguments, Changes = 0, nil, {}
Snapshot.UpdateAvailable:Connect(function(...)
	Updates += 1
	Arguments = select("#", ...)
end)
Snapshot:GetValueChangedSignal(KEY):Connect(function(...)
	table.insert(Changes, select("#", ...) .. ":" .. Text((...)))
end)
local function Row(Label)
	print(Label, "value", Text(Snapshot:GetValue(KEY)), "outdated", Snapshot.Outdated, "updates", Updates, "changes", table.concat(Changes, " "))
end

Service:SetTestingValue(KEY, 5)
Row("set, same resumption")
task.wait(0.1)
Row("set, later")
Snapshot:Refresh()
Row("refreshed, same resumption")
task.wait(0.1)
Row("refreshed, later")
print("update arguments", Arguments)
Snapshot:Refresh()
task.wait(0.1)
Row("refreshed again")

Service:SetTestingValue(KEY, 5)
Snapshot:Refresh()
task.wait(0.1)
Row("the same value set and refreshed")
Service:SetTestingValue(KEY .. "_other", 1)
Snapshot:Refresh()
task.wait(0.1)
Row("another key set and refreshed")

Service:SetTestingValue(KEY, "a")
Service:SetTestingValue(KEY, "b")
task.wait(0.1)
Row("set twice at once")
Service:SetTestingValue(KEY, "c")
task.wait(0.1)
Row("set while outdated")
local Fresh = Service:GetConfigAsync()
print("a new snapshot", Text(Fresh:GetValue(KEY)), Fresh.Outdated, Fresh == Snapshot)
Snapshot:Refresh()
task.wait(0.1)
Row("refreshed after three sets")

for _, Case in { { "table", { a = 1, b = { "x" } } }, { "array", { 1, 2 } }, { "string", "text" }, { "boolean", false }, { "number", 1.5 },
	{ "Vector3", Vector3.new(1, 2, 3) }, { "Color3", Color3.new(1, 0, 0) }, { "Instance", workspace }, { "function", print }, { "EnumItem", Enum.Material.Wood } } do
	local Ok, Problem = pcall(Service.SetTestingValue, Service, KEY, Case[2])
	local Outdated = Snapshot.Outdated
	Snapshot:Refresh()
	local Value = Snapshot:GetValue(KEY)
	print("holds", Case[1], Ok, Problem, Outdated, typeof(Value), Text(Value), type(Value) == "table" and Value == Snapshot:GetValue(KEY))
end
local Given = { Count = 1 }
Service:SetTestingValue(KEY, Given)
Given.Count = 2
Snapshot:Refresh()
Snapshot:GetValue(KEY).Count = 3
print("a table is copied", Text(Snapshot:GetValue(KEY)))
print("nil", pcall(Service.SetTestingValue, Service, KEY, nil))

task.wait(0.1)
Updates, Changes = 0, {}
Service:ClearTestingValue(KEY)
Row("cleared, same resumption")
task.wait(0.1)
Row("cleared, later")
Service:ClearTestingValue(KEY)
task.wait(0.1)
Row("cleared again")
Snapshot:Refresh()
task.wait(0.1)
Row("cleared and refreshed")
Service:ClearTestingValue(KEY)
print("nothing to clear", Snapshot.Outdated)
Service:SetTestingValue(KEY, 1)
Service:ClearTestingValue(KEY)
Snapshot:Refresh()
task.wait(0.1)
Row("set, cleared and refreshed")
Service:ClearTestingValue(KEY .. "_other")

-- what the two methods log, and the warning a string parameter's cast gives (each message's first line)
local Logged = {}
local Listener = game:GetService("LogService").MessageOut:Connect(function(Message, Kind)
	if string.find(Message, "^ConfigService: Testing value") or string.find(Message, "^argument #1 expects a string") then
		table.insert(Logged, string.gsub(Kind.Name, "^Message", "") .. " " .. string.match(Message, "^[^\n]*"))
	end
end)
local function Log()
	task.wait(0.1)
	local Lines = table.concat(Logged, " | ")
	table.clear(Logged)
	return "logged [" .. Lines .. "]"
end
-- a value with what its tables hold, their keys sorted (an array's index bare, a dictionary's key quoted)
local function Shape(Value)
	local Kind = typeof(Value)
	if Kind == "table" then
		local Parts = {}
		for Name, Item in Value do
			table.insert(Parts, (if type(Name) == "string" then `"{Name}"` else tostring(Name)) .. "=" .. Shape(Item))
		end
		table.sort(Parts)
		return "{" .. table.concat(Parts, ", ") .. "}"
	elseif Kind == "buffer" then
		return `buffer "{buffer.tostring(Value)}"`
	end
	return if Kind == "function" then Kind elseif Kind == "string" then `"{Value}"` elseif Kind == "number" then P.num(Value) else `{Kind} {Value}`
end
local function Set(Value)
	Service:SetTestingValue(KEY, "before")
	Snapshot:Refresh()
	local Ok, Problem = pcall(Service.SetTestingValue, Service, KEY, Value)
	local Outdated = Snapshot.Outdated
	Snapshot:Refresh()
	local Held = Snapshot:GetValue(KEY)
	return `{if Ok then "no error" else P.err(Problem)}, outdated {Outdated}, value {Shape(Held)}{if type(Held) == "table" then ` of length {#Held}` else ""}`
end

local Cycle, Beside, Shared = { A = 1 }, { 1 }, { X = 1 }
Cycle.Self, Beside.Self = Cycle, Beside
for _, Case in { { "array and keys", { 1, 2, Key = "v" } }, { "sparse", { [1] = "a", [3] = "c" } }, { "hole", { "a", nil, "c" } }, { "second alone", { [2] = "b" } },
	{ "number keys", { [5] = "x", [1.5] = "y", [-1] = "z" } }, { "Instance key", { [workspace] = 1 } }, { "EnumItem key", { [Enum.Material.Wood] = 1 } },
	{ "Vector3 key", { [Vector3.new(1, 2, 3)] = 1 } }, { "boolean key", { [true] = 1 } }, { "empty", {} }, { "empty inside", { A = {} } },
	{ "metatable", setmetatable({ A = 1 }, { __index = { B = 2 } }) }, { "twice the same", { A = Shared, B = Shared } },
	{ "itself", Cycle }, { "itself beside an array", Beside },
	{ "Vector3 inside", { A = 1, B = Vector3.new(1, 2, 3) } }, { "Vector3 in an array", { 1, Vector3.new(1, 2, 3), 3 } },
	{ "function inside", { A = 1, B = print } }, { "Instance inside", { A = 1, B = workspace } }, { "EnumItem inside", { A = 1, B = Enum.Material.Wood } },
	{ "CFrame inside", { A = 1, B = CFrame.new(1, 2, 3) } }, { "buffer inside", { A = 1, B = buffer.fromstring("hi") } },
	{ "thread inside", { A = 1, B = coroutine.running() } }, { "newproxy in an array", { 1, newproxy(), 3 } }, { "Enum inside", { A = 1, B = Enum.Material } }, { "Enum in an array", { 1, Enum.Material, 3 } },
	{ "deep", { A = { 1, { B = Vector3.one, C = { print } } } } } } do
	print("table", Case[1], Set(Case[2]))
end
local Bytes = buffer.fromstring("hi")
Service:SetTestingValue(KEY, { A = Bytes })
buffer.writestring(Bytes, 0, "ho")
Snapshot:Refresh()
buffer.writestring(Snapshot:GetValue(KEY).A, 0, "ha")
print("a buffer inside is copied", Shape(Snapshot:GetValue(KEY)))
for _, Keyed in { false, true } do
	local Deepest, Problem = 0, nil
	for Depth = 100, 400 do
		local Value = {}
		for _ = 2, Depth do
			Value = if Keyed then { A = Value } else { Value }
		end
		local Ok, Message = pcall(Service.SetTestingValue, Service, KEY, Value)
		if not Ok then
			Problem = Message
			break
		end
		Deepest = Depth
	end
	Snapshot:Refresh()
	local Read, Held = 0, Snapshot:GetValue(KEY)
	while Held do
		Read += 1
		Held = if Keyed then Held.A else Held[1]
	end
	print("nested", if Keyed then "dictionaries" else "arrays", Deepest, Problem, "read", Read)
end
Log()
for _, Case in { { "Vector3", Vector3.new(1, 2, 3) }, { "CFrame", CFrame.new() }, { "function", print }, { "Instance", workspace }, { "EnumItem", Enum.Material.Wood }, { "buffer", buffer.create(1) },
	{ "newproxy", newproxy() }, { "thread", coroutine.running() }, { "Enum", Enum.Material }, { "not a number", 0 / 0 } } do
	print("alone", Case[1], Set(Case[2]), Log())
end
Service:SetTestingValue(KEY, newproxy())
Snapshot:Refresh()
Changes = {}
Service:ClearTestingValue(KEY)
print("nothing set and cleared", Snapshot.Outdated)
Snapshot:Refresh()
Service:ClearTestingValue(KEY)
print("cleared with none", Snapshot.Outdated, "changes", #Changes, Log())

for _, Case in { { "number", 5, "5" }, { "tenth", 0.1, "0.10000000000000000555" }, { "boolean", true, "true" }, { "table", {}, "{}" }, { "EnumItem", Enum.Material.Wood, "Wood" },
	{ "Enum", Enum.Material, "nil" }, { "Instance", workspace, "Instance" }, { "function", print, "function" }, { "Vector3", Vector3.new(1, 2, 3), "1, 2, 3" },
	{ "newproxy", newproxy(), "nil" }, { "itself", Cycle, "{}" }, { "nothing", nil, "nil" } } do
	local Label, Key, Text = Case[1], Case[2], Case[3]
	print("key", Label, "set", P.try(Service.SetTestingValue, Service, Key, Label), Log())
	Snapshot:Refresh()
	print("key", Label, "as text", Snapshot:GetValue(Text))
	print("key", Label, "read", P.try(Snapshot.GetValue, Snapshot, Key), Log())
	print("key", Label, "signal", P.try(Snapshot.GetValueChangedSignal, Snapshot, Key), Log())
	print("key", Label, "cleared", P.try(Service.ClearTestingValue, Service, Key), Snapshot.Outdated, Log())
	Snapshot:Refresh()
end
print("no arguments", P.try(Service.SetTestingValue, Service), P.try(Service.ClearTestingValue, Service), P.try(Snapshot.GetValue, Snapshot), P.try(Snapshot.GetValueChangedSignal, Snapshot))
print("a table key and a cyclic value", P.try(Service.SetTestingValue, Service, {}, Cycle), Log())
Listener:Disconnect()

local Order = {}
do
	local A, B, C = Service:GetConfigAsync(), Service:GetConfigAsync(), Service:GetConfigAsync()
	for _, Case in { { "B1", B }, { "A1", A }, { "C1", C }, { "B2", B } } do
		Case[2].UpdateAvailable:Connect(function()
			table.insert(Order, Case[1])
		end)
	end
	Service:SetTestingValue(KEY, 1)
	task.wait(0.1)
	print("three snapshots hear of it", table.concat(Order, " "), A.Outdated, B.Outdated, C.Outdated)
end

-- snapshots nothing holds: one with a connection, one whose connection is held, one waited on, one whose signal is held, one with nothing
local Left, Heard = setmetatable({}, { __mode = "v" }), { connected = 0, held = 0, waited = 0, signal = 0 }
local HeldConnection, HeldSignal, Ready, Raised
local function Hear(Name)
	return function()
		Heard[Name] += 1
	end
end
local function Make()
	local function New(Name)
		local Made = Service:GetConfigAsync()
		Left[Name] = Made
		return Made
	end
	New("connected").UpdateAvailable:Connect(Hear("connected"))
	HeldConnection = New("held").UpdateAvailable:Connect(Hear("held"))
	task.spawn(function(Signal)
		Signal:Wait()
		Hear("waited")()
	end, New("waited").UpdateAvailable)
	HeldSignal = New("signal").UpdateAvailable
	HeldSignal:Connect(Hear("signal"))
	New("nothing")
end
task.spawn(function()
	local Ok, Problem = pcall(Make)
	Ready, Raised = Ok, if Ok then nil else Problem
end)
for _ = 1, 600 do
	if Ready ~= nil then
		break
	end
	task.wait()
end
if not Ready then
	error(if Ready == nil then "the snapshots were not made in 600 frames" else Raised, 0)
end
for _ = 1, 600 do
	if next(Left) == nil then
		break
	end
	for _ = 1, 400 do
		table.create(2000, 0)[1] = {}
	end
	task.wait()
end
print("dropped snapshots collected", next(Left) == nil)
Service:SetTestingValue(KEY, 2)
task.wait(0.1)
for _, Name in { "connected", "held", "waited", "signal" } do
	print("a collected snapshot,", Name, "heard", Heard[Name])
end
print("a collected snapshot, its connection", HeldConnection.Connected)
Service:ClearTestingValue(KEY)
P.meet("done")
--- client
P.meet("done")
