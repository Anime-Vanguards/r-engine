-- ResetPropertyToDefault and IsPropertyModified on a property that is a part of another one's value (Position of CFrame, GripPos of
-- Grip): one of the two is written and one is reset, as in reset_views.luau. A line says what IsPropertyModified answers for both
-- after the write, what both read after the reset beside a new instance's values (so what the reset leaves of the rest), what
-- IsPropertyModified answers then, and the events the reset fires. Then a clone made after the whole was written and the part reset.
-- members: Instance:ResetPropertyToDefault, Instance:IsPropertyModified
local Pairs = {
	{ "Part", "Position", Vector3.new(1, 2, 3), "CFrame", CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0) },
	{ "Part", "Orientation", Vector3.new(0, 90, 0), "CFrame", CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0) },
	{ "Part", "Rotation", Vector3.new(0, 90, 0), "CFrame", CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0) },
	{ "Attachment", "Position", Vector3.new(1, 2, 3), "CFrame", CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0) },
	{ "Attachment", "Axis", Vector3.new(0, 1, 0), "CFrame", CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0) },
	{ "Tool", "GripPos", Vector3.new(1, 2, 3), "Grip", CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0) },
	{ "Tool", "GripForward", Vector3.new(1, 0, 0), "Grip", CFrame.new(1, 2, 3) * CFrame.Angles(0, math.pi / 2, 0) },
	{ "Camera", "CoordinateFrame", CFrame.new(1, 2, 3), "CFrame", CFrame.new(1, 2, 3) },
}
local function three(...)
	-- (no sign on a zero)
	return (string.gsub(string.format("%.3f %.3f %.3f", ...), "%-(0%.000)", "%1"))
end
local function show(Value)
	if typeof(Value) == "Content" then
		return `{Value.SourceType.Name}({Value.Uri})`
	elseif typeof(Value) == "Font" then
		return `{string.match(Value.Family, "([^/]*)$")}/{Value.Weight.Name}`
	elseif typeof(Value) == "Color3" then
		return `{P.num(Value.R)},{P.num(Value.G)},{P.num(Value.B)}`
	elseif typeof(Value) == "CFrame" then
		local Look = Value.LookVector
		return `at {three(Value.X, Value.Y, Value.Z)} looking {three(Look.X, Look.Y, Look.Z)}`
	elseif typeof(Value) == "Vector3" then
		return three(Value.X, Value.Y, Value.Z)
	elseif typeof(Value) == "string" then
		return `"{Value}"`
	end
	return tostring(Value)
end
local function read(Object, Name)
	local Ok, Value = pcall(function() return (Object :: any)[Name] end)
	return if Ok then show(Value) else "error " .. P.err(Value)
end
local function modified(Object, Name)
	local Ok, Value = pcall(function() return Object:IsPropertyModified(Name) end)
	return if Ok then tostring(Value) else "error " .. P.err(Value)
end

-- every write first, then a wait that lets its events go, so that what is heard after it is the reset's
local Runs = {}
for _, Pair in Pairs do
	local Class, View, Seen, Source, Held = table.unpack(Pair)
	for _, Written in if View == Source then { View } else { View, Source } do
		for _, Reset in if View == Source then { View } else { View, Source } do
			local Object = Instance.new(Class)
			local Ok, Message = pcall(function() (Object :: any)[Written] = if Written == View then Seen else Held end)
			table.insert(Runs, { Object = Object, Class = Class, View = View, Source = Source, Written = Written, Reset = Reset,
				Refused = if Ok then nil else P.err(Message), Heard = {} })
		end
	end
end
task.wait()
task.wait()
for _, Run in Runs do
	local Object, Heard = Run.Object, Run.Heard
	Run.Before = `{modified(Object, Run.View)} {modified(Object, Run.Source)}`
	Object.Changed:Connect(function(Name) table.insert(Heard, `C:{Name}`) end)
	for _, Name in if Run.View == Run.Source then { Run.View } else { Run.View, Run.Source } do
		Object:GetPropertyChangedSignal(Name):Connect(function() table.insert(Heard, `S:{Name}`) end)
	end
	local Ok, Message = pcall(function() Object:ResetPropertyToDefault(Run.Reset) end)
	Run.Answer = if Ok then "ok" else "error " .. P.err(Message)
	Run.After = `{read(Object, Run.View)} {read(Object, Run.Source)}`
	Run.Then = `{modified(Object, Run.View)} {modified(Object, Run.Source)}`
	if Run.Reset == Run.View and Run.Written == Run.Source then
		local Clone = Object:Clone()
		Run.Clone = `{read(Clone, Run.View)} {read(Clone, Run.Source)}`
		Run.CloneModified = `{modified(Clone, Run.View)} {modified(Clone, Run.Source)}`
	end
end
task.wait()
task.wait()
for _, Run in Runs do
	local New = Instance.new(Run.Class)
	local Default = `{read(New, Run.View)} {read(New, Run.Source)}`
	print(`{Run.Class} {Run.View}/{Run.Source}, {Run.Written} written{if Run.Refused then ` (refused: {Run.Refused})` else ""}, {Run.Reset} reset: `
		.. `modified {Run.Before}, {Run.Answer}, reads {Run.After}{if Run.After == Default then " as new" else ` where new reads {Default}`}, `
		.. `modified {Run.Then}, events {if #Run.Heard == 0 then "none" else table.concat(Run.Heard, " ")}`)
	if Run.Clone then
		print(`{Run.Class} {Run.View}/{Run.Source}, a clone made after {Run.Written} written and {Run.Reset} reset: `
			.. `reads {Run.Clone}{if Run.Clone == Default then " as new" else ` where new reads {Default}`}, modified {Run.CloneModified}`)
	end
end
