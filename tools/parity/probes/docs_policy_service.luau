-- PolicyService as Roblox's reference states it (expected/docs_policy_service.txt names the page), without the web:
-- GetPolicyInfoForPlayerAsync's quoted error for an instance that is not a Player
-- members: PolicyService:GetPolicyInfoForPlayerAsync
-- the page's error messages: "Instance was not a player" when "The player parameter is not a Player instance"
print("policy-not-player " .. P.try(function()
	return game:GetService("PolicyService"):GetPolicyInfoForPlayerAsync(Instance.new("Folder"))
end))
