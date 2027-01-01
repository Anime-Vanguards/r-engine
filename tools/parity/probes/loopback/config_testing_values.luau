-- parity: loopback web capture=hand
-- ConfigService's testing values on a server whose config loads: what SetTestingValue and ClearTestingValue do to a
-- ConfigSnapshot already made (GetValue, Outdated, UpdateAvailable), what Refresh brings (the value, GetValueChangedSignal),
-- what a new snapshot has, and which values a config takes. The keys are the probe's own and hold nothing before it.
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
P.meet("done")
--- client
P.meet("done")
