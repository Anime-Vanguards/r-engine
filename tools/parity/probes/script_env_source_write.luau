-- parity: identity=4
-- A module whose source did not compile, required again after a Source write that fixes it (script_env's other cases run at a
-- game script's identity): what the require answers and what it logs. Writing Source needs identity 4.
local ReplicatedStorage = game:GetService("ReplicatedStorage")
local LogService = game:GetService("LogService")
local ScriptContext = game:GetService("ScriptContext")
local Folder = Instance.new("Folder")
Folder.Name = "ParityEnv"
Folder.Parent = ReplicatedStorage
local function Clean(Text)
	return (string.gsub(tostring(Text), "0x%x+", "ADDR"))
end
local function Make(Name, Source, Parent, Class)
	local Script = Instance.new(Class or "ModuleScript")
	Script.Name = Name
	Script.Source = Source
	Script.Parent = Parent or Folder
	return Script
end
local function Try(Function, ...)
	local Results = table.pack(pcall(Function, ...))
	for Index = 2, Results.n do
		Results[Index] = Clean(Results[Index])
	end
	return (if Results[1] then "ok " else "error ") .. table.concat(Results, " ", 2, Results.n)
end

-- (as script_env has it)
local Log = {}
local Listener = LogService.MessageOut:Connect(function(Message, Kind)
	if string.find(Message, "ParityEnv") or string.find(Message, "Requested") then
		table.insert(Log, Kind.Name .. ":" .. string.gsub(Message, "\n", " / "))
	end
end)
local Errors = {}
local ErrorListener = ScriptContext.Error:Connect(function(Message, Trace, Script)
	table.insert(Errors, tostring(Message) .. " [" .. string.gsub(tostring(Trace), "\n", " / ") .. "] " .. (if Script then Script:GetFullName() else "nil"))
end)
local function Flush(Label)
	task.wait()
	task.wait()
	print(Label .. " log " .. table.concat(Log, " | "))
	print(Label .. " errors " .. table.concat(Errors, " | "))
	table.clear(Log)
	table.clear(Errors)
end
local Bad = Make("BadSyntax", "local x = 1\nlocal = 2 -- env-bad")
print("syntax " .. Try(require, Bad))
Flush("syntax")
print("syntax again " .. Try(require, Bad))
Bad.Source = "return 'fixed' -- env-fixed"
print("syntax fixed " .. Try(require, Bad))
Flush("syntax again")
ErrorListener:Disconnect()
Listener:Disconnect()
Folder:Destroy()
