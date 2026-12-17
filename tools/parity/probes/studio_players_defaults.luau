-- Defaults of the players lane's classes that the reference does not state: StarterPlayer's camera zoom limits, booleans
-- and movement modes, CharacterJumpPower written outside its stated 0..1000 range, a new Tool's flags, ToolTip, TextureId
-- and Grip, a new ProximityPrompt's hold, distance, offset, style and flags, ProximityPromptService's Enabled and
-- MaxPromptsVisible, a new ClickDetector's MaxActivationDistance and CursorIcon, a new Dialog's GoodbyeChoiceActive and a
-- new DialogChoice's texts (no expected file: Studio records it)
-- members: StarterPlayer.CameraMaxZoomDistance, StarterPlayer.CameraMinZoomDistance, StarterPlayer.AutoJumpEnabled
-- members: StarterPlayer.CharacterBreakJointsOnDeath, StarterPlayer.ClassicDeath, StarterPlayer.EnableMouseLockOption
-- members: StarterPlayer.UserEmotesEnabled, StarterPlayer.LuaCharacterController, StarterPlayer.DevComputerCameraMovementMode
-- members: StarterPlayer.DevComputerMovementMode, StarterPlayer.DevTouchCameraMovementMode, StarterPlayer.DevTouchMovementMode
-- members: StarterPlayer.CharacterJumpPower
-- members: Tool.CanBeDropped, Tool.Enabled, Tool.ManualActivationOnly, Tool.RequiresHandle, Tool.ToolTip, Tool.Grip
-- members: BackpackItem.TextureId
-- members: ProximityPrompt.HoldDuration, ProximityPrompt.MaxActivationDistance, ProximityPrompt.Enabled
-- members: ProximityPrompt.Exclusivity, ProximityPrompt.Style, ProximityPrompt.RequiresLineOfSight
-- members: ProximityPrompt.ClickablePrompt, ProximityPrompt.AutoLocalize, ProximityPrompt.UIOffset
-- members: ProximityPromptService.Enabled, ProximityPromptService.MaxPromptsVisible
-- members: ClickDetector.MaxActivationDistance, ClickDetector.CursorIcon
-- members: Dialog.GoodbyeChoiceActive, DialogChoice.GoodbyeChoiceActive, DialogChoice.GoodbyeDialog
-- members: DialogChoice.ResponseDialog, DialogChoice.UserDialog
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local StarterPlayer = game:GetService("StarterPlayer")
Show("starter-zoom", function()
	return P.nums(StarterPlayer.CameraMinZoomDistance, StarterPlayer.CameraMaxZoomDistance)
end)
for _, Name in { "AutoJumpEnabled", "CharacterBreakJointsOnDeath", "ClassicDeath", "EnableMouseLockOption", "UserEmotesEnabled" } do
	Show("starter-" .. Name, function()
		return tostring((StarterPlayer :: any)[Name])
	end)
end
for _, Name in { "LuaCharacterController", "DevComputerCameraMovementMode", "DevComputerMovementMode", "DevTouchCameraMovementMode", "DevTouchMovementMode" } do
	Show("starter-" .. Name, function()
		return (StarterPlayer :: any)[Name].Name
	end)
end
for _, Value in { 2000, -5, 0 / 0 } do
	Show("starter-jump-power " .. P.num(Value), function()
		local Ok, Message = pcall(function()
			StarterPlayer.CharacterJumpPower = Value
		end)
		return (if Ok then "ok" else "error " .. P.err(Message)) .. " -> " .. P.num(StarterPlayer.CharacterJumpPower)
	end)
end
pcall(function()
	StarterPlayer.CharacterJumpPower = 50
end)

local Tool = Instance.new("Tool")
for _, Name in { "CanBeDropped", "Enabled", "ManualActivationOnly", "RequiresHandle" } do
	Show("tool-" .. Name, function()
		return tostring((Tool :: any)[Name])
	end)
end
Show("tool-tooltip", function()
	return "[" .. Tool.ToolTip .. "]"
end)
Show("tool-texture-id", function()
	return "[" .. Tool.TextureId .. "]"
end)
Show("tool-grip", function()
	return P.nums(Tool.Grip:GetComponents())
end)

local Prompt = Instance.new("ProximityPrompt")
Show("prompt-numbers", function()
	return P.nums(Prompt.HoldDuration, Prompt.MaxActivationDistance, Prompt.UIOffset.X, Prompt.UIOffset.Y)
end)
Show("prompt-enums", function()
	return Prompt.Exclusivity.Name .. " " .. Prompt.Style.Name
end)
for _, Name in { "Enabled", "RequiresLineOfSight", "ClickablePrompt", "AutoLocalize" } do
	Show("prompt-" .. Name, function()
		return tostring((Prompt :: any)[Name])
	end)
end
local Service = game:GetService("ProximityPromptService")
Show("service", function()
	return tostring(Service.Enabled) .. " " .. P.num(Service.MaxPromptsVisible)
end)

local Detector = Instance.new("ClickDetector")
Show("click-detector", function()
	return P.num(Detector.MaxActivationDistance) .. " [" .. Detector.CursorIcon .. "]"
end)
Show("dialog-goodbye-active", function()
	return tostring(Instance.new("Dialog").GoodbyeChoiceActive)
end)
local Choice = Instance.new("DialogChoice")
Show("choice", function()
	return tostring(Choice.GoodbyeChoiceActive) .. " [" .. Choice.GoodbyeDialog .. "] [" .. Choice.ResponseDialog .. "] [" .. Choice.UserDialog .. "]"
end)
