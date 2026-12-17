-- parity: loopback
-- The Players service as the documentation states it (Players): LocalPlayer is nil on the server and the client's own player
-- on the client; GetPlayers returns the connected players only (not another child of Players); GetPlayerByUserId finds a
-- player by UserId and returns nil for an id no player has; GetPlayerFromCharacter matches Player.Character; PlayerAdded fires
-- on the server for a player who joins after the connection; CharacterAutoLoads and RespawnTime read their stated defaults.
-- members: Players.LocalPlayer, Players.PlayerAdded, Players:GetPlayers
-- members: Players:GetPlayerByUserId, Players:GetPlayerFromCharacter
local Players = game:GetService("Players")
--- server
-- (connected before the player joins: the server's half runs from the server's start)
local Added = {}
Players.PlayerAdded:Connect(function(Player)
	table.insert(Added, Player)
end)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#CharacterAutoLoads: "The default value is true."
print("CharacterAutoLoads: " .. tostring(Players.CharacterAutoLoads))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#RespawnTime: "It defaults to 5.0 seconds."
print("RespawnTime: " .. P.num(Players.RespawnTime))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#LocalPlayer: "For the server, on which `Class.Script` objects run their code, this property is `nil`."
print("LocalPlayer: " .. tostring(Players.LocalPlayer))
-- (no character spawns to take Player.Character from the model set below)
Players.CharacterAutoLoads = false
local Player = P.player()
local Other = Instance.new("Folder")
Other.Name = "DocsNotAPlayer"
Other.Parent = Players
local Body = Instance.new("Model")
Body.Name = "DocsBody"
Body.Parent = workspace
Player.Character = Body
local Stranger = Instance.new("Model")
Stranger.Name = "DocsStranger"
Stranger.Parent = workspace
P.meet("ready")
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#PlayerAdded: "This event fires when a player enters the experience"
print("PlayerAdded fired for the player: " .. tostring(#Added == 1 and Added[1] == Player))
local List = Players:GetPlayers()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetPlayers: "it only returns `Class.Player` objects found under `Class.Players`"
print("GetPlayers with a Folder under Players: " .. #List .. ", the player " .. tostring(List[1] == Player))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetPlayerByUserId: "This function searches each `Class.Player` in `Class.Players` for one whose `Class.Player.UserId` matches the given `userId`."
print("GetPlayerByUserId(player.UserId) is the player: " .. tostring(Players:GetPlayerByUserId(Player.UserId) == Player))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetPlayerByUserId: "If such a player does not exist, it returns `nil`."
print("GetPlayerByUserId(an id no player has): " .. tostring(Players:GetPlayerByUserId(Player.UserId + 987654321)))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetPlayerFromCharacter: "Returns the `Class.Player` whose `Class.Player.Character` matches the given instance"
print("GetPlayerFromCharacter(player.Character) is the player: " .. tostring(Players:GetPlayerFromCharacter(Body) == Player))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetPlayerFromCharacter: "or `nil` if one cannot be found"
print("GetPlayerFromCharacter(a model no player has): " .. tostring(Players:GetPlayerFromCharacter(Stranger)))
P.meet("done")
--- client
P.meet("ready")
local Me = Players.LocalPlayer
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#LocalPlayer: "This read-only property refers to the `Class.Player` whose client is running the experience."
print("LocalPlayer: " .. typeof(Me) .. " " .. Me.ClassName)
local List = Players:GetPlayers()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetPlayers: "Returns a table of all presently connected `Class.Player` objects."
print("GetPlayers: " .. #List .. ", LocalPlayer " .. tostring(List[1] == Me))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#GetPlayerByUserId: "This function searches each `Class.Player` in `Class.Players` for one whose `Class.Player.UserId` matches the given `userId`."
print("GetPlayerByUserId(LocalPlayer.UserId) is LocalPlayer: " .. tostring(Players:GetPlayerByUserId(Me.UserId) == Me))
P.meet("done")
