-- Script objects from a game script as Roblox's reference states them (expected/docs_base_script.txt names the pages):
-- Enabled and Disabled are opposites, RunContext reads back what is set, Script.Source "causes errors" when a Script or
-- LocalScript accesses it, LocalScript inherits from Script, and Script, LocalScript and ModuleScript are
-- LuaSourceContainers. The scripts are made but never parented where they would run.
-- members: BaseScript.Enabled, BaseScript.Disabled, Script.Source

local Script = Instance.new("Script")
-- Enabled is "the similar but opposite" Disabled
Script.Enabled = false
print("enabled-false " .. tostring(Script.Enabled) .. " disabled " .. tostring(Script.Disabled))
Script.Disabled = false
print("disabled-false " .. tostring(Script.Disabled) .. " enabled " .. tostring(Script.Enabled))
Script.Disabled = true
print("disabled-true " .. tostring(Script.Disabled) .. " enabled " .. tostring(Script.Enabled))
Script.Enabled = true
print("enabled-true " .. tostring(Script.Enabled) .. " disabled " .. tostring(Script.Disabled))
-- RunContext: "Determines the context under which the script runs" (read and write security None, no capability)
print("run-context " .. P.try(function()
	Script.RunContext = Enum.RunContext.Client
	return Script.RunContext.Name
end))
print("run-context-server " .. P.try(function()
	Script.RunContext = Enum.RunContext.Server
	return Script.RunContext.Name
end))

-- "Attempting to access this property in a Script or LocalScript causes errors"
print("source-read-ok " .. tostring((pcall(function()
	return Script.Source
end))))
print("source-write-ok " .. tostring((pcall(function()
	Script.Source = "print(1)"
end))))
local Local = Instance.new("LocalScript")
print("local-source-read-ok " .. tostring((pcall(function()
	return Local.Source
end))))

-- the class tree: LocalScript inherits Script; Script and ModuleScript are LuaSourceContainers
print("local-is-script " .. tostring(Local:IsA("Script")) .. " " .. tostring(Local:IsA("BaseScript")))
print("containers " .. tostring(Script:IsA("LuaSourceContainer")) .. " " .. tostring(Local:IsA("LuaSourceContainer")) .. " "
	.. tostring(Instance.new("ModuleScript"):IsA("LuaSourceContainer")) .. " " .. tostring(Instance.new("ModuleScript"):IsA("BaseScript")))
-- not counted (only type, existence, no-error or a read-back): BaseScript.RunContext
