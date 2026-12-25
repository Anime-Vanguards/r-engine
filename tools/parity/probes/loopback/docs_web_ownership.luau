-- parity: loopback web
-- What a player owns, as Roblox's reference states it (expected/loopback/docs_web_ownership.txt names the pages).
-- The answers come from a made-up client profile, web-profile.json (`loopback web`): no real user, group or item, and no request.
-- members: MarketplaceService:UserOwnsGamePassAsync, MarketplaceService:PlayerOwnsAssetAsync, MarketplaceService:PlayerOwnsBundleAsync, MarketplaceService:GetUserSubscriptionStatusAsync, BadgeService:UserHasBadgeAsync, BadgeService:GetUserBadgesAsync, BadgeService:AwardBadgeAsync
local Market, Badges = game:GetService("MarketplaceService"), game:GetService("BadgeService")
local Player = P.player()
-- "Returns true if the user with the given Player.UserId owns the pass", "You can use this method on both the client and the server"
print("pass", Market:UserOwnsGamePassAsync(Player.UserId, 930000001), Market:UserOwnsGamePassAsync(Player.UserId, 930000002))
-- Owned "Whether the player purchased the pass", Active "Whether the player currently has access through a purchase or an active trial",
-- StartTime and EndTime "Included while a trial is active"
for _, Id in { 930000001, 930000002 } do
	local Pass = Market:GetPassOwnershipAsync(Player, Id)
	print("pass ownership", Id, Pass.Owned, Pass.Active, "trial", Pass.StartTime ~= nil, Pass.EndTime ~= nil)
end
-- "Returns whether the inventory of a specific user contains an asset", and "contains a bundle"
print("asset", Market:PlayerOwnsAssetAsync(Player, 940000001), Market:PlayerOwnsAssetAsync(Player, 940000002))
print("bundle", Market:PlayerOwnsBundleAsync(Player, 950000001), Market:PlayerOwnsBundleAsync(Player, 950000002))
-- IsSubscribed: "True if the user's subscription is active."
for _, Id in { "EXP-900000001", "EXP-900000002" } do
	local Status = Market:GetUserSubscriptionStatusAsync(Player, Id)
	print("subscription", Id, Status.IsSubscribed, typeof(Status.IsRenewing))
end
-- "Checks and returns whether a Player owns a badge given their Player.UserId and the badge ID."
print("badge", Badges:UserHasBadgeAsync(Player.UserId, 960000001), Badges:UserHasBadgeAsync(Player.UserId, 960000009))
--- server
-- "returns, for each badge the player owns, a dictionary containing the badge's ID and the date it was awarded", "Not guaranteed to be
-- in the same order as the input list", "Empty if none of the provided badges are owned by the given user"
local Owned = Badges:GetUserBadgesAsync(Player.UserId, { 960000002, 960000009, 960000001 })
table.sort(Owned, function(A, B)
	return A.BadgeId < B.BadgeId
end)
for _, Entry in Owned do
	print("awarded", Entry.BadgeId, typeof(Entry.AwardedDate), Entry.AwardedDate:ToIsoDate())
end
print("none owned", #Badges:GetUserBadgesAsync(Player.UserId, { 960000009 }))
-- "Maximum length of 100."
print("101 badges", (pcall(Badges.GetUserBadgesAsync, Badges, Player.UserId, table.create(101, 960000001))))
-- AwardBadgeAsync: "Boolean of `true` if the badge was awarded successfully", and to be: "The player must be presently connected to the
-- experience", "The player must not already have the badge", "The badge must be enabled"
print("award", Badges:AwardBadgeAsync(Player.UserId, 960000003), "now has it", Badges:UserHasBadgeAsync(Player.UserId, 960000003))
print("award again", Badges:AwardBadgeAsync(Player.UserId, 960000003))
print("award owned", Badges:AwardBadgeAsync(Player.UserId, 960000001))
print("award disabled", Badges:AwardBadgeAsync(Player.UserId, 960000004), Badges:UserHasBadgeAsync(Player.UserId, 960000004))
print("award to nobody here", Badges:AwardBadgeAsync(900000002, 960000003))
--- client
-- "The badge must be awarded from a server script [...] not from a client script"
print("client award", Badges:AwardBadgeAsync(Player.UserId, 960000003))
