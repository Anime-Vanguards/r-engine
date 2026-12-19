-- parity: sources
-- What an Actor's script gets in its parallel phase from members the API reference marks Unsafe ("Cannot be called in parallel",
-- "Cannot be read or written in parallel") or Read Parallel ("Can be read but not written"), beside Safe ones, for a recording:
-- the error's text (which class it names for a method a superclass declares), whether it comes before the self and argument checks,
-- a call through the method's value, a property write and an event's Connect. The same calls in the serial phase for comparison.
-- members: Instance:Destroy, Instance:Clone, Instance:SetAttribute, Instance:GetAttributeChangedSignal, ServiceProvider:GetService
-- members: ServiceProvider:FindService, Instance:FindFirstChild, BasePart:GetMass, WorldRoot:Raycast
-- The worker is a clone of the place's template (P.script), a LocalScript in an Actor in the player's PlayerScripts, and logs
-- through a SharedTable.
local Home = game:GetService("Players").LocalPlayer:WaitForChild("PlayerScripts")
local Shared = SharedTable.new()
game:GetService("SharedTableRegistry"):SetSharedTable("ParityParallelUnsafe", Shared)
Shared.N = 0
Shared.Done = false
local Actor = Instance.new("Actor")
Actor.Name = "ParityParallelUnsafe"
local Worker = P.script("LocalScript", [==[
local Shared = game:GetService("SharedTableRegistry"):GetSharedTable("ParityParallelUnsafe")
local function Add(Text)
	local Index = SharedTable.increment(Shared, "N", 1) + 1
	Shared["L" .. Index] = Text
end
-- (an error's text without its position)
local function Plain(Message)
	return (string.gsub(tostring(Message), "^[^\n]-:%d+: ", ""))
end
local Assets = game:GetService("AssetService")
local function Fresh()
	local Made = Instance.new("Part")
	Made.Name = "Fresh"
	return Made
end
local Calls = {
	{ "Part:Destroy", function(P) P:Destroy() end },
	{ "Part.Destroy-value", function(P) local F = P.Destroy F(P) end },
	{ "Part:Clone", function(P) return P:Clone() end },
	{ "Part:SetAttribute", function(P) P:SetAttribute("A", 1) end },
	{ "Part:GetAttributeChangedSignal", function(P) return P:GetAttributeChangedSignal("A") end },
	{ "Part:FindFirstChild", function(P) return P:FindFirstChild("x") end },
	{ "Part:GetMass", function(P) return P:GetMass() end },
	{ "game:GetService", function() return game:GetService("Lighting") end },
	{ "game:FindService", function() return game:FindService("Lighting") end },
	{ "workspace:Raycast", function() return workspace:Raycast(Vector3.new(0, 1000, 0), Vector3.new(0, -1, 0)) end },
	{ "CreateEditableMeshAsync-self-nil", function() return Assets.CreateEditableMeshAsync(nil) end },
	{ "Part.Name-read", function(P) return P.Name end },
	{ "Part.Name-write", function(P) P.Name = "Written" end },
	{ "Part.Transparency-write", function(P) P.Transparency = 0.5 end },
	{ "Part.Changed-connect", function(P) P.Changed:Connect(function() end) end },
	{ "Instance.new", function() return Instance.new("Folder") end },
}
for _, Phase in { "serial", "parallel" } do
	local Parts = {}
	for Index = 1, #Calls do
		Parts[Index] = Fresh()
	end
	if Phase == "parallel" then
		task.desynchronize()
	end
	for Index, Call in Calls do
		local Ok, Message = pcall(Call[2], Parts[Index])
		Add(`{Phase} {Call[1]} {if Ok then "ran" else "error " .. Plain(Message)}`)
	end
	if Phase == "parallel" then
		task.synchronize()
	end
end
Shared.Done = true
]==])
Worker.Name = "Worker"
Worker.Parent = Actor
Actor.Parent = Home
local Waited = 0
while not Shared.Done and Waited < 300 do
	task.wait()
	Waited += 1
end
if not Shared.Done then
	print("the worker did not finish")
end
for Index = 1, Shared.N do
	print(Shared["L" .. Index])
end
Actor:Destroy()
