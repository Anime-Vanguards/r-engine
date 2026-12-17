-- parity: identity=4 context=edit
-- A plugin's view of the settings globals and of Selection.SelectionChanged, as Roblox's reference states them
-- (expected/docs_edit_globals.txt names the pages).
-- members: settings, UserSettings, PluginManager, Selection.SelectionChanged
-- settings: "Returns the GlobalSettings object", "The GlobalSettings singleton used to access Roblox Studio's settings objects."
print("settings", settings().ClassName, settings() == settings(), settings().Studio.ClassName)
-- UserSettings: "The UserSettings singleton instance.", "used to read information from the current user's game menu settings"
print("UserSettings", UserSettings().ClassName, UserSettings() == UserSettings(), UserSettings():GetService("UserGameSettings").ClassName)
-- PluginManager: "The PluginManager singleton instance."; "you need to create a Plugin object from Studio's Command Bar"
print("PluginManager", PluginManager().ClassName, PluginManager() == PluginManager(), PluginManager():CreatePlugin().ClassName)

local Selection = game:GetService("Selection")
local A, B = Instance.new("Folder"), Instance.new("Folder")
A.Parent, B.Parent = workspace, workspace
Selection:Set({})
task.wait()
local Fired, Held = 0, nil
local Connection = Selection.SelectionChanged:Connect(function()
	Fired += 1
	Held = #Selection:Get()
end)
local function Step(Label, Method, ...)
	Fired, Held = 0, nil
	Selection[Method](Selection, ...)
	task.wait()
	print(Label, if Fired > 0 then "fired" else "not fired", Held)
end
-- Set: "will cause the Selection.SelectionChanged event to fire, unless the new selection set is identical to the previous selection"
Step("set", "Set", { A })
Step("set the same", "Set", { A })
-- Add: "fires the Selection.SelectionChanged event if any new Instances are added to the selection"
Step("add", "Add", { A, B })
Step("add again", "Add", { B })
-- Remove: "fires the Selection.SelectionChanged event if any Instances are removed from the selection"
Step("remove", "Remove", { A })
Step("remove again", "Remove", { A })
Connection:Disconnect()
Selection:Set({})
A:Destroy()
B:Destroy()
