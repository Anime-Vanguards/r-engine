-- parity: loopback project=text-chat
-- A player's chat message as Roblox's reference states it (expected/loopback/docs_text_channel_messages.txt names the pages):
-- SendAsync fires SendingMessage on the sender, runs OnIncomingMessage "twice; first when the message is initially sent and received
-- locally, and again when the client receives the result", its Status Sending and then Success; MessageReceived gets it with its
-- TextSource, and its PrefixText "the Player.DisplayName of the user"; a channel's ShouldDeliverCallback gets the message and the
-- receiver's TextSource, and "the sender will see the message regardless"; a sender not in the channel, or whose CanSend is false, has
-- InvalidTextChannelPermissions; over 200 characters of metadata, "Metadata and Text properties set to empty strings"
-- members: TextChannel:SendAsync, TextChatService.SendingMessage
-- members: TextChatMessage.Status, TextChatMessage.PrefixText
--- server
local Player = P.player()
local TextChatService = game:GetService("TextChatService")
local function New(Name, Joined)
	local Channel = Instance.new("TextChannel")
	Channel.Name = Name
	Channel.Parent = TextChatService
	local Source = if Joined then (Channel:AddUserAsync(Player.UserId)) else nil
	return Channel, Source
end
P.meet("ready")
New("DocsOpen", true)
New("DocsNotIn", false)
local _, Silenced = New("DocsSilenced", true)
Silenced.CanSend = false
local Asked = New("DocsAsked", true)
Asked.ShouldDeliverCallback = function(Message, Source)
	print(`should-deliver {Message.Text} {Message.Metadata} from {Message.TextSource.UserId == Player.UserId} to {Source.UserId == Player.UserId}`)
	return nil
end
P.meet("made")
P.meet("done")
--- client
local TextChatService = game:GetService("TextChatService")
local LocalPlayer = game:GetService("Players").LocalPlayer
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
-- what the client's callbacks and events see of one SendAsync (SendingMessage's apart: no page says whether it or the first
-- OnIncomingMessage runs first)
local function Sent(Name, Text, Metadata)
	local Channel = TextChatService:WaitForChild(Name, 5)
	local Log, Sending = {}, {}
	local First = TextChatService.SendingMessage:Connect(function(Message)
		table.insert(Sending, Message.Text)
	end)
	local Second = Channel.MessageReceived:Connect(function(Message)
		local Source = Message.TextSource
		table.insert(Log, `received {Message.Text} {Message.Status.Name} by its sender {Source ~= nil and Source.UserId == LocalPlayer.UserId}`
			.. ` prefix {Message.PrefixText == LocalPlayer.DisplayName}`)
	end)
	Channel.OnIncomingMessage = function(Message)
		table.insert(Log, `incoming {Message.Status.Name}`)
		return nil
	end
	local Message = Channel:SendAsync(Text, Metadata)
	task.wait(0.2)
	First:Disconnect()
	Second:Disconnect()
	return Message, `sending {table.concat(Sending, ", ")}; {table.concat(Log, ", ")}`
end
P.meet("ready")
P.meet("made")
Show("sent", function()
	local Message, Log = Sent("DocsOpen", "hello", "Docs.Info")
	return `{Message.ClassName} {Message.Status.Name} "{Message.Text}" {Message.Metadata}; {Log}`
end)
Show("not-in-channel", function()
	return (Sent("DocsNotIn", "hello")).Status.Name
end)
Show("cannot-send", function()
	return (Sent("DocsSilenced", "hello")).Status.Name
end)
Show("long-metadata", function()
	local Message = Sent("DocsOpen", "hello", string.rep("x", 201))
	return `"{Message.Text}" "{Message.Metadata}"`
end)
Show("longest-metadata", function()
	local Message = Sent("DocsOpen", "hello", string.rep("x", 200))
	return `"{Message.Text}" {#Message.Metadata}`
end)
Show("asked", function()
	local Message = Sent("DocsAsked", "hello", "Docs.Asked")
	return `the sender has it {Message.Text} {Message.Status.Name}`
end)
P.meet("done")
