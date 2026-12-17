-- AnalyticsService as Roblox's reference states it (expected/docs_analytics_service.txt names the page), without the web:
-- GetPlayerSegmentsAsync throwing on a client
-- members: AnalyticsService:GetPlayerSegmentsAsync
local function Ok(F)
	return tostring((pcall(F)))
end

-- "This server-only method ..."; "This method throws only when called from the client or when the player argument is invalid."
print("player-segments-client " .. Ok(function()
	return game:GetService("AnalyticsService"):GetPlayerSegmentsAsync(game:GetService("Players").LocalPlayer)
end))
