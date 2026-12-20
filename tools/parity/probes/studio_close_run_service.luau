-- RunService's parallel bindings and server authority members where a game script outside an Actor calls them: BindToAnimationParallel
-- and BindToSimulationParallel ("The calling script must be a descendant of an Actor"), SetPredictionMode ("Can only be called on the
-- client"), Misprediction, which a game script may not connect to, and Rollback ("When server authority is enabled", which the place does
-- not have), which takes a connection and never fires in 30 frames.
-- members: RunService:BindToAnimationParallel, RunService:BindToSimulationParallel, RunService:SetPredictionMode
-- members: RunService.Misprediction, RunService.Rollback
local RunService = game:GetService("RunService")
P.sync()
for _, Name in { "BindToAnimationParallel", "BindToSimulationParallel" } do
	print(Name .. " " .. P.try(function()
		local Connection = (RunService :: any)[Name](RunService, function() end)
		local Kind = typeof(Connection)
		Connection:Disconnect()
		return Kind
	end))
	print(Name .. " frequency " .. P.try(function()
		local Connection = (RunService :: any)[Name](RunService, function() end, Enum.StepFrequency.Hz30, 100)
		local Kind = typeof(Connection)
		Connection:Disconnect()
		return Kind
	end))
end
local Part = Instance.new("Part")
Part.Anchored = true
Part.Parent = workspace
print("SetPredictionMode " .. P.try(function()
	return select("#", RunService:SetPredictionMode(Part, Enum.PredictionMode.On))
end))
print("SetPredictionMode status " .. P.try(function()
	return RunService:GetPredictionStatus(Part).Name
end))
print("SetPredictionMode off " .. P.try(function()
	RunService:SetPredictionMode(Part, Enum.PredictionMode.Off)
	return RunService:GetPredictionStatus(Part).Name
end))
print("SetPredictionMode unparented " .. P.try(function()
	return select("#", RunService:SetPredictionMode(Instance.new("Part"), Enum.PredictionMode.On))
end))
print("SetPredictionMode wrong " .. P.try(function()
	return select("#", (RunService :: any):SetPredictionMode(Part, "Sometimes"))
end))
local Fired = { Misprediction = 0, Rollback = 0 }
local Connections = {}
for _, Name in { "Misprediction", "Rollback" } do
	print(Name .. " connect " .. P.try(function()
		local Connection = (RunService :: any)[Name]:Connect(function()
			Fired[Name] += 1
		end)
		table.insert(Connections, Connection)
		return typeof(Connection)
	end))
end
for _ = 1, 30 do
	RunService.Heartbeat:Wait()
end
print("fired " .. Fired.Misprediction .. " " .. Fired.Rollback)
for _, Connection in Connections do
	Connection:Disconnect()
end
Part:Destroy()
