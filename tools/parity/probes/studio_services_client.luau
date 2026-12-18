-- What the web-backed and chat services answer on a client where the reference does not give it (to be recorded in a
-- Studio play test): the outcome and message of client calls to members the pages call server-only or leave open, the
-- messages of the client refusals the pages only describe, and the teleport data of a client that did not teleport
-- members: SocialService:GetPlayersByPartyId, MarketplaceService:BindReceiptHandler, MarketplaceService:PromptBulkPurchase
-- members: TextChatService:GetChatGroupsAsync, TextChannel:SetDirectChatRequester, TextChannel:AddUserAsync
-- members: Chat:CanUserChatAsync, Chat:CanUsersChatAsync, UserService:GetUserFromGlobalUserIdAsync
-- members: AnalyticsService:LogCustomEvent, TeleportService:GetLocalPlayerTeleportData
local Players = game:GetService("Players")
local Player = Players.LocalPlayer
local Chat = game:GetService("Chat")
local TextChatService = game:GetService("TextChatService")

local function Try(Label, F)
	print(Label .. " " .. P.try(F))
end

-- members the pages leave open on a client
Try("party-players", function()
	return #game:GetService("SocialService"):GetPlayersByPartyId("probe-party-nobody-is-in")
end)
Try("bind-receipt-handler", function()
	local Connection = game:GetService("MarketplaceService"):BindReceiptHandler(Enum.ReceiptType.DeveloperProduct, function()
		return Enum.ReceiptDecision.NotProcessedYet
	end)
	local Kind = typeof(Connection)
	if Kind == "RBXScriptConnection" then
		Connection:Disconnect()
	end
	return Kind
end)
Try("bulk-purchase-empty", function()
	game:GetService("MarketplaceService"):PromptBulkPurchase(Player, {}, {})
end)
Try("chat-groups", function()
	return typeof(TextChatService:GetChatGroupsAsync({}))
end)
local Channel = Instance.new("TextChannel")
Channel.Parent = TextChatService
Try("direct-chat-requester-default", function()
	return Channel.DirectChatRequester
end)
Try("set-direct-chat-requester", function()
	Channel:SetDirectChatRequester(Player)
	return Channel.DirectChatRequester == Player
end)
Try("add-user", function()
	local Source, Created = Channel:AddUserAsync(Player.UserId)
	return typeof(Source), Created
end)
Channel:Destroy()
-- (a user who is never the local one: r-engine's local player is user 1, a Studio play test's the signed-in account)
Try("legacy-can-user-chat-other", function()
	return Chat:CanUserChatAsync(Player.UserId + 1)
end)
Try("legacy-can-users-chat", function()
	return Chat:CanUsersChatAsync(1, 2)
end)
Try("global-user-id", function()
	return typeof(game:GetService("UserService"):GetUserFromGlobalUserIdAsync(1))
end)
Try("log-custom-event", function()
	game:GetService("AnalyticsService"):LogCustomEvent(Player, "ProbeEvent")
end)
Try("teleport-data", function()
	return game:GetService("TeleportService"):GetLocalPlayerTeleportData()
end)

-- the messages of refusals the docs probes check only as an error
Try("teleport-async-client", function()
	return game:GetService("TeleportService"):TeleportAsync(1818, { Player })
end)
Try("robux-transfer-client", function()
	return game:GetService("MarketplaceService"):PromptRobuxTransferAsync(Player, 1, 10)
end)
Try("player-segments-client", function()
	return game:GetService("AnalyticsService"):GetPlayerSegmentsAsync(Player)
end)
Try("can-user-chat-absent", function()
	return TextChatService:CanUserChatAsync(Player.UserId + 1)
end)
Try("invoke-unregistered", function()
	return Chat:InvokeChatCallback(Enum.ChatCallbackType.OnClientSendingMessage, "message")
end)
Try("register-server-only", function()
	Chat:RegisterChatCallback(Enum.ChatCallbackType.OnServerReceivingMessage, function(Message)
		return Message
	end)
end)
Try("load-default-chat-write", function()
	Chat.LoadDefaultChat = false
end)
Try("selection-thickness-write", function()
	game:GetService("Selection").SelectionThickness = 0.5
end)
