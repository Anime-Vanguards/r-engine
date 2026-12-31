-- parity: loopback player-scripts
-- Player.Chatted under legacy chat (the parity places' TextChatService.ChatVersion, LegacyChatService), as a server and its client
-- record it (expected/loopback/player_chatted_legacy.txt names the recording): the client sends a message the way the legacy chat
-- bar does, through ReplicatedStorage.DefaultChatSystemChatEvents.SayMessageRequest (made by Roblox's legacy chat scripts, where they
-- run), and each side says what Chatted gave it ("This event fires when a Player types a message and presses Enter in Roblox's
-- provided chat bar. This is done using some Luau bindings by the default chat script")
-- Takes without Roblox's legacy chat scripts running (no DefaultChatSystemChatEvents) don't stand: they print "no chat events".
-- members: Player.Chatted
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
P.meet("ready")
P.meet("sent")
for _ = 1, 60 do
	task.wait()
end
print("chatted " .. Heard())
P.meet("done")
--- client
local Player = P.player()
local Heard = Listen(Player)
local Events = game:GetService("ReplicatedStorage"):WaitForChild("DefaultChatSystemChatEvents", 10)
P.meet("ready")
if Events then
	print("send " .. P.try(function()
		Events:WaitForChild("SayMessageRequest", 10):FireServer("hello there", "All")
		return "sent"
	end))
else
	print("no chat events")
end
for _ = 1, 60 do
	task.wait()
end
P.meet("sent")
print("chatted " .. Heard())
P.meet("done")
