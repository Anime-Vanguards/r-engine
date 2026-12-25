-- Chat (the legacy chat service) as Roblox's reference states it (expected/docs_chat.txt names the pages): LoadDefaultChat
-- defaulting to true and refusing a script's write, BubbleChatEnabled written on a client, Chat:Chat firing Chatted with
-- its part, message and colour (Blue by default), chat callbacks returning what the registered function returns, an
-- unregistered or server-only callback raising an error on a client, and SetBubbleChatSettings working on a client
-- members: Chat.LoadDefaultChat, Chat:Chat, Chat.Chatted, Chat:RegisterChatCallback
-- members: Chat:InvokeChatCallback
-- not counted (only type, existence, no-error or a read-back): Chat.BubbleChatEnabled, Chat:SetBubbleChatSettings
local Chat = game:GetService("Chat")
local function Ok(F)
	return tostring((pcall(F)))
end
-- a step a server may refuse: its error is a line of its own, and the next steps still run
local function Step(Label, Run)
	local Ok, Message = pcall(Run)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end

-- "This property defaults to true. It is not writable by scripts at runtime."
print("load-default-chat " .. tostring(Chat.LoadDefaultChat))
print("load-default-chat-write " .. Ok(function()
	Chat.LoadDefaultChat = false
end) .. " " .. tostring(Chat.LoadDefaultChat))
-- "by using a LocalScript: ChatService.BubbleChatEnabled = true"
Chat.BubbleChatEnabled = true
print("bubble-chat-true " .. tostring(Chat.BubbleChatEnabled))
Chat.BubbleChatEnabled = false
print("bubble-chat-false " .. tostring(Chat.BubbleChatEnabled))

-- "The Chat function fires the Chat.Chatted event with the parameters specified"; color defaults to Blue ("the default
-- value passed to Chat()", Enum.ChatColor)
local Head = Instance.new("Part")
Head.Anchored = true
Head.Parent = workspace
P.sync()
local Got = {}
Chat.Chatted:Connect(function(Part, Message, Color)
	table.insert(Got, { Part, Message, Color })
end)
Chat:Chat(Head, "Hello")
Chat:Chat(Head, "Again", Enum.ChatColor.Red)
P.sync()
print("chatted-count " .. #Got)
for Index, Each in Got do
	print("chatted-" .. Index .. " " .. tostring(Each[1] == Head) .. " " .. tostring(Each[2]) .. " " .. tostring(Each[3]))
end
Head:Destroy()

-- "It will return the result of the registered function, or raise an error if no function has been registered"
Step("register-client-only", function()
	Chat:RegisterChatCallback(Enum.ChatCallbackType.OnClientFormattingMessage, function(...)
		return select("#", ...), ...
	end)
end)
print("invoke-registered " .. P.try(function()
	return Chat:InvokeChatCallback(Enum.ChatCallbackType.OnClientFormattingMessage, "message", 2)
end))
-- OnClientSendingMessage: "Not invoked at this time", and nothing registers it here
print("invoke-unregistered " .. Ok(function()
	return Chat:InvokeChatCallback(Enum.ChatCallbackType.OnClientSendingMessage, "message")
end))
-- "Attempting to register a server- or client- only callback on a peer that isn't a server or client respectively will
-- raise an error"; OnServerReceivingMessage is "Server-only"
print("register-server-only " .. Ok(function()
	Chat:RegisterChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage, function(Message)
		return Message
	end)
end))
-- "This function is client-side only"
print("bubble-settings " .. Ok(function()
	Chat:SetBubbleChatSettings({})
end))
