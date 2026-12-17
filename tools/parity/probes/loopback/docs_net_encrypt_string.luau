-- parity: loopback
-- NetworkServer:EncryptStringForPlayerId as the reference states it: a ciphertext for a connected player's UserId, and an empty
-- string for a user no player of which is connected.
-- members: NetworkServer:EncryptStringForPlayerId
--- server
local Server = game:GetService("NetworkServer")
local Player = P.player()
-- docs: https://create.roblox.com/docs/reference/engine/classes/NetworkServer#EncryptStringForPlayerId: "Returns an empty string when no player with the given `playerId` is currently connected."
print("for a user who is not here: \"" .. Server:EncryptStringForPlayerId("docs secret", Player.UserId + 987654321) .. "\"")
-- docs: https://create.roblox.com/docs/reference/engine/classes/NetworkServer#EncryptStringForPlayerId: "using the per-session encryption key of the connected player whose `Class.Player.UserId` equals `playerId`, then returns the ciphertext", "so the raw key is never transmitted in plain text"
local Secret = Server:EncryptStringForPlayerId("docs secret", Player.UserId)
print("for the player: empty " .. tostring(Secret == "") .. ", holds the plain text " .. tostring(string.find(Secret, "docs secret", 1, true) ~= nil))
