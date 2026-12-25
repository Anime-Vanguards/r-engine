-- parity: project=text-chat
-- A system message's TextChatMessage on a client with TextChatService enabled in Studio: the fields the reference leaves
-- open for TextChannel:DisplaySystemMessage (Text, PrefixText, TextSource, Status, Translation), whether the returned
-- message is the one MessageReceived passes, how many times each OnIncomingMessage callback runs, and the order of
-- TextChannel.MessageReceived and TextChatService.MessageReceived
-- members: TextChatMessage.Text, TextChatMessage.PrefixText, TextChatMessage.TextSource, TextChatMessage.Status
-- members: TextChatMessage.Translation, TextChannel.MessageReceived, TextChatService.MessageReceived
-- a step a server may refuse: its error is a line of its own, and the next steps still run
local function Step(Label, Run)
	local Ok, Message = pcall(Run)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end
local TextChatService = game:GetService("TextChatService")
local Channel = Instance.new("TextChannel")
Channel.Name = "ProbeChannel"
Channel.Parent = TextChatService
P.sync()
local Events = {}
local Received
Step("service-callback", function()
	TextChatService.OnIncomingMessage = function()
		table.insert(Events, "service-callback")
		return nil
	end
end)
Step("channel-callback", function()
	Channel.OnIncomingMessage = function()
		table.insert(Events, "channel-callback")
		return nil
	end
end)
Channel.MessageReceived:Connect(function(Message)
	table.insert(Events, "channel-received")
	Received = Message
end)
TextChatService.MessageReceived:Connect(function()
	table.insert(Events, "service-received")
end)
local Message
Step("display", function()
	Message = Channel:DisplaySystemMessage("System hello", "Probe.Info")
end)
local function Describe(Label, M)
	if typeof(M) ~= "Instance" then
		print(Label .. " " .. typeof(M))
		return
	end
	print(Label .. " text=" .. M.Text .. " prefix=[" .. M.PrefixText .. "] source=" .. tostring(M.TextSource) .. " status="
		.. M.Status.Name .. " translation=[" .. M.Translation .. "] metadata=" .. M.Metadata)
end
Describe("returned", Message)
print("events-before-wait " .. table.concat(Events, " "))
P.sync()
print("events " .. table.concat(Events, " "))
Describe("received", Received)
print("received-is-returned " .. tostring(Received == Message))
Step("service-callback-cleared", function()
	TextChatService.OnIncomingMessage = nil
end)
Channel:Destroy()
