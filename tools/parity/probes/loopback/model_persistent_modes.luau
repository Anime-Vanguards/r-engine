-- parity: loopback
-- Model:GetPersistentPlayers by the model's ModelStreamingMode: with a player added while the mode is another one, once the mode is
-- PersistentPerPlayer, once it is another one again, and what removing does in each.
-- members: Model:AddPersistentPlayer, Model:RemovePersistentPlayer, Model:GetPersistentPlayers
local Players = game:GetService("Players")
local Modes = Enum.ModelStreamingMode
--- server
P.meet("ready")
local Player = Players:GetPlayers()[1]
local function New(Mode)
	local Made = Instance.new("Model")
	Made.ModelStreamingMode = Mode
	Made.Parent = workspace
	return Made
end
local function Listed(Of) return #Of:GetPersistentPlayers() end
for _, Mode in { Modes.Default, Modes.Atomic, Modes.Persistent, Modes.Nonatomic, Modes.PersistentPerPlayer } do
	local Made = New(Mode)
	Made:AddPersistentPlayer(Player)
	local Added = Listed(Made)
	Made.ModelStreamingMode = Modes.PersistentPerPlayer
	local Turned = Listed(Made)
	Made.ModelStreamingMode = Mode
	local Back = Listed(Made)
	Made:RemovePersistentPlayer(Player)
	Made.ModelStreamingMode = Modes.PersistentPerPlayer
	print(`{Mode.Name}: added {Added}, then PersistentPerPlayer {Turned}, then {Mode.Name} {Back}, removed {Listed(Made)}`)
	Made:Destroy()
end
local Made = New(Modes.PersistentPerPlayer)
Made:AddPersistentPlayer(Player)
Made:AddPersistentPlayer(Player)
print("added twice: " .. Listed(Made))
Made:RemovePersistentPlayer(Player)
print("removed once: " .. Listed(Made))
Made:AddPersistentPlayer(Player)
local Copy = Made:Clone()
Copy.Parent = workspace
print("its clone: " .. Listed(Copy))
Made.Parent = nil
print("out of the Workspace: " .. Listed(Made))
Made.Parent = workspace
print("back in it: " .. Listed(Made))
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
