-- parity: loopback streaming=default
-- The Default items of ModelStreamingBehavior and StreamOutBehavior, as the streaming page names them: Legacy (a model comes
-- without its far part) and LowMemory (a part that was streamed in stays when the focus leaves it and memory is not short).
-- members: Enum.ModelStreamingBehavior.Default, Enum.StreamOutBehavior.Default
--- server
local function Anchored(Name, X, Parent)
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Anchored = true
	Part.Position = Vector3.new(X, 10, 0)
	Part.Parent = Parent
	return Part
end
local Model = Instance.new("Model")
Model.Name = "DocsModel"
Instance.new("StringValue").Parent = Model
Anchored("Part", 5000, Model)
Model.Parent = workspace
Anchored("DocsNear", 60, workspace)
local There = Anchored("DocsThere", 2000, workspace)
P.meet("ready")
P.meet("looked")
P.player().ReplicationFocus = There
P.meet("done")
--- client
P.meet("ready")
print("the near part: " .. tostring(workspace:WaitForChild("DocsNear", 10) ~= nil))
-- docs: https://create.roblox.com/docs/workspace/streaming: "When `Class.Workspace.ModelStreamingBehavior` is set to `Enum.ModelStreamingBehavior.Legacy|Legacy` (default), the `Class.Model` container and its **non**‑`Class.BasePart` descendants"
local Model = workspace:WaitForChild("DocsModel", 10)
print("a model whose part is out of range: " .. tostring(Model ~= nil and Model:FindFirstChild("Value") ~= nil) .. ", its part " .. tostring(Model and Model:FindFirstChild("Part")))
P.meet("looked")
print("the focus moved, the part there: " .. tostring(workspace:WaitForChild("DocsThere", 10) ~= nil))
task.wait(3)
-- docs: https://create.roblox.com/docs/workspace/streaming: "If set to `Enum.StreamOutBehavior.LowMemory|LowMemory` (default), the client only streams out regions beyond the minimum radius in a low memory situation."
print("the part left behind: " .. tostring(workspace:FindFirstChild("DocsNear") ~= nil))
P.meet("done")
