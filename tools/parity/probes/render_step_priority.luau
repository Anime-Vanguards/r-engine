-- Where RunService:BindToRenderStep runs a function whose priority an int can't hold or that isn't whole: bound between two sets of
-- functions at whole priorities, it runs right after the first set's function of the priority it was taken as and before the second's
-- (functions of one priority run in the order they were bound: frame_phases.luau).
P.sync()
local RunService = game:GetService("RunService")
local References = { -2147483648, -2147483647, -2, -1, 0, 1, 2, 2147483646, 2147483647 }
local Values = {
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
}
for _, Value in Values do
	local Order = {}
	local Done = false
	local Names = {}
	local function Bind(Name, Priority, Mark)
		table.insert(Names, Name)
		RunService:BindToRenderStep(Name, Priority, function()
			if not Done then
				table.insert(Order, Mark)
			end
		end)
	end
	-- (a binding made during a render step could miss that step: bound together, and read a whole step later)
	for _, Priority in References do
		Bind(`Before{Priority}`, Priority, { Priority, 1 })
	end
	local Ok, Problem = pcall(Bind, "Asked", Value[2], "asked")
	for _, Priority in References do
		Bind(`After{Priority}`, Priority, { Priority, 2 })
	end
	local Until = os.clock() + 5
	while #Order < #References * 2 and os.clock() < Until do
		task.wait()
	end
	Done = true
	for _, Name in Names do
		RunService:UnbindFromRenderStep(Name)
	end
	local At = table.find(Order, "asked")
	local Text
	if not Ok then
		Text = "raises " .. P.err(Problem)
	elseif not At then
		Text = "never ran"
	else
		local Before, After = Order[At - 1], Order[At + 1]
		local function Name(Entry)
			return if Entry then `{Entry[1]}{if Entry[2] == 1 then " bound before" else " bound after"}` else "nothing"
		end
		Text = if Before and After and Before[1] == After[1] then `as {Before[1]}` else `between {Name(Before)} and {Name(After)}`
	end
	print(`{Value[1]}: {Text}`)
end
