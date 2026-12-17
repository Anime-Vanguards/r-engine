-- MarketplaceService as Roblox's reference states it (expected/docs_marketplace_service.txt names the page), without the
-- web: PromptRobuxTransferAsync throwing on a client
-- members: MarketplaceService:PromptRobuxTransferAsync
local function Ok(F)
	return tostring((pcall(F)))
end

-- "This method throws an error if: ... The method is called from the client instead of the server."
print("robux-transfer-client " .. Ok(function()
	return game:GetService("MarketplaceService"):PromptRobuxTransferAsync(game:GetService("Players").LocalPlayer, 1, 10)
end))
