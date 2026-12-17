-- Dialog and DialogChoice as Roblox's reference states them (expected/docs_dialog.txt names the pages): a new Dialog's
-- stated defaults (BehaviorType SinglePlayer, ConversationDistance 25, GoodbyeDialog and InitialPrompt empty, InUse false,
-- Purpose Help, Tone Neutral, TriggerDistance 0, TriggerOffset (0, 0, 0)), TriggerDistance clamped between 0 and 400,
-- GetCurrentPlayers empty when no player uses the dialog, and the value types the pages give
-- members: Dialog.BehaviorType, Dialog.ConversationDistance, Dialog.GoodbyeDialog, Dialog.InitialPrompt, Dialog.InUse
-- members: Dialog.Purpose, Dialog.Tone, Dialog.TriggerDistance, Dialog.TriggerOffset, Dialog:GetCurrentPlayers
-- not counted (only type, existence, no-error or a read-back): Dialog.GoodbyeChoiceActive, DialogChoice.GoodbyeChoiceActive, DialogChoice.GoodbyeDialog, DialogChoice.ResponseDialog, DialogChoice.UserDialog
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end

local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
local Dialog = Instance.new("Dialog")
Dialog.Parent = Part

-- "The default value for this property is SinglePlayer"
Show("behavior-type", function()
	return Dialog.BehaviorType.Name
end)
-- "Default is 25"
Show("conversation-distance", function()
	return P.num(Dialog.ConversationDistance)
end)
-- "Default is an empty string" (both)
Show("goodbye-dialog", function()
	return "[" .. Dialog.GoodbyeDialog .. "]"
end)
Show("initial-prompt", function()
	return "[" .. Dialog.InitialPrompt .. "]"
end)
-- "Default is false"
Show("in-use", function()
	return tostring(Dialog.InUse)
end)
-- "Default is Help" / "Default is Neutral"
Show("purpose", function()
	return Dialog.Purpose.Name
end)
Show("tone", function()
	return Dialog.Tone.Name
end)
-- "Default is 0"; "The value is clamped between 0 and 400"
Show("trigger-distance", function()
	return P.num(Dialog.TriggerDistance)
end)
Show("trigger-distance-above", function()
	Dialog.TriggerDistance = 500
	return P.num(Dialog.TriggerDistance)
end)
Show("trigger-distance-below", function()
	Dialog.TriggerDistance = -5
	return P.num(Dialog.TriggerDistance)
end)
Show("trigger-distance-inside", function()
	Dialog.TriggerDistance = 400
	local High = Dialog.TriggerDistance
	Dialog.TriggerDistance = 30
	return P.nums(High, Dialog.TriggerDistance)
end)
-- "Default is (0, 0, 0)"
Show("trigger-offset", function()
	local Offset = Dialog.TriggerOffset
	return typeof(Offset) .. " " .. P.nums(Offset.X, Offset.Y, Offset.Z)
end)
-- "If there are no players using the dialog then the returned list will be empty"
Show("current-players", function()
	return typeof(Dialog:GetCurrentPlayers()) .. " " .. P.num(#Dialog:GetCurrentPlayers())
end)
Show("goodbye-choice-active-type", function()
	return typeof(Dialog.GoodbyeChoiceActive)
end)

local Choice = Instance.new("DialogChoice")
Choice.Parent = Dialog
Show("choice-types", function()
	return typeof(Choice.GoodbyeChoiceActive) .. " " .. typeof(Choice.GoodbyeDialog) .. " " .. typeof(Choice.ResponseDialog) .. " " .. typeof(Choice.UserDialog)
end)
Show("choice-text", function()
	Choice.UserDialog = "Hello"
	Choice.ResponseDialog = "Hi there"
	Choice.GoodbyeDialog = "Bye"
	return Choice.UserDialog .. " / " .. Choice.ResponseDialog .. " / " .. Choice.GoodbyeDialog
end)
Part:Destroy()
