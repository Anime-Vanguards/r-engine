-- parity: loopback project=text-chat
-- Player.Chatted when the player sends a message, as a server and its client record it (expected/loopback/player_chatted.txt
-- names the recording): its place's TextChatService.ChatVersion is TextChatService (places/text-chat.project.json), the
-- client sends to a TextChannel the server made, and each side says what Chatted gave it: the message and the recipient
-- ("This event fires when a Player types a message and presses Enter in Roblox's provided chat bar")
-- Studio only (coordinator's ruling, 2026-12-19): our automation tool's takes of this probe (two alike, 2026-12-19 07:22Z) show no
-- server Chatted and an empty message on the client, which is what a blocked text filter looks like; the filter is Roblox's web,
-- which those sessions can't reach. So its expected file comes from an unmodified Studio play test only, never from those takes.
-- members: Player.Chatted
local TextChatService = game:GetService("TextChatService")
local function Listen(Player)
	local Heard = {}
	Player.Chatted:Connect(function(Message, Recipient)
		table.insert(Heard, tostring(Message) .. " " .. tostring(Recipient))
	end)
	return function()
		return #Heard .. " " .. table.concat(Heard, ", ")
	end
end
--- server
local Player = P.player()
local Heard = Listen(Player)
print("chat version " .. tostring(TextChatService.ChatVersion))
local Channel = Instance.new("TextChannel")
Channel.Name = "ChattedChannel"
Channel.Parent = TextChatService
print("add user " .. P.try(function()
	return typeof(Channel:AddUserAsync(Player.UserId))
end))
P.meet("made")
P.meet("sent")
for _ = 1, 30 do
	task.wait()
end
print("chatted " .. Heard())
P.meet("done")
--- client
local Player = P.player()
local Heard = Listen(Player)
P.meet("made")
local Channel = TextChatService:WaitForChild("ChattedChannel", 10)
print("send " .. P.try(function()
	local Message = Channel:SendAsync("hello there")
	return typeof(Message), Message.Text
end))
for _ = 1, 30 do
	task.wait()
end
P.meet("sent")
print("chatted " .. Heard())
P.meet("done")
