-- Tool and BackpackItem as Roblox's reference states them (expected/docs_tool.txt names the pages): Grip holding
-- GripPos (the rotation columns: docs_tool_conflict.luau),
-- Activate and Deactivate doing nothing on a tool that is not equipped ("The tool must be equipped for this function to
-- work"), so Activated and Deactivated stay silent, ToolTip holding the page's example text, and the value types the
-- pages give (TextureId and TextureContent read back as set)
-- members: Tool:Activate, Tool:Deactivate
-- not counted (only type, existence, no-error or a read-back): Tool.Activated, Tool.Deactivated, Tool.ToolTip, Tool.CanBeDropped, Tool.Enabled, Tool.ManualActivationOnly, Tool.RequiresHandle, BackpackItem.TextureId, BackpackItem.TextureContent
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end

local Tool = Instance.new("Tool")
Tool.Parent = workspace
Tool.Grip = CFrame.new(1, 2, 3, 0, 0, 1, 0, 1, 0, -1, 0, 0)
-- "All of these properties are stored in a single CFrame in the Tool.Grip property"
Show("grip-from-pos", function()
	Tool.GripPos = Vector3.new(4, 5, 6)
	return P.nums(Tool.Grip:GetComponents())
end)
Show("grip-type", function()
	return typeof(Tool.Grip)
end)

local Activated, Deactivated = 0, 0
Tool.Activated:Connect(function()
	Activated += 1
end)
Tool.Deactivated:Connect(function()
	Deactivated += 1
end)
Show("activate-unequipped", function()
	Tool:Activate()
	Tool:Deactivate()
	task.wait()
	return P.nums(Activated, Deactivated)
end)

-- the page's example: tool.ToolTip = "Shovel - Use to dig"
Show("tool-tip", function()
	Tool.ToolTip = "Shovel - Use to dig"
	return Tool.ToolTip
end)
Show("tool-tip-type", function()
	return typeof(Tool.ToolTip)
end)
Show("can-be-dropped-type", function()
	return typeof(Tool.CanBeDropped)
end)
Show("enabled-type", function()
	return typeof(Tool.Enabled)
end)
Show("manual-activation-type", function()
	return typeof(Tool.ManualActivationOnly)
end)
Show("requires-handle-type", function()
	return typeof(Tool.RequiresHandle)
end)
-- "should be set to the content ID of an image"; TextureContent is a Content ("Only asset URIs are supported")
Show("texture-id", function()
	Tool.TextureId = "rbxassetid://1"
	return Tool.TextureId
end)
Show("texture-content", function()
	Tool.TextureContent = Content.fromUri("rbxassetid://1")
	return typeof(Tool.TextureContent) .. " " .. tostring(Tool.TextureContent.Uri)
end)
Tool:Destroy()
