-- parity: loopback
-- The three Builders Club tiers of Enum.MembershipType "are no longer available for purchase and are retained only for backward
-- compatibility. All active paid memberships are represented by Enum.MembershipType.Premium". So no player holds one, on either side:
-- what the player's MembershipType is against each, that it is None or Premium, and that no script gives a player one.
-- members: Enum.MembershipType.BuildersClub, Enum.MembershipType.TurboBuildersClub, Enum.MembershipType.OutrageousBuildersClub
local Player = P.player()
local Held = Player.MembershipType
print("is one of the two a player can have", Held == Enum.MembershipType.None or Held == Enum.MembershipType.Premium)
for _, Tier in { Enum.MembershipType.BuildersClub, Enum.MembershipType.TurboBuildersClub, Enum.MembershipType.OutrageousBuildersClub } do
	print(Tier.Name, "held", Player.MembershipType == Tier, "given by a script", P.try(function()
		(Player :: any).MembershipType = Tier
	end))
	print(Tier.Name, "after", Player.MembershipType == Held, "between None and Premium", Tier.Value > Enum.MembershipType.None.Value and Tier.Value < Enum.MembershipType.Premium.Value, "found by its value", Enum.MembershipType:FromValue(Tier.Value) == Tier)
end
--- server
P.meet("done")
--- client
P.meet("done")
