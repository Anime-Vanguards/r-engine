-- Which of TextChatService's and TextChannel's calls a place whose TextChatService.ChatVersion is LegacyChatService refuses, each on
-- its own line: the reference says the legacy version "effectively disables TextChatService" and not which calls raise or in what
-- words (no expected file: Studio records it)
-- members: TextChannel:DisplaySystemMessage, TextChannel:SendAsync, TextChannel.OnIncomingMessage, TextChatService.OnIncomingMessage
-- members: TextChannel.MessageReceived, TextChatService.MessageReceived, TextChatService:DisplayBubble
local TextChatService = game:GetService("TextChatService")
local Channel = Instance.new("TextChannel")
Channel.Name = "ProbeChannel"
Channel.Parent = TextChatService
P.sync()
print("version " .. TextChatService.ChatVersion.Name)
local function Try(Label, Call)
	local Results = table.pack(pcall(Call))
	if not Results[1] then
		print(Label .. " error " .. P.err(Results[2]))
		return
	end
	local Out = {}
	for Index = 2, Results.n do
		table.insert(Out, typeof(Results[Index]))
	end
	print(Label .. " ok " .. table.concat(Out, " "))
end
local Events = {}
Try("set-service-callback", function()
	TextChatService.OnIncomingMessage = function()
		table.insert(Events, "service-callback")
		return nil
	end
end)
Try("set-channel-callback", function()
	Channel.OnIncomingMessage = function()
		table.insert(Events, "channel-callback")
		return nil
	end
end)
Try("set-should-deliver", function()
	Channel.ShouldDeliverCallback = function()
		return true
	end
end)
Try("connect-channel-received", function()
	Channel.MessageReceived:Connect(function()
		table.insert(Events, "channel-received")
	end)
end)
Try("connect-service-received", function()
	TextChatService.MessageReceived:Connect(function()
		table.insert(Events, "service-received")
	end)
end)
Try("display-system-message", function()
	return Channel:DisplaySystemMessage("System hello", "Probe.Info")
end)
Try("display-system-message-no-metadata", function()
	return Channel:DisplaySystemMessage("System hello")
end)
Try("display-system-message-nothing", function()
	return (Channel :: any):DisplaySystemMessage()
end)
Try("send-async", function()
	return Channel:SendAsync("hello")
end)
Try("display-bubble", function()
	local Part = Instance.new("Part")
	Part.Parent = workspace
	TextChatService:DisplayBubble(Part, "hello")
	Part:Destroy()
end)
P.sync()
print("events " .. table.concat(Events, " "))
Try("clear-service-callback", function()
	TextChatService.OnIncomingMessage = nil
end)
Channel:Destroy()
