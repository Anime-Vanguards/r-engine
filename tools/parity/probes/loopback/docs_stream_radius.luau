-- parity: loopback streaming=default
-- A StreamingEnabled place as its pages state it, its StreamingTargetRadius 256: a client gets the parts near its character, not those
-- beyond the radius, while folders, what is not a BasePart and other containers come whole; indexing a part that is not
-- streamed in raises.
-- members: Workspace.StreamingEnabled, Workspace.StreamingTargetRadius
--- server
local Folder = Instance.new("Folder")
Folder.Name = "DocsFolder"
for Name, X in { Near = 60, Far = 2000 } do
	local Part = Instance.new("Part")
	Part.Name = Name
	Part.Anchored = true
	Part.Position = Vector3.new(X, 10, 0)
	Part.Parent = Folder
end
local Value = Instance.new("StringValue")
Value.Name = "Value"
Value.Parent = Folder
Folder.Parent = workspace
local Stored = Instance.new("Part")
Stored.Name = "DocsStored"
Stored.Position = Vector3.new(5000, 0, 0)
Stored.Parent = game:GetService("ReplicatedStorage")
P.meet("ready")
local Remote = Instance.new("RemoteEvent")
Remote.Name = "DocsStreamRemote"
Remote.Parent = game:GetService("ReplicatedStorage")
P.meet("connected")
Remote:FireAllClients(Folder.Near, Folder.Far)
P.meet("done")
--- client
P.meet("ready")
local Folder = workspace:WaitForChild("DocsFolder", 10)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#StreamingTargetRadius: "This property controls the maximum distance away from the player's character or the current `Class.Player.ReplicationFocus|ReplicationFocus` in which content will be streamed in."
print("a part 60 studs away streams in: " .. tostring(Folder:WaitForChild("Near", 10) ~= nil))
task.wait(3)
print("a part 2,000 studs away: " .. tostring(Folder:FindFirstChild("Far")))
-- docs: https://create.roblox.com/docs/workspace/streaming: "Instances in the `Class.Workspace` are replicated to the client **excluding** the following:"
print("a value in the same folder: " .. tostring(Folder:FindFirstChild("Value") ~= nil))
-- docs: https://create.roblox.com/docs/workspace/streaming: "instances stored in other containers such as `Class.ReplicatedStorage` and `Class.ReplicatedFirst` are ineligible for streaming"
print("a part in ReplicatedStorage: " .. tostring(game:GetService("ReplicatedStorage"):FindFirstChild("DocsStored") ~= nil))
-- docs: https://create.roblox.com/docs/workspace/streaming/techniques: "Indexing into `Class.Workspace` descendants with the `.` operator throws an error if any instance in the path isn't currently streamed in."
print("indexing the far part: " .. tostring(pcall(function()
	return (Folder :: any).Far
end)))
-- docs: https://create.roblox.com/docs/workspace/streaming/techniques: "return only the streamed‑in subset of descendants"
local Names = {}
for _, Child in Folder:GetChildren() do
	table.insert(Names, Child.Name)
end
table.sort(Names)
print("the folder's children: " .. table.concat(Names, " "))
local Remote = game:GetService("ReplicatedStorage"):WaitForChild("DocsStreamRemote")
local Near, Far, Got
Remote.OnClientEvent:Connect(function(A, B)
	Near, Far, Got = A, B, true
end)
P.meet("connected")
local Deadline = time() + 10
while not Got and time() < Deadline do
	task.wait()
end
-- docs: https://create.roblox.com/docs/workspace/streaming/techniques: "Sending a part/model reference from server to client through a `Class.RemoteEvent` or `Class.RemoteFunction` requires that the instance is replicated to the receiving client."
print("sent both in an event: " .. tostring(Near) .. " " .. tostring(Far))
P.meet("done")
