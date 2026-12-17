-- ProximityPrompt and ProximityPromptService as Roblox's reference states them (expected/docs_proximity_prompt.txt
-- names the pages): the defaults in the page's table (ObjectText empty, ActionText "Interact", KeyboardKeyCode E,
-- GamepadKeyCode ButtonX), MaxIndicatorDistance defaulting to 0, the service's MaxIndicatorsVisible defaulting to 16 and
-- clamped to [0, 64], RootLocalizationTable referencing a LocalizationTable anywhere, and the enum and value types the
-- pages give
-- members: ProximityPrompt.ObjectText, ProximityPrompt.ActionText, ProximityPrompt.KeyboardKeyCode
-- members: ProximityPrompt.GamepadKeyCode, ProximityPrompt.MaxIndicatorDistance
-- members: ProximityPromptService.MaxIndicatorsVisible
-- not counted (only type, existence, no-error or a read-back): ProximityPrompt.RootLocalizationTable, ProximityPrompt.Exclusivity, ProximityPrompt.Style, ProximityPrompt.UIOffset, ProximityPrompt.HoldDuration, ProximityPrompt.MaxActivationDistance, ProximityPrompt.AutoLocalize, ProximityPrompt.ClickablePrompt, ProximityPrompt.Enabled, ProximityPrompt.RequiresLineOfSight, ProximityPromptService.Enabled, ProximityPromptService.MaxPromptsVisible
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end

local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
local Prompt = Instance.new("ProximityPrompt")
Prompt.Parent = Part

-- the page's table of defaults: ObjectText (blank), ActionText "Interact", KeyboardKeyCode E, GamepadKeyCode ButtonX
Show("object-text-default", function()
	return "[" .. Prompt.ObjectText .. "]"
end)
Show("action-text-default", function()
	return Prompt.ActionText
end)
Show("keyboard-key-default", function()
	return Prompt.KeyboardKeyCode.Name
end)
Show("gamepad-key-default", function()
	return Prompt.GamepadKeyCode.Name
end)
-- "The default is 0, which disables the indicator"
Show("max-indicator-distance-default", function()
	return P.num(Prompt.MaxIndicatorDistance)
end)
-- "Developers can set this to reference a LocalizationTable anywhere in the DataModel"
Show("root-localization-table", function()
	local Table = Instance.new("LocalizationTable")
	Table.Parent = Part
	Prompt.RootLocalizationTable = Table
	return tostring(Prompt.RootLocalizationTable == Table)
end)

-- the types the page gives
Show("exclusivity-enum", function()
	return tostring(Prompt.Exclusivity.EnumType == Enum.ProximityPromptExclusivity)
end)
Show("style-enum", function()
	return tostring(Prompt.Style.EnumType == Enum.ProximityPromptStyle)
end)
Show("ui-offset-type", function()
	return typeof(Prompt.UIOffset)
end)
Show("hold-duration-type", function()
	return typeof(Prompt.HoldDuration)
end)
Show("max-activation-distance-type", function()
	return typeof(Prompt.MaxActivationDistance)
end)
Show("bool-types", function()
	return typeof(Prompt.AutoLocalize) .. " " .. typeof(Prompt.ClickablePrompt) .. " " .. typeof(Prompt.Enabled) .. " " .. typeof(Prompt.RequiresLineOfSight)
end)

local Service = game:GetService("ProximityPromptService")
-- "This property defaults to 16 and is clamped to the range [0, 64]"
Show("max-indicators-default", function()
	return P.num(Service.MaxIndicatorsVisible)
end)
Show("max-indicators-above", function()
	Service.MaxIndicatorsVisible = 100
	return P.num(Service.MaxIndicatorsVisible)
end)
Show("max-indicators-below", function()
	Service.MaxIndicatorsVisible = -5
	return P.num(Service.MaxIndicatorsVisible)
end)
Show("max-indicators-inside", function()
	Service.MaxIndicatorsVisible = 64
	local High = Service.MaxIndicatorsVisible
	Service.MaxIndicatorsVisible = 0
	return P.nums(High, Service.MaxIndicatorsVisible)
end)
pcall(function()
	Service.MaxIndicatorsVisible = 16
end)
Show("service-types", function()
	return typeof(Service.Enabled) .. " " .. typeof(Service.MaxPromptsVisible)
end)
Part:Destroy()
