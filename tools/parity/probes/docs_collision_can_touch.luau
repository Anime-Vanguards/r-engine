-- parity: physics=on
-- BasePart.CanTouch and touch connections: connecting Touched or TouchEnded on a part with CanTouch false (the page says it
-- throws, Studio connects), connecting on a part with CanTouch true makes its TouchTransmitter "TouchInterest", and turning
-- CanTouch off afterwards removes it (and, the page says, disconnects the connection; Studio keeps it connected).
local function Status(Function)
	return if pcall(Function) then "ok" else "error"
end
local Off = Instance.new("Part")
Off.Anchored = true
Off.CanTouch = false
Off.Parent = workspace
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanTouch: "If false, touch events cannot be set up for the part and attempting to do so will throw an error"
print("connect Touched with CanTouch false: " .. Status(function()
	return Off.Touched:Connect(function() end)
end))
print("connect TouchEnded with CanTouch false: " .. Status(function()
	return Off.TouchEnded:Connect(function() end)
end))

local On = Instance.new("Part")
On.Anchored = true
On.CanTouch = true
On.Parent = workspace
-- docs: https://create.roblox.com/docs/reference/engine/classes/TouchTransmitter: "The TouchTransmitter object named 'TouchInterest' is created and parented to a BasePart when the BasePart.Touched or BasePart.TouchEnded events are listened (connected) to"
print("TouchInterest before connecting: " .. tostring(On:FindFirstChild("TouchInterest") ~= nil))
local Connection = On.Touched:Connect(function() end)
local Interest = On:FindFirstChild("TouchInterest")
print("TouchInterest after connecting: " .. (if Interest then Interest.ClassName else "none"))
On.CanTouch = false
task.wait()
-- docs: https://create.roblox.com/docs/reference/engine/classes/BasePart#CanTouch: "if the property is set to false after a touch event is connected, the event will be disconnected and the TouchTransmitter removed"
print("connection connected after CanTouch false: " .. tostring(Connection.Connected))
print("TouchTransmitter after CanTouch false: " .. tostring(On:FindFirstChildOfClass("TouchTransmitter") ~= nil))
Connection:Disconnect()
Off:Destroy()
On:Destroy()
