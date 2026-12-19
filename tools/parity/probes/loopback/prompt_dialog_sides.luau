-- parity: loopback
-- ProximityPrompt.RootLocalizationTable and Dialog.DialogChoiceSelected as a server and its client record them
-- (expected/loopback/prompt_dialog_sides.txt names the recording): the table's default, a LocalizationTable outside
-- LocalizationService ("It is not required to be a child of LocalizationService"), an instance that is not one, and what the
-- client reads of a prompt the server set; DialogChoiceSelected connected on each side and firing on neither while no player
-- chooses ("This event is client-side only and will not fire on the server")
-- members: ProximityPrompt.RootLocalizationTable, Dialog.DialogChoiceSelected
local Storage = game:GetService("ReplicatedStorage")
local function Tables(Prompt)
	print("root table default " .. P.try(function()
		return Prompt.RootLocalizationTable
	end))
	local Table = Instance.new("LocalizationTable")
	Table.Name = "PromptTable"
	print("root table in workspace " .. P.try(function()
		Table.Parent = workspace
		Prompt.RootLocalizationTable = Table
		return Prompt.RootLocalizationTable == Table
	end))
	print("root table folder " .. P.try(function()
		Prompt.RootLocalizationTable = Instance.new("Folder") :: any
		return Prompt.RootLocalizationTable == Table
	end))
	print("root table nil " .. P.try(function()
		Prompt.RootLocalizationTable = nil
		return Prompt.RootLocalizationTable
	end))
	Table:Destroy()
end
local function Choices(Dialog)
	local Count = 0
	print("choice selected connect " .. P.try(function()
		Dialog.DialogChoiceSelected:Connect(function()
			Count += 1
		end)
		return "done"
	end))
	return function()
		return Count
	end
end
--- server
P.player()
Tables(Instance.new("ProximityPrompt"))
local Part = Instance.new("Part")
Part.Anchored = true
local Prompt = Instance.new("ProximityPrompt")
Prompt.Parent = Part
local Table = Instance.new("LocalizationTable")
Table.Name = "SharedTable"
Table.Parent = Storage
Prompt.RootLocalizationTable = Table
local Dialog = Instance.new("Dialog")
Instance.new("DialogChoice").Parent = Dialog
Dialog.Parent = Part
Part.Name = "SharedPromptPart"
Part.Parent = workspace
local Heard = Choices(Dialog)
P.meet("shared")
P.meet("done")
print("choice selected count " .. Heard())
--- client
P.player()
Tables(Instance.new("ProximityPrompt"))
P.meet("shared")
local Part = workspace:WaitForChild("SharedPromptPart", 10)
local Prompt = Part:WaitForChild("ProximityPrompt", 10)
print("shared root table " .. P.try(function()
	return Prompt.RootLocalizationTable == Storage:WaitForChild("SharedTable", 10)
end))
local Heard = Choices(Part:WaitForChild("Dialog", 10))
for _ = 1, 30 do
	task.wait()
end
print("choice selected count " .. Heard())
P.meet("done")
