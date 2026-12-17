-- RunService on a playing client as Roblox's reference states it (expected/docs_run_service.txt names the page): the
-- context table's client rows (IsClient true, IsServer false, IsRunning true, IsRunMode false, the same in a live client
-- and a play test's), IsResimulating false outside a resimulation, the frame's event order (PreAnimation, then
-- PreSimulation, then PostSimulation, then Heartbeat), each event's delta argument a number, and BindToRenderStep's
-- priorities (lower first) and UnbindFromRenderStep (stops the binding; an unknown name raises no error)
-- members: RunService:IsClient, RunService:IsServer, RunService:IsRunning, RunService:IsRunMode
-- members: RunService:IsResimulating, RunService.PreAnimation, RunService.PreSimulation
-- members: RunService.PostSimulation, RunService.Heartbeat, RunService:BindToRenderStep
-- members: RunService:UnbindFromRenderStep
-- not counted (only type, existence, no-error or a read-back): RunService.Stepped
local RunService = game:GetService("RunService")
P.sync()

print("is-client " .. tostring(RunService:IsClient()))
print("is-server " .. tostring(RunService:IsServer()))
print("is-running " .. tostring(RunService:IsRunning()))
print("is-run-mode " .. tostring(RunService:IsRunMode()))
-- (IsEdit and RunState carry the PluginOrOpenCloud capability and IsEdit's context-table cells are blank outside edit rows,
-- so whether a game script may read them is left to studio_run_service_context)
-- "returns false otherwise" (no misprediction is being replayed)
print("is-resimulating " .. tostring(RunService:IsResimulating()))

-- one frame's order: PreAnimation, PreSimulation ("After animations are stepped"), PostSimulation ("Once this is complete"),
-- Heartbeat ("Following this phase"); recorded from the first PreAnimation on
local Order = {}
local Types = {}
local Started = false
local Connections = {}
local function Record(Name)
	return function(...)
		if Name == "PreAnimation" then
			Started = true
		end
		if Started then
			table.insert(Order, Name)
			Types[Name] = Types[Name] or table.concat((function(...)
				local Parts = {}
				for Index = 1, select("#", ...) do
					table.insert(Parts, type((select(Index, ...))))
				end
				return Parts
			end)(...), ",")
		end
	end
end
for _, Name in { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
	table.insert(Connections, RunService[Name]:Connect(Record(Name)))
end
local SteppedTypes
table.insert(Connections, RunService.Stepped:Connect(function(Time, Delta)
	SteppedTypes = type(Time) .. "," .. type(Delta)
end))
local HeartbeatPositive = true
table.insert(Connections, RunService.Heartbeat:Connect(function(Delta)
	if not (Delta > 0) then
		HeartbeatPositive = false
	end
end))
while #Order < 12 do
	task.wait()
end
for _, Connection in Connections do
	Connection:Disconnect()
end
print("frame-order " .. table.concat(Order, " ", 1, 12))
for _, Name in { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat" } do
	print("args-" .. string.lower(Name) .. " " .. tostring(Types[Name]))
end
print("args-stepped " .. tostring(SteppedTypes))
-- "The time (in seconds) that has elapsed since the previous frame"
print("heartbeat-positive " .. tostring(HeartbeatPositive))

-- BindToRenderStep: "The lower this number, the sooner the custom function will be called"
local Calls = {}
local Deltas = {}
RunService:BindToRenderStep("DocsLate", 300, function(Delta)
	table.insert(Calls, "late")
	Deltas.late = type(Delta)
end)
RunService:BindToRenderStep("DocsEarly", 100, function(Delta)
	table.insert(Calls, "early")
	Deltas.early = type(Delta)
end)
RunService:BindToRenderStep("DocsMiddle", 200, function()
	table.insert(Calls, "middle")
end)
while #Calls < 6 do
	task.wait()
end
print("render-order " .. table.concat(Calls, " ", 1, 6))
print("render-delta " .. tostring(Deltas.early) .. " " .. tostring(Deltas.late))
RunService:UnbindFromRenderStep("DocsLate")
RunService:UnbindFromRenderStep("DocsMiddle")
table.clear(Calls)
while #Calls < 3 do
	task.wait()
end
print("render-after-unbind " .. table.concat(Calls, " ", 1, 3))
RunService:UnbindFromRenderStep("DocsEarly")
-- "If there is no bound function by the given name, this method takes no action and continues without raising an error"
print("unbind-unknown " .. P.try(function()
	RunService:UnbindFromRenderStep("DocsNeverBound")
end))
