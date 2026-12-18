-- Members whose pages state no rule a script can check, as a Studio play test's client answers them (expected/studio_untested_client.txt
-- names the recording): CanViewBrandProjectAsync refused on a client, GetArrivingTeleportGui with no teleport, Content.fromObject on
-- three image Content properties, ChatTranslationEnabled's value, debug.profilebegin with no label
-- members: PolicyService:CanViewBrandProjectAsync, TeleportService:GetArrivingTeleportGui, debug.profilebegin
-- members: BackpackItem.TextureContent, ClickDetector.CursorIconContent
-- not counted (only a default, or no error, or a docs conflict probe's member): TextChatService.ChatTranslationEnabled, debug.profileend, Decal.ColorMapContent
-- ENG-API-2: what only a Studio play test's client can settle for members whose pages state no checkable rule (documented APIs
-- only). A LocalScript in StarterPlayerScripts of an unpublished, empty place; prints one line per check. Not run anywhere yet.
local function Try(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then "ok " .. tostring(Value) else "error " .. tostring(Value)))
end
local Player = game:GetService("Players").LocalPlayer
-- PolicyService:CanViewBrandProjectAsync on a client ("You must call this method on a server-side Script")
Try("brand-project-client", function() return game:GetService("PolicyService"):CanViewBrandProjectAsync(Player, "1") end)
-- TeleportService:GetArrivingTeleportGui in a session no teleport started
Try("arriving-teleport-gui", function() return game:GetService("TeleportService"):GetArrivingTeleportGui() end)
-- "Only asset URIs are supported for this property": a Content of an object, and of a non-asset uri
local Image = game:GetService("AssetService"):CreateEditableImage({ Size = Vector2.new(4, 4) })
for _, Case in { { "Decal", "ColorMapContent" }, { "Tool", "TextureContent" }, { "ClickDetector", "CursorIconContent" } } do
	Try(Case[2] .. "-object", function() local Item = Instance.new(Case[1]) Item[Case[2]] = Content.fromObject(Image) return Item[Case[2]].SourceType end)
	Try(Case[2] .. "-file-uri", function() local Item = Instance.new(Case[1]) Item[Case[2]] = Content.fromUri("rbxasset://textures/face.png") return Item[Case[2]].SourceType end)
end
-- TextChatService.ChatTranslationEnabled's value for the play client
Try("chat-translation", function() return game:GetService("TextChatService").ChatTranslationEnabled end)
-- debug.profilebegin with no label, and an unmatched profileend
Try("profilebegin-nil", function() return debug.profilebegin(nil) end)
Try("profileend-unmatched", function() return debug.profileend() end)
