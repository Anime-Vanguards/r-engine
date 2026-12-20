-- A StyleRule's values of the datatypes no GuiObject property has (Ray, Region3, the int16 vectors, PhysicalProperties, Faces, Axes,
-- buffer, TweenInfo): what GetProperty gives back, and what the engine warns where a rule holds one for a property of another type.
-- Then a StyleQuery that leaves the DataModel: IsActive while it is out, with its conditions changed there, and back in.
local LogService = game:GetService("LogService")
local RunService = game:GetService("RunService")
local Container = if RunService:IsServer() then game:GetService("StarterGui") else game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
local Warned = {}
local Listener = LogService.MessageOut:Connect(function(Message, Kind)
	if Kind == Enum.MessageType.MessageWarning and string.find(Message, "TypesRule", 1, true) then
		table.insert(Warned, (string.split(Message, "\n")[1]))
	end
end)
local function Settle()
	for _ = 1, 4 do
		RunService.Heartbeat:Wait()
	end
end
local function Show(Value)
	if type(Value) == "buffer" then
		return "'" .. buffer.tostring(Value) .. "'"
	end
	return tostring(Value)
end
local Values = {
	{ "Ray", Ray.new(Vector3.new(1, 2, 3), Vector3.new(0, 1, 0)) },
	{ "Region3", Region3.new(Vector3.new(1, 2, 3), Vector3.new(5, 8, 13)) },
	{ "Region3int16", Region3int16.new(Vector3int16.new(1, -2, 3), Vector3int16.new(4, 5, 6)) },
	{ "Vector2int16", Vector2int16.new(1, -2) },
	{ "Vector3int16", Vector3int16.new(1, -2, 3) },
	{ "PhysicalProperties", PhysicalProperties.new(2, 0.25, 0.5, 3, 4) },
	{ "Faces", Faces.new(Enum.NormalId.Right, Enum.NormalId.Front) },
	{ "Axes", Axes.new(Enum.Axis.Z) },
	{ "buffer", buffer.fromstring("abc") },
	{ "TweenInfo", TweenInfo.new(1.5, Enum.EasingStyle.Bounce, Enum.EasingDirection.InOut, 3, true, 0.25) },
}
local Gui = Instance.new("ScreenGui")
Gui.Name = "TypesGui"
local Sheet = Instance.new("StyleSheet")
Sheet.Parent = Gui
local Link = Instance.new("StyleLink")
Link.StyleSheet = Sheet
Link.Parent = Gui
local Rule = Instance.new("StyleRule")
Rule.Name = "TypesRule"
Rule.Selector = "TextLabel"
Rule.Parent = Sheet
local Label = Instance.new("TextLabel")
Label.Parent = Gui
Gui.Parent = Container
Settle()
for _, Case in Values do
	for _, Name in { "Size", "Rotation", "Visible", "Text", "BackgroundColor3", "TextXAlignment" } do
		Rule:SetProperties({ [Name] = Case[2] })
		table.clear(Warned)
		Settle()
		table.sort(Warned)
		print(Case[1], Name, Show(Rule:GetProperty(Name)), "|", #Warned, table.concat(Warned, " / "))
	end
end
Rule:SetProperties({})
Listener:Disconnect()

-- the query: its gui out of the DataModel, the query itself out, and what changes while it is out
local Holder = Instance.new("Frame")
Holder.Size = UDim2.fromOffset(100, 100)
Holder.Parent = Gui
local function Query(Name, Smallest)
	local Made = Instance.new("StyleQuery")
	Made.Name = Name
	if Smallest then
		Made:SetCondition("MinSize", Vector2.new(Smallest, Smallest))
	end
	Made.Parent = Holder
	return Made
end
local Open, Fits, Large = Query("Open"), Query("Fits", 50), Query("Large", 500)
local Fired = {}
for _, Made in { Open, Fits, Large } do
	Made:GetPropertyChangedSignal("IsActive"):Connect(function()
		table.insert(Fired, Made.Name .. "=" .. tostring(Made.IsActive))
	end)
end
local function State(Label)
	Settle()
	print(Label, Open.IsActive, Fits.IsActive, Large.IsActive, "| changed", table.concat(Fired, ","))
	table.clear(Fired)
end
State("query in")
Gui.Parent = nil
State("query gui out")
Fits:SetCondition("MinSize", Vector2.new(400, 400))
Large:SetCondition("MinSize", Vector2.new(10, 10))
State("query conditions changed out")
Holder.Parent = nil
State("query frame out of its gui")
Holder.Parent = Gui
State("query frame back in its gui")
Gui.Parent = Container
State("query gui back")
Holder.Parent = nil
State("query frame out")
Holder.Parent = Gui
State("query frame back")
Open.Parent = nil
State("query itself out")
Open.Parent = Holder
State("query itself back")
local Sheeted = Instance.new("Folder")
Sheeted.Parent = Gui
Open.Parent = Sheeted
State("query in a Folder")
Gui:Destroy()
State("query gui destroyed")
