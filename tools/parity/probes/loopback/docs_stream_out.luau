-- parity: loopback streaming=opportunistic
-- StreamOutBehavior Opportunistic as its pages state it, the focus leaving for a place 4,000 studs off: parts left behind go, parented
-- to nil with their removal events and reading their last values, an Atomic model whole, not while one of its parts is in range; a
-- persistent model and what is in StreamingMinRadius stay, and what went comes back as the same instance when the focus returns.
-- members: Workspace.StreamOutBehavior, Enum.StreamOutBehavior.Opportunistic, Workspace.StreamingMinRadius
--- server
local function Anchored(Name, X, Parent)
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Anchored = true
	Part.Position = Vector3.new(X, 10, 0)
	Part.Parent = Parent or workspace
	return Part
end
local function Model(Name, Mode, ...)
	local New = Instance.new("Model")
	New.Name = Name
	New.ModelStreamingMode = Mode
	for Index, X in { ... } do
		Anchored("Part" .. Index, X, New)
	end
	New.Parent = workspace
end
local Near = Anchored("DocsNear", 60)
local There = Anchored("DocsThere", 4000)
Anchored("DocsByFocus", 4030)
Model("DocsAtomic", Enum.ModelStreamingMode.Atomic, 60, 70)
Model("DocsAtomicSpread", Enum.ModelStreamingMode.Atomic, 60, 4040)
Model("DocsPersistent", Enum.ModelStreamingMode.Persistent, 60)
P.meet("ready")
P.meet("looked")
local Player = P.player()
Player.ReplicationFocus = There
P.meet("moved")
P.meet("gone")
Near.Transparency = 0.5
P.meet("written")
P.meet("read")
Player.ReplicationFocus = nil
P.meet("done")
--- client
P.meet("ready")
local Near = workspace:WaitForChild("DocsNear", 10)
for _, Name in { "DocsAtomic", "DocsAtomicSpread", "DocsPersistent" } do
	workspace:WaitForChild(Name, 10)
end
task.wait(1)
local Removed = {}
workspace.ChildRemoved:Connect(function(Child)
	Removed[Child.Name] = true
end)
P.meet("looked")
P.meet("moved")
workspace:WaitForChild("DocsThere", 10)
task.wait(5)
-- docs: https://create.roblox.com/docs/reference/engine/enums/StreamOutBehavior: "Stream out content that is significantly outside of the current `Class.Workspace.StreamingTargetRadius`."
print("the part left behind: " .. tostring(workspace:FindFirstChild("DocsNear")))
-- docs: https://create.roblox.com/docs/workspace/streaming: "When an instance streams out, it is parented to `nil`"
print("its Parent and ChildRemoved: " .. tostring(Near.Parent) .. " " .. tostring(Removed.DocsNear == true))
-- docs: https://create.roblox.com/docs/workspace/streaming: "An atomic model is only streamed out when all of its descendant parts are eligible for streaming out, at which point the entire model streams out together."
print("the atomic model: " .. tostring(workspace:FindFirstChild("DocsAtomic")))
local Spread = workspace:FindFirstChild("DocsAtomicSpread")
print("the atomic model with a part by the focus: " .. tostring(Spread ~= nil and #Spread:GetChildren()))
-- docs: https://create.roblox.com/docs/workspace/streaming: "Persistent models and their descendants are never streamed out"
print("the persistent model: " .. tostring(workspace:FindFirstChild("DocsPersistent") ~= nil))
-- docs: https://create.roblox.com/docs/workspace/streaming: "Regions inside the `Class.Workspace.StreamingMinRadius` range never stream out."
print("the part within the minimum radius: " .. tostring(workspace:FindFirstChild("DocsByFocus") ~= nil))
P.meet("gone")
P.meet("written")
task.wait(1)
-- docs: https://create.roblox.com/docs/workspace/streaming/techniques: "Once an instance streams out, its property updates are no longer replicated to that client."
print("Transparency after the server set it to 0.5: " .. tostring(Near.Transparency))
P.meet("read")
local Back = workspace:WaitForChild("DocsNear", 10)
-- docs: https://create.roblox.com/docs/workspace/streaming: "so that any existing Luau state will reconnect if the instance streams back in"
print("the focus back, the same instance: " .. tostring(Back == Near) .. ", Transparency " .. tostring(Back and Back.Transparency))
P.meet("done")
