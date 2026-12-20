-- parity: loopback project=text-chat
-- TextChatService's display callbacks as Roblox's reference states them (expected/loopback/docs_chat_display.txt names the page):
-- OnChatWindowAdded is "Called when a new message is about to be displayed in the chat window", OnBubbleAdded "when a bubble chat is about
-- to be displayed"; for the client sending a message each "is run twice: first when the message is initially sent and received
-- locally, then again when the client receives the result of the filtered message from the server"; for DisplayBubble, "adornee will be
-- the partOrCharacter provided, and message.TextSource will be nil"
-- members: TextChatService.OnChatWindowAdded, TextChatService.OnBubbleAdded
--- server
local Player = P.player()
local TextChatService = game:GetService("TextChatService")
P.meet("ready")
local Channel = Instance.new("TextChannel")
Channel.Name = "DocsShown"
Channel.Parent = TextChatService
Channel:AddUserAsync(Player.UserId)
local Part = Instance.new("Part")
Part.Name = "DocsAdornee"
Part.Anchored = true
Part.Parent = workspace
P.meet("made")
P.meet("done")
--- client
local TextChatService = game:GetService("TextChatService")
local LocalPlayer = game:GetService("Players").LocalPlayer
P.meet("ready")
P.meet("made")
local Channel = TextChatService:WaitForChild("DocsShown", 5)
local Part = workspace:WaitForChild("DocsAdornee", 5)
local Window, Bubbles = {}, {}
TextChatService.OnChatWindowAdded = function(Message)
	table.insert(Window, `{Message.ClassName} {Message.Text} {Message.Status.Name}`)
	return nil
end
TextChatService.OnBubbleAdded = function(Message, Adornee)
	local Source = Message.TextSource
	table.insert(Bubbles, `{Message.ClassName} {Message.Text} by its sender {Source ~= nil and Source.UserId == LocalPlayer.UserId} on the part {Adornee == Part}`)
	return nil
end
Channel:SendAsync("hello")
task.wait(0.3)
print("window " .. table.concat(Window, ", "))
print("bubble " .. table.concat(Bubbles, ", "))
table.clear(Bubbles)
TextChatService:DisplayBubble(Part, "from the part")
task.wait(0.3)
print("display-bubble " .. table.concat(Bubbles, ", "))
TextChatService.OnChatWindowAdded = nil
TextChatService.OnBubbleAdded = nil
P.meet("done")
