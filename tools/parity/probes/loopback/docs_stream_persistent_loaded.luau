-- parity: loopback streaming=legacy
-- Workspace.PersistentLoaded as its page states it: it fires on a joined client with that client's player, every persistent model the
-- place had being there by then.
-- members: Workspace.PersistentLoaded
--- server
for Index = 1, 3 do
	local Model = Instance.new("Model")
	Model.Name = "DocsPersistent" .. Index
	Model.ModelStreamingMode = Enum.ModelStreamingMode.Persistent
	local Part = Instance.new("Part")
	Part.Anchored = true
	Part.Position = Vector3.new(3000 * Index, 10, 0)
	Part.Parent = Model
	Model.Parent = workspace
end
P.meet("done")
--- client
local Player, Held
workspace.PersistentLoaded:Connect(function(Loaded)
	Player = Loaded
	Held = 0
	for Index = 1, 3 do
		local Model = workspace:FindFirstChild("DocsPersistent" .. Index)
		if Model and Model:FindFirstChildWhichIsA("BasePart") then
			Held += 1
		end
	end
end)
local Deadline = time() + 10
while not Player and time() < Deadline do
	task.wait()
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#PersistentLoaded: "The `player` parameter indicates which player has received all applicable instances."
print("PersistentLoaded: " .. tostring(Player ~= nil and Player == game:GetService("Players").LocalPlayer))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#PersistentLoaded: "This event fires every time a player has been sent all current persistent models and part-less atomic models."
print("persistent models there with their part: " .. tostring(Held))
P.meet("done")
