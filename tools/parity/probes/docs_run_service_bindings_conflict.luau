-- Where Roblox's reference and r-engine's older measurement of RunService's fixed-frequency bindings differ: BindToSimulation and
-- BindToAnimation call the function at a frequency that "Defaults to StepFrequency.Hz60"; the measurement has 30 calls a second.
-- r-engine keeps the measurement until a Studio recording decides. The rest of the page with them: the delta time, "Lower numbers are
-- called first", and Disconnect. (The page says they need Workspace.UseFixedSimulation, which no script can set.)
-- members: RunService:BindToAnimation, RunService:BindToSimulation
local RunService = game:GetService("RunService")
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
for _, Name in { "BindToAnimation", "BindToSimulation" } do
	Show(`{Name}-default`, function()
		local Steps = {}
		local Connection = (RunService :: any)[Name](RunService, function(Delta)
			table.insert(Steps, Delta)
		end)
		task.wait(1)
		Connection:Disconnect()
		return `sixty a second {#Steps >= 54 and #Steps <= 66}, its step {#Steps > 0 and math.abs(Steps[#Steps] - 1 / 60) < 0.002}`
	end)
	Show(`{Name}-hz15`, function()
		local Steps = {}
		local Connection = (RunService :: any)[Name](RunService, function(Delta)
			table.insert(Steps, Delta)
		end, Enum.StepFrequency.Hz15)
		task.wait(1)
		Connection:Disconnect()
		local Count = #Steps
		task.wait(0.3)
		return `fifteen a second {Count >= 13 and Count <= 17}, its step {Count > 0 and math.abs(Steps[Count] - 1 / 15) < 0.005}, none once disconnected {#Steps == Count}`
	end)
	Show(`{Name}-priority`, function()
		local Order = {}
		local Connections = {}
		for _, Priority in { 3000, 1, 2000 } do
			table.insert(Connections, (RunService :: any)[Name](RunService, function()
				table.insert(Order, Priority)
			end, Enum.StepFrequency.Hz60, Priority))
		end
		task.wait(0.2)
		for _, Connection in Connections do
			Connection:Disconnect()
		end
		return `{Order[1]} {Order[2]} {Order[3]}`
	end)
end
