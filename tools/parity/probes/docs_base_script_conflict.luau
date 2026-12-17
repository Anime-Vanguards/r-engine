-- What Roblox's reference states of RunContext written (expected/docs_base_script_conflict.txt names the page), kept
-- apart from docs_base_script.luau: an older measurement found a game script lacks the capability to write it, so
-- r-engine stays as it is until Studio is recorded.
-- members: BaseScript.RunContext
local Script = Instance.new("Script")
-- RunContext: "Determines the context under which the script runs" (read and write security None, no capability)
print("run-context " .. P.try(function()
	Script.RunContext = Enum.RunContext.Client
	return Script.RunContext.Name
end))
print("run-context-server " .. P.try(function()
	Script.RunContext = Enum.RunContext.Server
	return Script.RunContext.Name
end))
