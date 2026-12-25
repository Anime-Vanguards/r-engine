-- parity: project=text-chat
-- TextChannel and the TextChatMessage it makes, as Roblox's reference states them (expected/docs_text_channel.txt names the
-- pages): DisplaySystemMessage on a client returning a TextChatMessage whose Metadata is its second argument and whose
-- TextChannel is the channel, the message's documented types and nil defaults, unique MessageIds, MessageReceived firing
-- on the channel and on TextChatService, TextChatService.OnIncomingMessage running before the channel's OnIncomingMessage,
-- a returned TextChatMessageProperties merged into the received message, and DirectChatRequester refusing a write
-- members: TextChannel:DisplaySystemMessage, TextChannel.MessageReceived, TextChannel.OnIncomingMessage, TextChannel.DirectChatRequester
-- members: TextChatService.MessageReceived, TextChatService.OnIncomingMessage
-- members: TextChatMessage.Metadata, TextChatMessage.TextChannel, TextChatMessage.MessageId
-- members: TextChatMessage.Text
-- members: TextChatMessage.BubbleChatMessageProperties, TextChatMessage.ChatWindowMessageProperties
-- not counted (only type, existence, no-error or a read-back): TextChatMessage.Status, TextChatMessage.Timestamp, TextChatMessage.Translation, TextChatMessage.PrefixText
local TextChatService = game:GetService("TextChatService")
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

local Channel = Instance.new("TextChannel")
Channel.Name = "ProbeChannel"
Channel.Parent = TextChatService
-- "This property can only be set using SetDirectChatRequester()"; tags: ReadOnly
print("direct-chat-requester-write " .. Ok(function()
	Channel.DirectChatRequester = nil
end))

P.sync()
local Calls = {}
local function Note(Metadata, Who)
	Calls[Metadata] = Calls[Metadata] or {}
	table.insert(Calls[Metadata], Who)
end
Step("service-callback", function()
	TextChatService.OnIncomingMessage = function(Message)
		Note(Message.Metadata, "service")
		return nil
	end
end)
Step("channel-callback", function()
	Channel.OnIncomingMessage = function(Message)
		Note(Message.Metadata, "channel")
		if Message.Metadata == "Probe.Override" then
			local Properties = Instance.new("TextChatMessageProperties")
			Properties.Text = "Overridden"
			return Properties
		end
		return nil
	end
end)
local ChannelReceived, ServiceReceived = {}, {}
Channel.MessageReceived:Connect(function(Message)
	ChannelReceived[Message.Metadata] = Message
end)
TextChatService.MessageReceived:Connect(function(Message)
	ServiceReceived[Message.Metadata] = Message
end)

-- "Returns: A TextChatMessage"; Metadata: "The second argument of TextChannel:SendAsync() and
-- TextChannel:DisplaySystemMessage() is used to populate this field"; TextChannel: "A reference to the origin TextChannel"
local First, Second
Step("display", function()
	First = Channel:DisplaySystemMessage("System hello", "Probe.Info")
	Second = Channel:DisplaySystemMessage("Other text", "Probe.Override")
end)
print("returned-class " .. (if typeof(First) == "Instance" then First.ClassName else typeof(First)))
if typeof(First) == "Instance" and typeof(Second) == "Instance" then
	print("returned-metadata " .. First.Metadata .. " " .. Second.Metadata)
	print("returned-channel " .. tostring(First.TextChannel == Channel))
	print("returned-status " .. typeof(First.Status) .. " " .. tostring(First.Status.EnumType == Enum.TextChatMessageStatus))
	-- "A unique identifier for the TextChatMessage"
	print("message-id " .. typeof(First.MessageId) .. " " .. tostring(First.MessageId ~= Second.MessageId))
	print("timestamp " .. typeof(First.Timestamp))
	print("text-types " .. typeof(First.Text) .. " " .. typeof(First.Translation) .. " " .. typeof(First.PrefixText))
	-- "This property is nil by default"
	print("bubble-properties " .. tostring(First.BubbleChatMessageProperties))
	print("chat-window-properties " .. tostring(First.ChatWindowMessageProperties))
end

P.sync()
-- "fires when TextChannel:DisplaySystemMessage() is invoked on the client"
local Info, Override = ChannelReceived["Probe.Info"], ChannelReceived["Probe.Override"]
print("channel-received " .. tostring(Info ~= nil) .. " " .. tostring(Override ~= nil))
print("service-received " .. tostring(ServiceReceived["Probe.Info"] ~= nil) .. " " .. tostring(ServiceReceived["Probe.Override"] ~= nil))
-- "this TextChatService.OnIncomingMessage callback runs before any TextChannel.OnIncomingMessage callbacks"
print("callbacks-info " .. table.concat(Calls["Probe.Info"] or {}, " "))
print("callbacks-override " .. table.concat(Calls["Probe.Override"] or {}, " "))
-- system messages "aren't automatically filtered or localized"; "The TextChatMessage parameter is the final result of any
-- functions bound to ... OnIncomingMessage": the returned properties' Text is merged in
if Info then
	print("received-text " .. Info.Text .. " " .. tostring(Info.TextChannel == Channel))
end
if Override then
	print("received-override " .. Override.Text .. " " .. Override.Metadata)
end

Step("service-callback-cleared", function()
	TextChatService.OnIncomingMessage = nil
end)
Channel:Destroy()
