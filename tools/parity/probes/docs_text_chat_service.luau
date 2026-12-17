-- TextChatService as Roblox's reference states it (expected/docs_text_chat_service.txt names the page): its boolean
-- properties, the chat-permission methods erroring for users not in the server, and DisplayBubble on a client firing
-- BubbleDisplayed with the part and a TextChatMessage
-- members: TextChatService:CanUserChatAsync, TextChatService:CanUsersChatAsync, TextChatService:CanUsersDirectChatAsync
-- members: TextChatService:DisplayBubble, TextChatService.BubbleDisplayed
-- not counted (only type, existence, no-error or a read-back): TextChatService.ChatTranslationEnabled, TextChatService.CreateDefaultCommands, TextChatService.CreateDefaultTextChannels
local TextChatService = game:GetService("TextChatService")
local function Ok(F)
	return tostring((pcall(F)))
end

-- type: boolean
print("chat-translation-enabled " .. typeof(TextChatService.ChatTranslationEnabled))
print("create-default-commands " .. typeof(TextChatService.CreateDefaultCommands))
print("create-default-text-channels " .. typeof(TextChatService.CreateDefaultTextChannels))

-- user ids 987654321 and 987654322 are not in this server (1 may be an offline client's own player)
-- CanUserChatAsync: "Errors if the userId is not in the current server"
print("can-user-chat-absent " .. Ok(function()
	return TextChatService:CanUserChatAsync(987654321)
end))
-- CanUsersChatAsync: "Both users must be in the current server, otherwise an error will occur"
print("can-users-chat-absent " .. Ok(function()
	return TextChatService:CanUsersChatAsync(987654321, 987654322)
end))
-- CanUsersDirectChatAsync: requesterUserId "If the user is not in the current server, this method will error"
print("can-users-direct-chat-absent " .. Ok(function()
	return TextChatService:CanUsersDirectChatAsync(987654321, { 987654322 })
end))

-- DisplayBubble "fires the BubbleDisplayed event with the parameters specified in this method" (a LocalScript's method)
local Head = Instance.new("Part")
Head.Anchored = true
Head.Parent = workspace
P.sync()
local Got = {}
TextChatService.BubbleDisplayed:Connect(function(Part, Message)
	table.insert(Got, { Part, Message })
end)
TextChatService:DisplayBubble(Head, "Bubble text")
P.sync()
print("bubble-displayed-count " .. #Got)
if Got[1] then
	local Message = Got[1][2]
	print("bubble-displayed-args " .. tostring(Got[1][1] == Head) .. " " .. typeof(Message) .. " "
		.. (if typeof(Message) == "Instance" then Message.ClassName else "-"))
end
Head:Destroy()
