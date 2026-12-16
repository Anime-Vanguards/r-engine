-- ScriptContext from a game script as Roblox's reference states it (expected/docs_script_context.txt names the page):
-- EnableCoverage and GetCoverageStats are "not callable from game scripts", and Error fires for an error no code catches,
-- with a string message and a string stack trace
-- members: ScriptContext:EnableCoverage, ScriptContext:GetCoverageStats, ScriptContext.Error
local ScriptContext = game:GetService("ScriptContext")
P.sync()

-- "Requires PluginOrOpenCloud security; not callable from game scripts"
print("enable-coverage-ok " .. tostring((pcall(ScriptContext.EnableCoverage, ScriptContext, workspace))))
print("coverage-stats-ok " .. tostring((pcall(ScriptContext.GetCoverageStats, ScriptContext))))

-- "Fires when an unhandled error occurs while running a script ... passing the error message, a formatted stackTrace
-- string, and the script that was running"
local Reports = {}
local Connection = ScriptContext.Error:Connect(function(Message, StackTrace)
	if type(Message) == "string" and string.find(Message, "DocsUnhandled", 1, true) then
		table.insert(Reports, type(Message) .. " " .. type(StackTrace))
	end
end)
task.spawn(function()
	error("DocsUnhandled")
end)
task.wait()
task.wait()
-- a caught error is not reported
pcall(error, "DocsUnhandled caught")
task.wait()
Connection:Disconnect()
print("error-reports " .. #Reports .. " " .. tostring(Reports[1]))
