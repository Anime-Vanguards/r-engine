-- parity: loopback clients=2 project=text-chat
-- Who gets a channel's message, as Roblox's reference states it (expected/loopback/docs_text_channel_delivery.txt names the page), on
-- two clients of which the first sends: a TextChannel's ShouldDeliverCallback is "Called for each client", "needs to return a truthy
-- value such as true, 1, or "hello" to deliver the message to said client", and with "anything else (including nil), the message
-- won't be delivered to that client, although the sender will see the message regardless"
-- members: TextChannel.ShouldDeliverCallback
--- server
local Answers = { yes = true, one = 1, word = "hello", no = false }
local Channel = Instance.new("TextChannel")
Channel.Name = "DocsDelivery"
local Asked = {}
Channel.ShouldDeliverCallback = function(Message, Source)
	Asked[Message.Text] = (Asked[Message.Text] or 0) + 1
	return Answers[Message.Text]
end
Channel.Parent = game:GetService("TextChatService")
for _, Player in P.players() do
	Channel:AddUserAsync(Player.UserId)
end
P.meet("ready")
P.meet("sent")
for _, Text in { "yes", "one", "word", "no", "none" } do
	print(`asked {Text} {Asked[Text]}`)
end
P.meet("done")
--- client
local Channel = game:GetService("TextChatService"):WaitForChild("DocsDelivery", 5)
local Got = {}
Channel.MessageReceived:Connect(function(Message)
	table.insert(Got, Message.Text)
end)
P.meet("ready")
if P.client == 1 then
	for _, Text in { "yes", "one", "word", "no", "none" } do
		print(`sent {Text} {Channel:SendAsync(Text).Status.Name}`)
	end
end
task.wait(0.5)
P.meet("sent")
if P.client ~= 1 then
	print("got " .. table.concat(Got, " "))
end
P.meet("done")
