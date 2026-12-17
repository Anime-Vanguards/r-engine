-- parity: loopback
-- Chat:SetBubbleChatSettings as Roblox's reference states it (expected/loopback/docs_chat_bubble_settings.txt names the page): "This
-- function is client-side only, attempting to call it on the server will trigger an error."
-- members: Chat:SetBubbleChatSettings
local Chat = game:GetService("Chat")
--- server
P.player()
P.meet("ready")
print("server-call-raises " .. tostring(not pcall(Chat.SetBubbleChatSettings, Chat, { MaxDistance = 50 })))
P.meet("done")
--- client
P.meet("ready")
P.meet("done")
