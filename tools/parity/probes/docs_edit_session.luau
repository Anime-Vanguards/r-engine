-- parity: identity=4 context=edit
-- What Roblox's reference states of an edit session, as a plugin's code gets it (expected/docs_edit_session.txt names the pages):
-- RunService:IsEdit while the simulation is stopped, and a ModuleScript's Source as "The code to be executed"
-- members: RunService:IsEdit, ModuleScript.Source
local RunService = game:GetService("RunService")
-- "returns whether the current environment is in 'edit' mode"
print("is-edit " .. tostring(RunService:IsEdit()))
-- "IsEdit() will return the inverse of RunService:IsRunning()"
print("is-running " .. tostring(RunService:IsRunning()))

-- "The code to be executed": what requiring the module runs
local function Run(Source)
	local Module = Instance.new("ModuleScript")
	Module.Source = Source
	return require(Module)
end
print("source-number " .. Run("return 6 * 7"))
print("source-table " .. Run("return { Name = 'written' }").Name)
local Module = Instance.new("ModuleScript")
Module.Source = "return 'first'"
Module.Source = "return 'second'"
print("source-last-written " .. require(Module))
print("source-clone " .. require(Module:Clone()))
print("source-error " .. tostring((pcall(Run, "return return"))))
