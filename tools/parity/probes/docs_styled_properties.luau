-- Instance.StyledPropertiesChanged as Roblox's reference states it (expected/docs_styled_properties.txt names the page): it "fires
-- whenever any style property is changed on the instance, including when a property is set to nil"
-- members: Instance.StyledPropertiesChanged
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Player = game:GetService("Players").LocalPlayer
local Gui = Instance.new("ScreenGui")
local Frame = Instance.new("Frame")
Frame.Parent = Gui
local Sheet = Instance.new("StyleSheet")
Sheet.Parent = game:GetService("ReplicatedStorage")
local Rule = Instance.new("StyleRule")
Rule.Selector = "Frame"
Rule.Parent = Sheet
local Link = Instance.new("StyleLink")
Link.StyleSheet = Sheet
Link.Parent = Gui
Gui.Parent = Player:WaitForChild("PlayerGui")
task.wait(0.2)
local Fired = 0
Frame.StyledPropertiesChanged:Connect(function()
	Fired += 1
end)
local function Since(Change)
	Fired = 0
	Change()
	task.wait(0.2)
	return Fired > 0
end
Show("set", function()
	return Since(function()
		Rule:SetProperty("BackgroundTransparency", 0.5)
	end)
end)
Show("changed", function()
	return Since(function()
		Rule:SetProperty("BackgroundTransparency", 0.25)
	end)
end)
Show("set-to-nil", function()
	return Since(function()
		Rule:SetProperty("BackgroundTransparency", nil)
	end)
end)
Show("nothing-changed", function()
	return Since(function() end)
end)
