-- LogService.MessageOut's context for a message logged without one, as Roblox's reference states it
-- (expected/docs_log_service_conflict.txt names the page): the structured pairs "when the message was emitted via a method that
-- accepts a context table; otherwise it is nil". Kept apart because an older measurement kept by r-engine's tests gives an empty
-- table, until Studio is recorded
-- members: LogService.MessageOut
local LogService = game:GetService("LogService")
P.sync()

local Seen = {}
local Connection = LogService.MessageOut:Connect(function(Message, MessageType, Context)
	table.insert(Seen, { Message = Message, Type = MessageType, Context = Context })
end)
local function Last(Marker)
	task.wait()
	for Index = #Seen, 1, -1 do
		if string.find(Seen[Index].Message, Marker, 1, true) then
			local Entry = Seen[Index]
			return string.format("%q %s", Entry.Message, Entry.Type.Name), Entry.Context
		end
	end
	return "none", nil
end

-- MessageOut's context "is nil" for a message logged without one
warn("DocsPlainWarning")
local Text, Context = Last("DocsPlainWarning")
print("warn-global " .. Text .. " context-nil " .. tostring(Context == nil))
Connection:Disconnect()
