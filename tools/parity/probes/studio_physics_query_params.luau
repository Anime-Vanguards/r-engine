-- parity: physics=on
-- OverlapParams.Tolerance out of range, a massless part's mass, and CanTouch beside Touched connections.
local function Try(Name, Work)
	local Good, Why = pcall(Work)
	if not Good then
		print(Name, "error:", Why)
	end
end
local function Wait(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += game:GetService("RunService").PostSimulation:Wait()
	end
	return Time
end
local function Block(Place, Size, Anchored)
	local Made = Instance.new("Part")
	Made.Size = Size
	Made.CustomPhysicalProperties = PhysicalProperties.new(1, 0.3, 0)
	Made.CFrame = if typeof(Place) == "CFrame" then Place else CFrame.new(Place)
	Made.Anchored = Anchored ~= false
	Made.Parent = workspace
	return Made
end
for _, Value in { -1, 0, 0.05, 0.0501, 0.051, 0.1, 5 } do
	Try(`OverlapParams.Tolerance = {Value}`, function()
		local Params = OverlapParams.new()
		Params.Tolerance = Value
		print(`OverlapParams.Tolerance = {Value} reads`, Params.Tolerance)
	end)
end
local Light, Heavy = Block(Vector3.new(0, 100, 0), Vector3.one * 2), Block(Vector3.new(0, 102, 0), Vector3.new(4, 2, 4))
Light.Massless = true
print("massless alone: Mass", Light.Mass, "GetMass", Light:GetMass(), "AssemblyMass", Light.AssemblyMass)
local Weld = Instance.new("WeldConstraint")
Weld.Part0, Weld.Part1 = Heavy, Light
Weld.Parent = Heavy
Heavy.Anchored, Light.Anchored = false, false
Wait(0.1)
print("massless and welded: Mass", Light.Mass, "GetMass", Light:GetMass(), "AssemblyMass", Light.AssemblyMass, "the other's Mass", Heavy.Mass)
local Still = Block(Vector3.new(40, 100, 0), Vector3.one * 2)
Still.CanTouch = false
local Connection = Still.Touched:Connect(function() end)
print("Touched connected with CanTouch false: Connected", Connection.Connected)
local Other = Block(Vector3.new(60, 100, 0), Vector3.one * 2)
Connection = Other.Touched:Connect(function() end)
print("a connection: Connected", Connection.Connected, "TouchTransmitter", Other:FindFirstChildOfClass("TouchTransmitter") ~= nil)
Other.CanTouch = false
Wait(0.1)
print("CanTouch turned off: Connected", Connection.Connected, "TouchTransmitter", Other:FindFirstChildOfClass("TouchTransmitter") ~= nil)
Other.CanTouch = true
Wait(0.1)
print("and on again: Connected", Connection.Connected, "TouchTransmitter", Other:FindFirstChildOfClass("TouchTransmitter") ~= nil)
print("done")
