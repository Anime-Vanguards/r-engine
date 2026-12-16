-- RunService's members a client's game script may or may not reach, where the reference leaves it open: IsEdit and RunState
-- carry the PluginOrOpenCloud capability and IsEdit's context-table cells are blank outside edit rows; GetPredictionStatus of
-- an instance nothing predicts; BindToSimulation with Workspace.UseFixedSimulation as the place has it; BindToRenderStep's
-- argument errors. No expected file: it waits for a Studio play test's client to record it.
-- members: RunService:IsEdit, RunService.RunState, RunService:GetPredictionStatus, RunService:BindToSimulation
-- members: RunService:BindToRenderStep
local RunService = game:GetService("RunService")
P.sync()

print("is-edit " .. P.try(function()
	return RunService:IsEdit()
end))
print("run-state " .. P.try(function()
	return RunService.RunState.Name
end))
local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
print("prediction-status " .. P.try(function()
	return RunService:GetPredictionStatus(Part).Name
end))
print("bind-to-simulation " .. P.try(function()
	local Connection = RunService:BindToSimulation(function() end)
	local Kind = typeof(Connection)
	Connection:Disconnect()
	return Kind
end))
print("render-step-enum " .. P.try(function()
	RunService:BindToRenderStep("DocsEnum", Enum.RenderPriority.Camera, function() end)
	RunService:UnbindFromRenderStep("DocsEnum")
end))
print("render-step-no-function " .. P.try(function()
	RunService:BindToRenderStep("DocsNone", 1, nil)
end))
Part:Destroy()
