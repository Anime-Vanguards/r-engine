-- ClickDetector as Roblox's reference states it (expected/docs_click_detector.txt names the page): CursorIcon taking an
-- asset ID, CursorIconContent a Content holding an asset URI, MaxActivationDistance a number of studs (the page's
-- example sets 5)
-- not counted (only type, existence, no-error or a read-back): ClickDetector.CursorIcon, ClickDetector.CursorIconContent, ClickDetector.MaxActivationDistance
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end

local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
local Detector = Instance.new("ClickDetector")
Detector.Parent = Part

-- "set this property to the asset ID of the image you'd like to use"
Show("cursor-icon", function()
	Detector.CursorIcon = "rbxassetid://1"
	return Detector.CursorIcon
end)
-- "Only asset URIs are supported for this property"
Show("cursor-icon-content", function()
	Detector.CursorIconContent = Content.fromUri("rbxassetid://1")
	return typeof(Detector.CursorIconContent) .. " " .. tostring(Detector.CursorIconContent.Uri)
end)
-- "a ClickDetector or DragDetector with a max activation distance of 5"
Show("max-activation-distance", function()
	Detector.MaxActivationDistance = 5
	return typeof(Detector.MaxActivationDistance) .. " " .. P.num(Detector.MaxActivationDistance)
end)
Part:Destroy()
