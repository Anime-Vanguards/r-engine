-- parity: loopback
-- parity-page: networking group="Joining"
-- A server has run frames before its first player joins, so one that answers only once its first Heartbeat ran hears what a
-- client asks as its script starts and on its first Heartbeat. How many frames is a session's loading time and differs from one
-- to the next, so only whether there were any is printed.
local Storage = game:GetService("ReplicatedStorage")
local RunService = game:GetService("RunService")
--- server
local Beats, Steps, Waits = 0, 0, 0
RunService.Heartbeat:Connect(function()
	Beats += 1
end)
RunService.Stepped:Connect(function()
	Steps += 1
end)
task.spawn(function()
	while true do
		task.wait()
		Waits += 1
	end
end)
local Started = time()
local Joined
game:GetService("Players").PlayerAdded:Once(function()
	Joined = { Beats, Steps, Waits, time() - Started }
end)
local Ask = Instance.new("RemoteEvent")
Ask.Name = "Ask"
Ask.OnServerEvent:Connect(function(From, Kind)
	if Beats > 0 then
		Ask:FireClient(From, Kind)
	end
end)
Ask.Parent = Storage
P.meet("asked")
print("before the player joined: a Heartbeat " .. tostring(Joined[1] > 0) .. ", a Stepped " .. tostring(Joined[2] > 0)
	.. ", a task.wait() resumed " .. tostring(Joined[3] > 0) .. ", time() moved " .. tostring(Joined[4] > 0))
P.meet("done")
--- client
local Ask = Storage:WaitForChild("Ask")
local Answered = {}
Ask.OnClientEvent:Connect(function(Kind)
	Answered[Kind] = true
end)
Ask:FireServer("start")
RunService.Heartbeat:Once(function()
	Ask:FireServer("first heartbeat")
end)
task.wait()
P.meet("asked")
P.meet("done")
print("asked as the script started, answered " .. tostring(Answered["start"] == true))
print("asked on the first Heartbeat, answered " .. tostring(Answered["first heartbeat"] == true))
