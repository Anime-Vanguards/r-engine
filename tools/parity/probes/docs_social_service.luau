-- SocialService as Roblox's reference states it (expected/docs_social_service.txt names the page): the self-view methods
-- doing nothing when the self view is already hidden or visible
-- not counted (only type, existence, no-error or a read-back): SocialService:HideSelfView, SocialService:ShowSelfView
local SocialService = game:GetService("SocialService")
local function Ok(F)
	return tostring((pcall(F)))
end

-- "If this method is called while the self view is already hidden (visible), it does nothing."
print("hide-self-view " .. Ok(function()
	SocialService:HideSelfView()
end) .. " " .. Ok(function()
	SocialService:HideSelfView()
end))
print("show-self-view " .. Ok(function()
	SocialService:ShowSelfView()
end) .. " " .. Ok(function()
	SocialService:ShowSelfView()
end))
SocialService:HideSelfView()
