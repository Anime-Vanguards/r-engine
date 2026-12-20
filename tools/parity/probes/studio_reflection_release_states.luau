-- ReflectionService's ReleaseState, the field Studio 0.751 gives a method's entry: which kinds of entry have it, which fields each kind has
-- at all, how many methods each state names, and every method whose state is not Stable, over the classes every capability lists. Each
-- class's own members once (ExcludeInherited). The reference names two states, "Ephemeral" for a temporary method, with a Context that
-- says what it is for, and "Stable", and a filter field, ExcludeEphemeral, that leaves the ephemeral ones out.
-- not counted (no entry in the documented lists): ReflectionService:GetMethodsOfClass, GetPropertiesOfClass, GetEventsOfClass, GetClasses
local RS = game:GetService("ReflectionService")
local All = SecurityCapabilities.new(table.unpack(Enum.SecurityCapability:GetEnumItems()))
local Fields = { class = {}, property = {}, method = {}, event = {}, parameter = {} }
local function Note(Kind, Entry)
	for Key in Entry do
		Fields[Kind][tostring(Key)] = (Fields[Kind][tostring(Key)] or 0) + 1
	end
end
local function Sorted(Table)
	local Keys = {}
	for Key in Table do
		table.insert(Keys, Key)
	end
	table.sort(Keys)
	return Keys
end
local Classes = RS:GetClasses({ Security = All })
local Counts, States, Others = { class = 0, property = 0, method = 0, event = 0, parameter = 0 }, {}, {}
for _, Class in Classes do
	Counts.class += 1
	Note("class", Class)
	local Filter = { Security = All, ExcludeInherited = true }
	for _, Property in RS:GetPropertiesOfClass(Class.Name, Filter) or {} do
		Counts.property += 1
		Note("property", Property)
	end
	for _, Event in RS:GetEventsOfClass(Class.Name, Filter) or {} do
		Counts.event += 1
		Note("event", Event)
	end
	for _, Method in RS:GetMethodsOfClass(Class.Name, Filter) or {} do
		Counts.method += 1
		Note("method", Method)
		for _, Parameter in Method.Parameters do
			Counts.parameter += 1
			Note("parameter", Parameter)
		end
		local State = tostring((Method :: any).ReleaseState)
		States[State] = (States[State] or 0) + 1
		if State ~= "Stable" then
			Others[State] = Others[State] or {}
			local Context = (Method :: any).Context
			table.insert(Others[State], Class.Name .. "." .. Method.Name .. (if Context == nil then "" else " " .. string.format("%q", tostring(Context))))
		end
	end
end
for _, Kind in { "class", "property", "method", "event", "parameter" } do
	local Parts = {}
	for _, Key in Sorted(Fields[Kind]) do
		table.insert(Parts, Key .. "=" .. Fields[Kind][Key])
	end
	print("fields", Kind, Counts[Kind], table.concat(Parts, " "))
end
for _, State in Sorted(States) do
	print("state", State, States[State])
end
for _, State in Sorted(Others) do
	table.sort(Others[State])
	for _, Line in Others[State] do
		print("method", State, Line)
	end
end
-- (what a script sees with no filter: the same entry, and the field's type)
local Kick = nil
for _, Method in RS:GetMethodsOfClass("Player") do
	if Method.Name == "Kick" then
		Kick = Method
	end
end
print("unfiltered", typeof(Kick.ReleaseState), Kick.ReleaseState)
-- the filter field: what it leaves out, and what it takes
local function Count(Class, Filter)
	local Ok, List = pcall(function()
		return RS:GetMethodsOfClass(Class, Filter)
	end)
	return if Ok then tostring(if List then #List else nil) else "error " .. P.err(List)
end
local Left = 0
for _, Class in Classes do
	Left += #(RS:GetMethodsOfClass(Class.Name, { Security = All, ExcludeInherited = true, ExcludeEphemeral = true } :: any) or {})
end
print("without ephemeral", Left)
for _, Pair in { { "true", true }, { "false", false }, { "number", 1 }, { "text", "x" }, { "table", {} } } do
	print("filter", Pair[1], Count("Player", { ExcludeEphemeral = Pair[2] }), (pcall(RS.GetPropertiesOfClass, RS, "Player", { ExcludeEphemeral = Pair[2] })))
end
print("order", Count("Player", { ExcludeEphemeral = 1, ExcludeDisplay = 1 }), Count("Player", { ExcludeEphemeral = 1, ExcludeInherited = 1 }), Count("Player", { ExcludeEphemeral = 1, Security = 1 }))
