-- parity: loopback
-- What a player who joined by themselves carries, as the reference states it: GetJoinData has none of a teleport's fields, and
-- FollowUserId is 0.
-- members: Player:GetJoinData, Player.FollowUserId
--- server
local Player = P.player()
local Data = Player:GetJoinData()
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#GetJoinData: "Returns a dictionary containing information describing how the player joins the experience.", "Only present if the player teleports to the current experience", "Only present if the player teleports to the current place", "Only present if the player teleported as part of a group.", "Only present if <code>teleportData</code> was specified"
print("without a teleport: SourceGameId " .. tostring(Data.SourceGameId) .. ", SourcePlaceId " .. tostring(Data.SourcePlaceId) .. ", Members " .. tostring(Data.Members) .. ", TeleportData " .. tostring(Data.TeleportData))
-- docs: https://create.roblox.com/docs/reference/engine/classes/Player#FollowUserId: "or `0` if the player did not follow anyone in"
print("FollowUserId: " .. P.num(Player.FollowUserId))
