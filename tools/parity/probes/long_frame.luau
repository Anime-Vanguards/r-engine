-- A frame with more work than it lasts: the clocks go on from it and never back, the waits count from their call on the clock
-- os.clock reads (none ends early) and return what it moved, the Heartbeat after it is at least as long as it was, and
-- the game's own time (time(), DistributedGameTime, the simulation's dt) moves at most 1/15 s a step. A playing client's and a
-- server's alike. (A client's render step and tweens are left out: the real engine's captures run on clients that render with a
-- fixed 1/60 s.) Of real time only least bounds are printed, one statement a line: how late a wait or a frame ends follows the
-- computer (on a busy one, waits ended two frames late in one of two sessions).
local RunService = game:GetService("RunService")
local Debris = game:GetService("Debris")
local TweenService = game:GetService("TweenService")
local Held = Instance.new("Folder")
local function Work(Seconds)
	local From = os.clock()
	while os.clock() - From < Seconds do
		for _ = 1, 500 do
			local _ = Held.Name
		end
	end
end
local WORK = 0.15
local function Within(Value, Least, Most)
	return tostring(Value >= Least and Value <= Most)
end
local STEP = 1 / 15 + 1e-3
for _ = 1, 10 do
	task.wait()
end
for _, Where in { "Heartbeat", "PreSimulation", "task.wait", "wait" } do
	if Where == "task.wait" then
		task.wait()
	elseif Where == "wait" then
		wait()
	else
		RunService[Where]:Wait()
	end
	local Clock, Server, Time, Game = os.clock(), workspace:GetServerTimeNow(), time(), workspace.DistributedGameTime
	local Before = {}
	local function Begin(Label, Notes)
		-- (0.03 s, less than the work and a wait()'s least)
		task.spawn(function()
			local From = os.clock()
			local Waited = task.wait(0.03)
			Notes["task.wait"] = { os.clock() - From, Waited }
		end)
		task.spawn(function()
			local From = os.clock()
			local Waited = wait(0.03)
			Notes.wait = { os.clock() - From, Waited }
		end)
		local From = os.clock()
		task.delay(0.03, function()
			Notes["task.delay"] = { os.clock() - From }
		end)
		delay(0.03, function(Waited)
			Notes.delay = { os.clock() - From, Waited }
		end)
		local Item = Instance.new("Folder")
		Item.Parent = workspace
		Debris:AddItem(Item, 0.03)
		Item.Destroying:Once(function()
			-- (a Debris lifetime counts whole milliseconds in the real engine)
			Notes.Debris = { os.clock() - From + 0.002 }
		end)
	end
	Begin("before", Before)
	Work(WORK)
	local Worked, After = os.clock(), {}
	Begin("after", After)
	print(Where .. ": the clock moved by the work at least " .. tostring(Worked - Clock >= WORK))
	print(Where .. ": the server's clock with it " .. Within((workspace:GetServerTimeNow() - Server) - (os.clock() - Clock), -0.01, 0.01))
	print(Where .. ": the game's time within the frame " .. Within(time() - Time, 0, 0.1))
	-- the frames after it
	local Back, Game15, Steps, Beats, Sum, Longest = false, true, {}, {}, 0, 0
	local LastClock, LastServer, LastTime = os.clock(), workspace:GetServerTimeNow(), time()
	local Connections = {
		RunService.PreSimulation:Connect(function(Delta)
			table.insert(Steps, Delta)
			local Now, ServerNow = os.clock(), workspace:GetServerTimeNow()
			Back = Back or Now < LastClock or ServerNow < LastServer - 0.0005
			LastClock, LastServer = Now, ServerNow
			Game15 = Game15 and time() - LastTime <= STEP
			LastTime = time()
		end),
		RunService.Heartbeat:Connect(function(Delta)
			table.insert(Beats, Delta)
			Sum += Delta
			Longest = math.max(Longest, Delta)
		end),
	}
	while os.clock() - Worked < 0.4 do
		task.wait()
	end
	for _, Connection in Connections do
		Connection:Disconnect()
	end
	local LongestStep = 0
	for _, Step in Steps do
		LongestStep = math.max(LongestStep, Step)
	end
	print(Where .. ": a clock went back " .. tostring(Back))
	print(Where .. ": a Heartbeat at least as long as the work " .. tostring(Longest >= WORK - 0.005))
	print(Where .. ": the Heartbeats add up to what the clock moved, a frame more at most "
		.. tostring(Sum >= WORK - 0.005 and Sum <= os.clock() - Clock + Longest))
	print(Where .. ": the longest simulation step 1/15 s " .. Within(LongestStep, 0.06, STEP))
	print(Where .. ": the game's time moves by no more a step " .. tostring(Game15))
	print(Where .. ": the game's time fell behind " .. tostring((os.clock() - Clock) - (time() - Time) >= WORK - 1 / 15 - 0.05))
	print(Where .. ": DistributedGameTime a step from it at most " .. Within((workspace.DistributedGameTime - Game) - (time() - Time), -STEP, STEP))
	for _, Name in { "task.wait", "task.delay", "wait", "delay", "Debris" } do
		local First, Second = Before[Name], After[Name]
		print(Where .. ": " .. Name .. " begun before the work ended before it " .. tostring(First[1] < WORK))
		print(Where .. ": " .. Name .. " begun after the work ended early " .. tostring(Second[1] < 0.03))
		if Second[2] then
			print(Where .. ": " .. Name .. " returned what the clock moved " .. Within(Second[2] - Second[1], -0.003, 0.003))
		end
	end
end

-- a server steps its tweens by the Heartbeat's dt, so one played late in a long frame takes the whole frame's first step
if RunService:IsServer() then
	RunService.Heartbeat:Wait()
	local Value = Instance.new("NumberValue")
	local Tween = TweenService:Create(Value, TweenInfo.new(1, Enum.EasingStyle.Linear), { Value = 1 })
	Work(WORK)
	Tween:Play()
	Value.Changed:Wait()
	print("a server's tween's first step is the work's at least " .. tostring(Value.Value >= WORK - 0.005))
	Tween:Cancel()
end
