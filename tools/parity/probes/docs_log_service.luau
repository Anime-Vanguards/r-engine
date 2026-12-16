-- LogService as Roblox's reference states it (expected/docs_log_service.txt names the page): the examples' rendered text for
-- Output, Info, Warn, Log and Error ({key} placeholders filled, {{ and }} as literal braces), each one's MessageType and
-- context on MessageOut, warn's nil context, Error's thrown table (message, template, context, stack, tostring), Log
-- throwing at MessageError, GetLogHistory's entries and the context it stores (an instance as its full path, a function as
-- "<function>", numeric keys as strings), ClearOutput emptying the history, the history's 512-entry cap, and GetLogger
-- (the same logger per name, Name and FullPath equal to it, errors for an empty name, a "." or a control character)
-- members: LogService:Output, LogService:Info, LogService:Warn, LogService:Error, LogService:Log, LogService.MessageOut
-- members: LogService:GetLogHistory, LogService:ClearOutput, LogService:GetLogger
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

-- "LogService:Info("User {name} has {count} items", {name = "Alice", count = 42}) -- Output: "User Alice has 42 items""
LogService:Info("User {name} has {count} items", { name = "Alice", count = 42 })
local Text, Context = Last("User Alice")
print("info " .. Text .. " context " .. tostring(Context and Context.name) .. " " .. P.num(Context and Context.count))
-- "{{ produces a literal { and }} produces a literal }": "Value = {result}: 42"
LogService:Info("Value = {{result}}: {val}", { val = 42 })
print("info-braces " .. (Last("Value =")))
LogService:Output("Player {name} joined", { name = "Alice" })
Text, Context = Last("joined")
print("output " .. Text .. " context " .. tostring(Context and Context.name))
LogService:Warn("Memory usage at {pct}%", { pct = 95 })
print("warn " .. (Last("Memory usage")))
LogService:Log(Enum.MessageType.MessageInfo, "Event {action}", { action = "click" })
Text, Context = Last("Event ")
print("log " .. Text .. " context " .. tostring(Context and Context.action))
-- MessageOut's context "is nil" for a message logged without one
warn("DocsPlainWarning")
Text, Context = Last("DocsPlainWarning")
print("warn-global " .. Text .. " context-nil " .. tostring(Context == nil))

-- Error "always throws": "ok is false", err.message == "Failed: timeout", err.context == {reason = "timeout"},
-- tostring(err) == "Failed: timeout"; "a table with message, template, context, and stack fields"
local Ok, Err = pcall(function()
	LogService:Error("Failed: {reason}", { reason = "timeout" })
end)
print("error-ok " .. tostring(Ok) .. " " .. type(Err))
if type(Err) == "table" then
	print("error-fields " .. tostring(Err.message) .. " / " .. tostring(Err.context and Err.context.reason) .. " / " .. tostring(Err)
		.. " / template " .. tostring(Err.template ~= nil) .. " stack " .. tostring(Err.stack ~= nil))
else
	print("error-fields none")
end
-- logged "at the MessageError level"
print("error-message " .. (Last("Failed: timeout")))
-- Log at MessageError "throws a structured error object (same behavior as Error())"
local LogOk, LogErr = pcall(function()
	LogService:Log(Enum.MessageType.MessageError, "Broken {part}", { part = "wheel" })
end)
print("log-error " .. tostring(LogOk) .. " " .. type(LogErr) .. " " .. tostring(type(LogErr) == "table" and LogErr.message))

-- GetLogHistory: message, messageType, timestamp, and context for structured entries; the stored context converts values
local Probe = Instance.new("Folder")
Probe.Name = "DocsLogFolder"
Probe.Parent = workspace
LogService:Info("Touched {part}", { part = Probe, call = print })
LogService:Info("Player {name}", { name = "Alice", 1, 2, 3 })
task.wait()
local function Find(Marker)
	local History = LogService:GetLogHistory()
	for Index = #History, 1, -1 do
		if string.find(History[Index].message, Marker, 1, true) then
			return History[Index]
		end
	end
	return nil
end
local Touched = Find("Touched ")
if Touched then
	print("history-entry " .. type(Touched.message) .. " " .. Touched.messageType.Name .. " " .. type(Touched.timestamp))
	-- "Instances are stored as their full path"; "Functions are stored as "<function>""
	print("history-context " .. tostring(Touched.context and Touched.context.part) .. " " .. tostring(Touched.context and Touched.context.call))
else
	print("history-entry none")
end
local Keys = Find("Player Alice")
-- "Numeric keys are converted to string keys (e.g., index 1 becomes key "1")"
if Keys and Keys.context then
	print("history-keys " .. tostring(Keys.context.name) .. " " .. P.nums(Keys.context["1"], Keys.context["2"], Keys.context["3"])
		.. " " .. tostring(Keys.context[1]))
else
	print("history-keys none")
end
-- "context ... absent otherwise"
local Plain = Find("DocsPlainWarning")
print("history-plain " .. tostring(Plain and Plain.messageType.Name) .. " context-nil " .. tostring(Plain ~= nil and Plain.context == nil))

-- ClearOutput: "GetLogHistory() will not return any entries from before the ClearOutput() call"
LogService:ClearOutput()
print("cleared " .. tostring(Find("Touched ") ~= nil) .. " " .. tostring(Find("DocsPlainWarning") ~= nil))
LogService:Output("DocsAfterClear")
task.wait()
print("after-clear " .. tostring(Find("DocsAfterClear") ~= nil))

-- "The history is capped at a maximum of 512 entries by default"
for Index = 1, 600 do
	LogService:Output("DocsFill " .. Index)
end
task.wait()
local History = LogService:GetLogHistory()
print("history-cap " .. #History)

-- GetLogger: "Calling this with the same name repeatedly returns the same logger instance"; "A Logger whose Name and
-- FullPath both equal name"; "raises an error if the name is empty, contains a ".", or contains control characters"
local Combat = LogService:GetLogger("Combat")
print("logger-same " .. tostring(LogService:GetLogger("Combat") == Combat))
print("logger-names " .. tostring(Combat.Name) .. " " .. tostring(Combat.FullPath))
print("logger-empty-ok " .. tostring((pcall(LogService.GetLogger, LogService, ""))))
print("logger-dot-ok " .. tostring((pcall(LogService.GetLogger, LogService, "a.b"))))
print("logger-control-ok " .. tostring((pcall(LogService.GetLogger, LogService, "bad\nname"))))
Connection:Disconnect()
