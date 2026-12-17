-- parity: identity=4
-- The globals scripts share or have of their own as Roblox's reference states them (expected/docs_script_globals.txt names the
-- pages): _G and shared "a table that is shared between all scripts of the same context level", script "a reference to the script
-- object that is executing the code", print "any number of arguments, and prints their values to the output", and Enum holding
-- every enum. The second script is a LocalScript the probe writes (identity 4 writes Source), and it reads what a third one
-- wrote.
-- members: _G, shared, script, print, Enum
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Home = game:GetService("Players").LocalPlayer:WaitForChild("PlayerScripts")
local LogService = game:GetService("LogService")
local Seen = {}
LogService.MessageOut:Connect(function(Message, Type)
	if string.find(Message, "docs-print", 1, true) and Type == Enum.MessageType.MessageOutput then
		table.insert(Seen, Message)
	end
end)
local Answer = Instance.new("Folder")
Answer.Name = "DocsAnswer"
Answer.Parent = Home
local function Run(Name, Source)
	local Script = Instance.new("LocalScript")
	Script.Name = Name
	Script.Source = Source
	Script.Parent = Home
	task.wait(0.2)
	return Script
end
Run("DocsWriter", [[
_G.DocsValue = "from _G"
shared.DocsValue = "from shared"
]])
local Reader = Run("DocsReader", [[
local Answer = script.Parent.DocsAnswer
Answer:SetAttribute("G", _G.DocsValue)
Answer:SetAttribute("Shared", shared.DocsValue)
Answer:SetAttribute("Script", script.Name .. " " .. script.ClassName)
print("docs-print", 1, true, nil, setmetatable({}, { __tostring = function() return "a table" end }))
]])
Show("_G", function()
	return Answer:GetAttribute("G")
end)
Show("shared", function()
	return Answer:GetAttribute("Shared")
end)
Show("script", function()
	return Answer:GetAttribute("Script")
end)
Show("print", function()
	return `[{Seen[1]}]`
end)
Show("enum", function()
	local All = Enum:GetEnums()
	return `its enums hold Material {table.find(All, Enum.Material) ~= nil} and {Enum.Material.Wood}`
end)
