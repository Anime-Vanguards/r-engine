-- RunService's frame events, the DataModel's server ids and the services' events as Roblox's reference states them for a play
-- test in Studio (expected/docs_run_service_frames.txt names the pages): PreRender and RenderStepped passing the time since the
-- previous frame, so a run of them adds up to the time gone; Stepped passing how long RunService has run and that frame's time;
-- a Studio place's empty JobId, no private server, PlaceVersion 0 while unpublished; IsLoaded
-- once scripts run; and ServiceAdded firing with a service the first GetService makes
-- members: RunService.PreRender, RunService.RenderStepped, RunService.Stepped, RunService:IsStudio
-- members: DataModel.JobId, DataModel.PrivateServerId, DataModel.PrivateServerOwnerId, DataModel:IsLoaded
-- members: ServiceProvider.ServiceAdded
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local RunService = game:GetService("RunService")

-- "deltaTimeRender ... the time that has elapsed since the previous frame", for 30 frames, against the clock
local function Adds(Signal, Pick)
	Signal:Wait()
	local Start, Sum, Positive = time(), 0, true
	for _ = 1, 30 do
		local Delta = Pick(Signal:Wait())
		Positive = Positive and Delta > 0
		Sum += Delta
	end
	return `positive {Positive}, adds up {math.abs(Sum - (time() - Start)) < 0.05}`
end
Show("pre-render", function()
	return Adds(RunService.PreRender, function(Delta)
		return Delta
	end)
end)
Show("render-stepped", function()
	return Adds(RunService.RenderStepped, function(Delta)
		return Delta
	end)
end)
Show("stepped", function()
	return Adds(RunService.Stepped, function(_, Delta)
		return Delta
	end)
end)
-- (its time argument: the seconds RunService has been running for)
Show("stepped-time", function()
	local First = RunService.Stepped:Wait()
	local Grows, Last, Sum = true, First, 0
	for _ = 1, 10 do
		local Time, Delta = RunService.Stepped:Wait()
		Grows = Grows and Time > Last
		Last = Time
		Sum += Delta
	end
	return `grows {Grows}, by the frames' times {math.abs(Last - First - Sum) < 0.01}`
end)
Show("is-studio", function()
	return RunService:IsStudio()
end)

-- JobId "Defaults to an empty string in Studio"; "If the server is not a private server, then this property will be an empty
-- string"; "If the server is a standard or reserved server then this property will be set to 0"
Show("job-id", function()
	return `[{game.JobId}]`
end)
Show("private-server", function()
	return `[{game.PrivateServerId}] {game.PrivateServerOwnerId}`
end)
-- (LocalScripts do not run until the game has loaded)
Show("is-loaded", function()
	return game:IsLoaded()
end)

-- "Fires after a service is added to the DataModel ... (the first time ServiceProvider:GetService() is called for them)"
Show("service-added", function()
	local Name
	for _, Candidate in { "BadgeService", "SocialService", "AvatarEditorService", "GroupService", "PointsService", "TestService", "MemoryStoreService" } do
		if not game:FindService(Candidate) then
			Name = Candidate
			break
		end
	end
	if not Name then
		return "every candidate was there already"
	end
	local Added = {}
	local Connection = game.ServiceAdded:Connect(function(Service)
		table.insert(Added, Service)
	end)
	local Service = game:GetService(Name)
	task.wait()
	game:GetService(Name)
	task.wait()
	Connection:Disconnect()
	local Count = 0
	for _, Item in Added do
		if Item == Service then
			Count += 1
		end
	end
	return `with the service {Count} time(s)`
end)
