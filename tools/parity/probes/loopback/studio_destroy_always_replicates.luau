-- parity: loopback
-- Enum.ReplicateInstanceDestroySetting "has no effect": the Workspace property that took it is gone, and "Instance:Destroy() calls on the
-- server are always replicated to clients". So: what a write and a read of that property say for each item, then what a client sees of an
-- instance its server destroys (Destroying fires, its Parent and its child's are locked at nil, its connections end) against one its
-- server only takes out (Parent = nil: none of that), for a Folder with a child, a Part in the Workspace, one destroyed after it was taken
-- out, and one destroyed in the frame it came in.
-- members: Enum.ReplicateInstanceDestroySetting.Default, Enum.ReplicateInstanceDestroySetting.Disabled, Enum.ReplicateInstanceDestroySetting.Enabled
local Storage = game:GetService("ReplicatedStorage")
for _, Item in { Enum.ReplicateInstanceDestroySetting.Default, Enum.ReplicateInstanceDestroySetting.Disabled, Enum.ReplicateInstanceDestroySetting.Enabled } do
	print("write", Item.Name, P.try(function()
		(workspace :: any).ReplicateInstanceDestroySetting = Item
	end))
end
print("read", P.try(function()
	return (workspace :: any).ReplicateInstanceDestroySetting
end))
local Names = { "Destroyed", "TakenOut", "TakenOutThenDestroyed", "DestroyedPart" }
local function Home(Name)
	return if string.find(Name, "Part$") then workspace else Storage
end
--- server
for _, Name in Names do
	local Made: any = Instance.new(if Home(Name) == workspace then "Part" else "Folder")
	Made.Name = Name
	if Made:IsA("BasePart") then
		Made.Anchored = true
	end
	local Child = Instance.new("StringValue")
	Child.Name = "Child"
	Child.Parent = Made
	Made.Parent = Home(Name)
end
P.player()
P.meet("held")
Storage.Destroyed:Destroy()
Storage.TakenOut.Parent = nil
local Out = Storage.TakenOutThenDestroyed
Out.Parent = nil
workspace.DestroyedPart:Destroy()
task.wait()
Out:Destroy()
local Brief = Instance.new("Folder")
Brief.Name = "Brief"
Brief.Parent = Storage
Brief:Destroy()
P.meet("gone")
P.meet("read")
--- client
local Held, Fired = {}, {}
for _, Name in Names do
	local Found = Home(Name):WaitForChild(Name)
	Held[Name] = { Found, Found:WaitForChild("Child"), Found.AttributeChanged:Connect(function() end) }
	Fired[Name] = 0
	Found.Destroying:Connect(function()
		Fired[Name] += 1
	end)
end
local Seen = false
Storage.ChildAdded:Connect(function(Came)
	Seen = Seen or Came.Name == "Brief"
end)
P.meet("held")
P.meet("gone")
task.wait(0.5)
for _, Name in Names do
	local Found, Child, Connection = table.unpack(Held[Name])
	print(Name, "Destroying", Fired[Name], "Parent", Found.Parent, "its child's", Child.Parent, "connected", Connection.Connected)
	print(Name, "parented again", P.try(function()
		Found.Parent = Storage
		return Found.Parent
	end))
end
print("one gone in the frame it came: seen", Seen, "there", Storage:FindFirstChild("Brief"))
P.meet("read")
