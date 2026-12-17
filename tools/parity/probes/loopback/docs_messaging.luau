-- parity: loopback
-- MessagingService as the reference states it: each callback subscribed to a topic gets a table of the message's Data and the Unix
-- time it was Sent, another topic's none, and none once disconnected; a topic is 1 to 80 characters and a message at most 1 kB.
-- members: MessagingService:SubscribeAsync, MessagingService:PublishAsync
--- server
local Messaging = game:GetService("MessagingService")
local Got = {}
local function Subscribe(Topic, Name)
	return Messaging:SubscribeAsync(Topic, function(Message)
		table.insert(Got, { Name, Message })
	end)
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/MessagingService#SubscribeAsync: "It can be called multiple times for the same topic."
local First = Subscribe("docs_topic", "first")
Subscribe("docs_topic", "second")
Subscribe("docs_other", "other")
-- (the callbacks that ran: waited for, then a second more for any other)
local function Wait(Count)
	local Deadline = os.clock() + 20
	while #Got < Count and os.clock() < Deadline do
		task.wait()
	end
	task.wait(1)
	local Names = {}
	for _, Entry in Got do
		table.insert(Names, Entry[1])
	end
	table.sort(Names)
	return table.concat(Names, " ")
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/MessagingService#PublishAsync: "sends the provided message to all subscribers to the topic, triggering their registered callbacks to be invoked"
local Sent = DateTime.now().UnixTimestamp
Messaging:PublishAsync("docs_topic", { Word = "hello", Count = 3 })
print("callbacks that ran: " .. Wait(2))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MessagingService#SubscribeAsync: "Developer supplied payload", "Unix time in seconds at which the message was sent"
local Message = Got[1][2]
print("Data: " .. Message.Data.Word .. " " .. P.num(Message.Data.Count))
print("Sent in seconds, within ten minutes of now: " .. tostring(math.abs(Message.Sent - Sent) < 600))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MessagingService#SubscribeAsync: "To unsubscribe, call `Datatype.RBXScriptConnection|Disconnect()` on the returned object. Once called, the callback should never be invoked."
First:Disconnect()
Got = {}
Messaging:PublishAsync("docs_topic", "again")
print("after the first disconnects: " .. Wait(1))
local function Try(Topic, Text)
	return if pcall(Messaging.PublishAsync, Messaging, Topic, Text) then "ok" else "error"
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/MessagingService: "strings (1–80 characters) that servers use to send and receive messages"
print("a topic of 0, 1, 80, 81 characters: " .. Try("", "x") .. " " .. Try("t", "x") .. " " .. Try(string.rep("t", 80), "x") .. " " .. Try(string.rep("t", 81), "x"))
-- docs: https://create.roblox.com/docs/reference/engine/classes/MessagingService: "Size of message", "1kB"
print("a message of 900 characters: " .. Try("docs_size", string.rep("m", 900)) .. ", 1,100: " .. Try("docs_size", string.rep("m", 1100)))
