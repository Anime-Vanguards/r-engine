-- What Roblox's reference states of the line LogService:Error logs, "at the MessageError level", for an Error a script catches
-- (expected/docs_log_service_error_conflict.txt names the page), kept apart from docs_log_service.luau: a Studio 0.751 play
-- test's client and server log nothing for a caught Error (logservice_methods.luau `thrown 0`), and r-engine follows them
-- members: LogService:Error
local LogService = game:GetService("LogService")
P.sync()
local Seen = {}
local Connection = LogService.MessageOut:Connect(function(Message, MessageType)
	table.insert(Seen, { Message = Message, Type = MessageType })
end)
pcall(function()
	LogService:Error("Failed: {reason}", { reason = "timeout" })
end)
task.wait()
task.wait()
Connection:Disconnect()
local Found = "none"
for _, Entry in Seen do
	if string.find(Entry.Message, "Failed: timeout", 1, true) then
		Found = string.format("%q %s", Entry.Message, Entry.Type.Name)
	end
end
print("error-message " .. Found)
