-- parity: loopback
-- Chat members as a server and its client record them (expected/loopback/chat_sides.txt names the
-- recording): Chat.BubbleChatEnabled's default on each side and what the client reads after a server's write ("toggling this
-- value in a server-side Script will have no effect"), and Chat:FilterStringAsync and FilterStringForBroadcast refusing arguments that are not players, on
-- each side (no call that reaches the filter: that is Roblox's web)
-- members: Chat.BubbleChatEnabled
-- members: Chat:FilterStringAsync, Chat:FilterStringForBroadcast
local Chat = game:GetService("Chat")
local function Refusals(Player)
	local Part = Instance.new("Part")
	print("filter no players " .. P.try(function()
		return Chat:FilterStringAsync("hello")
	end))
	print("filter no recipient " .. P.try(function()
		return Chat:FilterStringAsync("hello", Player)
	end))
	print("filter part sender " .. P.try(function()
		return Chat:FilterStringAsync("hello", Part, Player)
	end))
	print("filter string sender " .. P.try(function()
		return Chat:FilterStringAsync("hello", "Player1", Player)
	end))
	print("broadcast no sender " .. P.try(function()
		return Chat:FilterStringForBroadcast("hello")
	end))
	print("broadcast part sender " .. P.try(function()
		return Chat:FilterStringForBroadcast("hello", Part)
	end))
	print("broadcast table text " .. P.try(function()
		return Chat:FilterStringForBroadcast({}, Player)
	end))
	Part:Destroy()
end
--- server
local Player = P.player()
print("bubble default " .. tostring(Chat.BubbleChatEnabled))
Refusals(Player)
P.meet("ready")
print("bubble write " .. P.try(function()
	Chat.BubbleChatEnabled = true
	return Chat.BubbleChatEnabled
end))
P.meet("written")
P.meet("done")
--- client
local Player = P.player()
P.meet("ready")
print("bubble default " .. tostring(Chat.BubbleChatEnabled))
Refusals(Player)
P.meet("written")
for _ = 1, 30 do
	task.wait()
end
print("bubble after server write " .. tostring(Chat.BubbleChatEnabled))
P.meet("done")
