-- After render_step_priority.luau: where RunService:BindToSimulation and BindToAnimation run a function whose priority isn't whole or an
-- int can't hold, and what BindToRenderStep makes of a priority that is a text, a boolean or nil. Each value has functions of its own at
-- whole priorities, one set bound before it and one after: it runs between the two of the priority it was taken as. All are bound at once.
P.sync()
local RunService = game:GetService("RunService")
local References = { -2147483648, -2147483647, -2, -1, 0, 1, 2, 3, 2000, 2147483646, 2147483647 }
local Numbers = {
	{ "0/0", 0 / 0 },
	{ "-(0/0)", -(0 / 0) },
	{ "math.huge", math.huge },
	{ "-math.huge", -math.huge },
	{ "2^31", 2 ^ 31 },
	{ "2^31 - 0.5", 2 ^ 31 - 0.5 },
	{ "-2^31 - 1", -2 ^ 31 - 1 },
	{ "2^32 + 1", 2 ^ 32 + 1 },
	{ "2^63", 2 ^ 63 },
	{ "1e300", 1e300 },
	{ "1.9", 1.9 },
	{ "-1.9", -1.9 },
	{ "1.5", 1.5 },
	{ "1.4", 1.4 },
	{ "0.5", 0.5 },
	{ "-0.5", -0.5 },
	{ "-1.5", -1.5 },
	{ "1", 1 },
	{ "'1.9'", "1.9" },
	{ "nil", nil },
}
local Others = { { "'3'", "3" }, { "'1.9'", "1.9" }, { "'x'", "x" }, { "true", true }, { "nil", nil } }
local function Ask(Kind, Values, Bind)
	local Asked, Undo = {}, {}
	for Index, Value in Values do
		local Order, Seen = {}, {}
		local function One(Priority, Text, Mark)
			-- (its first run alone)
			table.insert(Undo, Bind(`{Kind} {Index} {Mark}`, Priority, function()
				if not Seen[Mark] then
					Seen[Mark] = true
					table.insert(Order, Text)
				end
			end))
		end
		for _, Priority in References do
			One(Priority, Priority, `before {Priority}`)
		end
		local Ok, Problem = pcall(One, Value[2], "asked", "asked")
		for _, Priority in References do
			One(Priority, Priority, `after {Priority}`)
		end
		Asked[Index] = { Name = Value[1], Order = Order, Problem = if Ok then nil else Problem }
	end
	local Until = os.clock() + 12
	local function Waiting()
		for _, Entry in Asked do
			if #Entry.Order < #References * 2 + (if Entry.Problem then 0 else 1) then
				return true
			end
		end
		return false
	end
	while Waiting() and os.clock() < Until do
		task.wait()
	end
	for _, Do in Undo do
		Do()
	end
	for _, Entry in Asked do
		local At = table.find(Entry.Order, "asked")
		local Text
		if Entry.Problem then
			Text = "raises " .. P.err(Entry.Problem)
		elseif not At then
			Text = `never ran ({#Entry.Order} others did)`
		else
			local Before, After = Entry.Order[At - 1], Entry.Order[At + 1]
			Text = if Before and Before == After then `as {Before}` else `between {Before or "nothing"} and {After or "nothing"}`
		end
		print(`{Kind}, {Entry.Name}: {Text}`)
	end
end
for _, Kind in { "BindToSimulation", "BindToAnimation" } do
	Ask(Kind, Numbers, function(_, Priority, Run)
		local Connection = RunService[Kind](RunService, Run, Enum.StepFrequency.Hz60, Priority)
		return function()
			Connection:Disconnect()
		end
	end)
end
if RunService:IsClient() then
	Ask("BindToRenderStep", Others, function(Name, Priority, Run)
		RunService:BindToRenderStep(Name, Priority, Run)
		return function()
			RunService:UnbindFromRenderStep(Name)
		end
	end)
end
