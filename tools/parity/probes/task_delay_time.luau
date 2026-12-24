-- When a task.delay / task.wait thread resumes: in the first resumption phase that is at least its delay after the moment of the
-- call (the clock os.clock reads, not the start of the frame), whatever the frame rate. Delays of 1, 2 and 3 sixtieths of a
-- second, 3 ms less and 3 ms more, start in a RenderStepped handler (a client's) and in a Heartbeat handler, after 0 to 1.75 ms
-- of the handler's own work: a delay counted from the start of the frame would end a phase early.
-- A thread that loops on task.wait() resumes in every phase. Two resumes are in the same phase when no frame event ran between
-- them. A phase starts between the clock read in the last frame event before it and the one its looping thread reads. A try whose
-- due time comes in that span of either of its two phases, or within Margin of it, is left out: the clock can't say which came
-- first. A case prints how its other tries went, and needs ten of them.
local RunService = game:GetService("RunService")
local Margin, Frames, Needed = 0.0002, 160, 10
local Frame, Stamp, EventAt, Running = 0, 0, os.clock(), true
local Before, After, PhaseAt = {}, {}, {} -- (the span each phase starts in, and the phase by the count of frame events before it)
local Order, Tries = {}, {}
local function Try(Case, Delay)
	if not Tries[Case] then
		Tries[Case] = {}
		table.insert(Order, Case)
	end
	local Delayed, Waited = { Delay = Delay }, { Delay = Delay }
	local From = os.clock()
	task.delay(Delay, function()
		Delayed.Stamp = Stamp
	end)
	task.spawn(function()
		local Elapsed = task.wait(Delay)
		Waited.Stamp = Stamp
		Waited.Short = Elapsed < Delay
	end)
	local To = os.clock()
	Delayed.From, Delayed.To, Waited.From, Waited.To = From, To, From, To
	table.insert(Tries[Case], { Delayed, Waited })
end
local function Start(Name)
	local Begin, Work = os.clock(), Frame // 2 % 8 * 0.00025
	repeat
	until os.clock() - Begin >= Work
	for Whole = 1, 3 do
		Try(Name .. " short " .. Whole, Whole / 60 - 0.003)
		Try(Name .. " whole " .. Whole, Whole / 60)
		Try(Name .. " long " .. Whole, Whole / 60 + 0.003)
	end
end
task.spawn(function()
	while Running do
		task.wait()
		table.insert(Before, EventAt)
		table.insert(After, os.clock())
		PhaseAt[Stamp] = #After
	end
end)
local function Count()
	Stamp += 1
	EventAt = os.clock()
end
local Connections = {
	RunService.Stepped:Connect(Count),
	RunService.PreAnimation:Connect(Count),
	RunService.PreSimulation:Connect(Count),
	RunService.PostSimulation:Connect(Count),
	RunService.Heartbeat:Connect(function()
		Count()
		Frame += 1
		if Frame > 5 and Frame <= 5 + Frames and Frame % 2 == 0 then
			Start("Heartbeat")
		end
	end),
}
if RunService:IsClient() then
	table.insert(Connections, RunService.RenderStepped:Connect(function()
		Count()
		if Frame > 5 and Frame <= 5 + Frames and Frame % 2 == 1 then
			Start("RenderStepped")
		end
	end))
end
repeat
	task.wait()
until Frame > 5 + Frames
task.wait(0.2)
Running = false
for _, Connection in Connections do
	Connection:Disconnect()
end
local function Outcome(Made)
	if not Made.Stamp then
		return "never resumed"
	end
	local At = PhaseAt[Made.Stamp]
	if not At then
		return "in a phase of its own"
	elseif not After[At - 1] then
		return nil
	end
	local Soonest, Latest = Made.From + Made.Delay, Made.To + Made.Delay
	if After[At] < Soonest - Margin then
		return "a phase early"
	elseif Before[At - 1] > Latest + Margin then
		return "a phase late"
	elseif Before[At] > Latest + Margin and After[At - 1] < Soonest - Margin then
		return "in the first phase due"
	end
	return nil
end
table.sort(Order)
for _, Case in Order do
	for Which, Kind in { "task.delay", "task.wait" } do
		local Seen, Decided, Short = {}, 0, false
		for _, Pair in Tries[Case] do
			local Went = Outcome(Pair[Which])
			if Went then
				Decided += 1
				if not table.find(Seen, Went) then
					table.insert(Seen, Went)
				end
			end
			Short = Short or Pair[Which].Short
		end
		table.sort(Seen)
		print(Case, Kind, (if Decided < Needed then "too few tries decided" else table.concat(Seen, " / ")) .. (if Short then ", returned less than its delay" else ""))
	end
end
