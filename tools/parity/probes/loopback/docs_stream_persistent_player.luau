-- parity: loopback clients=2 streaming=legacy
-- A PersistentPerPlayer model's persistent players as the reference states them: the server's list, a client's own (its player or none), and what each client
-- has of a model 2,000 studs away: the player added to it has it, the other does not.
-- members: Model:AddPersistentPlayer, Model:RemovePersistentPlayer, Model:GetPersistentPlayers, Enum.ModelStreamingMode.PersistentPerPlayer
local Players = game:GetService("Players")
--- server
P.meet("ready")
local First, Second = Players:GetPlayerByUserId(1), Players:GetPlayerByUserId(2)
local Model = Instance.new("Model")
Model.Name = "DocsPerPlayer"
Model.ModelStreamingMode = Enum.ModelStreamingMode.PersistentPerPlayer
local Part = Instance.new("Part")
Part.Anchored = true
Part.Position = Vector3.new(2000, 10, 0)
Part.Parent = Model
Model.Parent = workspace
local function Names()
	local List = {}
	for _, Player in Model:GetPersistentPlayers() do
		table.insert(List, if Player == First then "first" elseif Player == Second then "second" else "?")
	end
	table.sort(List)
	return table.concat(List, " ")
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/Model#GetPersistentPlayers: "it returns all the `Class.Player` objects that this model is persistent for"
print("none added: " .. #Model:GetPersistentPlayers())
-- docs: https://create.roblox.com/docs/reference/engine/classes/Model#AddPersistentPlayer: "Sets this model to be persistent for the specified player."
Model:AddPersistentPlayer(First)
print("the first added: " .. Names())
P.meet("added")
P.meet("looked")
Model:AddPersistentPlayer(Second)
print("both added: " .. Names())
-- docs: https://create.roblox.com/docs/reference/engine/classes/Model#RemovePersistentPlayer: "Makes this model no longer persistent for the specified player."
Model:RemovePersistentPlayer(First)
print("the first removed: " .. Names())
P.meet("removed")
P.meet("done")
--- client
P.meet("ready")
P.meet("added")
task.wait(5)
-- docs: https://create.roblox.com/docs/reference/engine/enums/ModelStreamingMode: "Behaves as a persistent model for players that have been added using `Class.Model:AddPersistentPlayer()`. For other players, behavior is the same as `Atomic`."
local Model = workspace:FindFirstChild("DocsPerPlayer")
print("the first player added, the model is here: " .. tostring(Model ~= nil))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Model#GetPersistentPlayers: "this method only checks if this model is persistent for the `Class.Players.LocalPlayer|LocalPlayer`"
print("its persistent players here: " .. (if Model then tostring(#Model:GetPersistentPlayers()) .. " " .. tostring(Model:GetPersistentPlayers()[1] == Players.LocalPlayer) else "no model"))
P.meet("looked")
P.meet("removed")
task.wait(5)
print("the second added: " .. tostring(workspace:FindFirstChild("DocsPerPlayer") ~= nil))
P.meet("done")
