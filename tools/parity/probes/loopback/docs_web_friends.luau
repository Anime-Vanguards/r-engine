-- parity: loopback web
-- Friends and user infos, as Roblox's reference states them (expected/loopback/docs_web_friends.txt names the pages).
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: Player:IsFriendsWithAsync, Player:GetFriendsOnlineAsync, Player:GetFriendsInUniverseAsync, Player:GetFriendsWhoPlayedAsync, UserService:GetUserInfosByUserIdsAsync
--- client
local Player = P.player()
-- "asking whether a player is a friend of another user"
print("friend", Player:IsFriendsWithAsync(900000002), Player:IsFriendsWithAsync(900000005), Player:IsFriendsWithAsync(900000008))
-- "returns a dictionary array of online friends"; "`PlaceId` won't be present when `LocationType` is `0` (mobile website)"
local Online = Player:GetFriendsOnlineAsync()
table.sort(Online, function(A, B)
	return A.VisitorId < B.VisitorId
end)
for _, Friend in Online do
	print("online", Friend.VisitorId, Friend.UserName, Friend.IsOnline, Friend.LocationType, Friend.PlaceId)
end
-- "The maximum number of online friends to return."
print("at most", #Player:GetFriendsOnlineAsync(2), #Player:GetFriendsOnlineAsync(1))
-- "returns a dictionary array of friends currently playing in the same universe (all of the places in the same experience)"
for _, Friend in Player:GetFriendsInUniverseAsync() do
	print("in universe", Friend.User, Friend.PlaceId, Friend.GameId)
end
-- "Returns an array of user IDs of any friends who have previously played this game."
local Played = Player:GetFriendsWhoPlayedAsync()
table.sort(Played)
print("played", table.concat(Played, " "))
-- "It's possible to receive fewer user info objects than requested if one or more of the UserIds in the request array are
-- invalid, such as negative numbers"; "a response with zero results if all UserIds are invalid"; "If a Roblox user does not have
-- a Player.DisplayName associated with their account, this function will instead return the same string as the user's username"
local Users = game:GetService("UserService")
local Infos = Users:GetUserInfosByUserIdsAsync({ 900000003, -5, 900000002 })
table.sort(Infos, function(A, B)
	return A.Id < B.Id
end)
for _, Info in Infos do
	print("info", Info.Id, Info.Username, Info.DisplayName)
end
print("infos", #Infos, #Users:GetUserInfosByUserIdsAsync({ -5, -6 }))
