-- RunService's fixed-frequency bindings, BindToAnimation and BindToSimulation, held to what Roblox's reference states and no frame
-- rate changes. The pages say the bound function runs "at a fixed frequency which is independent of the frame rate", that "The Roblox
-- simulation pipeline runs at 60 Hz. Each StepFrequency value divides that base rate" with deltaTime "the simulation-time interval
-- represented by the invocation", that the frequency "Defaults to Enum.StepFrequency.Hz60", that "Lower numbers are called first"
-- within a simulation step, that the returned connection "can be disconnected to unregister the callback", and that BindToAnimation
-- runs before Animators update (fixed simulation) or "immediately before BindToSimulation() callbacks" (otherwise): either way before
-- them. (The pages say BindToSimulation needs Workspace.UseFixedSimulation, which no script can set.)
-- No line counts calls against seconds or against frames: how many calls fall in a second, or in one Heartbeat, follows the PC's
-- frame rate (a 240 fps client steps the simulation on one frame in four). So every count here is compared with another binding's
-- count over the same simulation steps, and every wait waits for a number of calls; the 5 s caps only end a wait an engine that
-- never calls the binding would hang in, and a line that hits one prints false.
-- Where a bound callback runs within a frame relative to PreAnimation, PreSimulation, PostSimulation and Heartbeat is left out: the
-- pages do not say (the Animator and physics they place it between are not script events), so that needs a Studio recording.
-- members: RunService:BindToAnimation, RunService:BindToSimulation
local RunService = game:GetService("RunService")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
-- waits until Done() holds, or 5 s of game time pass
local function Until(Done)
	local Start = time()
	while not Done() and time() - Start < 5 do
		task.wait()
	end
	return Done()
end
for _, Name in { "BindToAnimation", "BindToSimulation" } do
	local Bind = (RunService :: any)[Name]
	-- The frequency argument: one binding with no frequency, one at Hz60 and one at Hz15, bound at once, so all three see the same
	-- simulation steps. When the Hz60 one has run 60 times, the default one has run as often (60 Hz by default) and the Hz15 one a
	-- quarter as often (15 Hz is the 60 Hz base rate divided by four). Their order within a step is unspecified (all priority 2000)
	-- and the Hz15 one may start on any of the first four steps, so each count is allowed one call either way. The deltaTime each
	-- receives is the simulation time its call stands for: 1/60 s at Hz60, 1/15 s at Hz15.
	Show(`{Name}-frequency`, function()
		local Default, Hz60, Hz15 = {}, {}, {}
		local AtSixty
		local Connections = {
			Bind(RunService, function(Delta)
				table.insert(Default, Delta)
			end),
			Bind(RunService, function(Delta)
				table.insert(Hz60, Delta)
				if #Hz60 == 60 then
					AtSixty = { #Default, #Hz15 }
				end
			end, Enum.StepFrequency.Hz60),
			Bind(RunService, function(Delta)
				table.insert(Hz15, Delta)
			end, Enum.StepFrequency.Hz15),
		}
		Until(function()
			return AtSixty ~= nil
		end)
		for _, Connection in Connections do
			Connection:Disconnect()
		end
		-- the last call's deltaTime, within 0.002 s of 1/60 and 0.005 s of 1/15 (a float's rounding, not a frame's length)
		local function Step(Steps, Hz)
			return #Steps > 0 and math.abs(Steps[#Steps] - 1 / Hz) < (if Hz == 60 then 0.002 else 0.005)
		end
		return `default as often as Hz60 {AtSixty ~= nil and math.abs(AtSixty[1] - 60) <= 1}, Hz15 a quarter as often {AtSixty ~= nil and math.abs(AtSixty[2] - 15) <= 1}, `
			.. `steps default {Step(Default, 60)} Hz60 {Step(Hz60, 60)} Hz15 {Step(Hz15, 15)}`
	end)
	-- Lower numbers first within a step: the first three calls are one step's, whatever the frame rate.
	Show(`{Name}-priority`, function()
		local Order = {}
		local Connections = {}
		for _, Priority in { 3000, 1, 2000 } do
			table.insert(Connections, Bind(RunService, function()
				table.insert(Order, Priority)
			end, Enum.StepFrequency.Hz60, Priority))
		end
		Until(function()
			return #Order >= 3
		end)
		for _, Connection in Connections do
			Connection:Disconnect()
		end
		return `{Order[1]} {Order[2]} {Order[3]}`
	end)
	-- Disconnect: once disconnected, a binding is not called while another Hz60 binding runs eight more times.
	Show(`{Name}-disconnect`, function()
		local Gone, Kept = 0, 0
		local GoneConnection = Bind(RunService, function()
			Gone += 1
		end, Enum.StepFrequency.Hz60)
		local KeptConnection = Bind(RunService, function()
			Kept += 1
		end, Enum.StepFrequency.Hz60)
		local Ran = Until(function()
			return Gone >= 2
		end)
		GoneConnection:Disconnect()
		local Count, From = Gone, Kept
		local Later = Until(function()
			return Kept >= From + 8
		end)
		KeptConnection:Disconnect()
		return `ran {Ran}, none once disconnected {Later and Gone == Count}`
	end)
end
-- BindToAnimation before BindToSimulation in every step, whatever their priorities (priority orders bindings of one kind): an
-- animation binding at priority 3000 and a simulation binding at priority 1 still alternate animation, simulation.
Show("animation before simulation", function()
	local Log = {}
	local Connections = {
		RunService:BindToAnimation(function()
			table.insert(Log, "A")
		end, Enum.StepFrequency.Hz60, 3000),
		RunService:BindToSimulation(function()
			table.insert(Log, "S")
		end, Enum.StepFrequency.Hz60, 1),
	}
	Until(function()
		return #Log >= 20
	end)
	for _, Connection in Connections do
		Connection:Disconnect()
	end
	local Alternate = #Log >= 20
	for Index = 1, 20 do
		Alternate = Alternate and Log[Index] == (if Index % 2 == 1 then "A" else "S")
	end
	return Alternate
end)
