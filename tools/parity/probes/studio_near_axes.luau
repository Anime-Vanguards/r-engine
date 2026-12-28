-- Which writes of a DragDetector's Orientation, Axis and SecondaryAxis are near enough to what it has to change nothing, and the last
-- digits of the three after the ones that do; an Attachment's Axis written near its SecondaryAxis. Each line: the written value > the
-- three read back.
local function Show(Value)
	return P.f32s(Value.X, Value.Y, Value.Z)
end
local Written = 0
local function Say(Name, Value, Object)
	print(`{Name} {Show(Value)} > {Show(Object.Orientation)} | {Show(Object.Axis)} | {Show(Object.SecondaryAxis)}`)
	Written += 1
	if Written % 100 == 0 then
		task.wait(0.1)
	end
end
local Starts = {
	new = function() end,
	held = function(Object)
		Object.Orientation = Vector3.new(10, 20, 30)
	end,
	axis = function(Object)
		Object.Axis = Vector3.new(0.6, 0, 0.8)
	end,
}
local function From(Start, Class)
	local Object = Instance.new(Class or "DragDetector") :: any
	Starts[Start](Object)
	return Object
end

-- quarter turns, some at random, and small turns from the frame a new one has (0, 180, 90)
local Angles = {}
for _, X in { -90, 0, 45, 90 } do
	for _, Y in { -90, 0, 90, 180 } do
		for _, Z in { -180, -90, 0, 90, 180 } do
			table.insert(Angles, Vector3.new(X, Y, Z))
		end
	end
end
local Chance = Random.new(1228)
for _ = 1, 20 do
	table.insert(Angles, Vector3.new(Chance:NextNumber(-200, 200), Chance:NextNumber(-200, 200), Chance:NextNumber(-200, 200)))
end
for _, Step in { 1e-6, 1e-4, 1e-2, 0.1 } do
	table.insert(Angles, Vector3.new(0, 0, 90 + Step))
	table.insert(Angles, Vector3.new(Step, 0, 90))
	table.insert(Angles, Vector3.new(0, 180 + Step, 90))
end
for _, Value in Angles do
	local Object = From("new")
	Object.Orientation = Value
	Say("Orientation", Value, Object)
end

-- an axis so far from the one it has, in three directions, and the same turn written longer or shorter
local Steps = { 0.001, 0.002, 0.003, 0.0031, 0.00315, 0.00316, 0.00317, 0.0032, 0.0033, 0.0035, 0.004, 0.005, 0.007, 0.01, 0.02 }
for _, Start in { "new", "held", "axis" } do
	for _, Name in { "Axis", "SecondaryAxis" } do
		for _, Way in { Vector3.xAxis, Vector3.yAxis, Vector3.zAxis } do
			for _, Step in Steps do
				local Object = From(Start)
				local Value = Object[Name] + Way * Step
				Object[Name] = Value
				Say(`{Start} {Name}`, Value, Object)
			end
		end
		for _, Long in { 0.5, 0.99, 1.01, 2 } do
			for _, Step in { 0, 0.0005, 0.002, 0.0025 } do
				local Object = From(Start)
				local Value = (Object[Name] + Vector3.new(Step, Step / 2, -Step)) * Long
				Object[Name] = Value
				Say(`{Start} {Name} long`, Value, Object)
			end
		end
	end
	for _, Step in Steps do
		for _, Way in { Vector3.xAxis, Vector3.yAxis, Vector3.zAxis } do
			local Object = From(Start)
			local Value = Object.Orientation + Way * math.deg(Step)
			Object.Orientation = Value
			Say(`{Start} Orientation`, Value, Object)
		end
	end
end

-- an Attachment turned the same way takes them all; an Axis near its SecondaryAxis turns that one along
for _, Value in { Vector3.new(1, 0, 0), Vector3.new(1, 1e-5, 0), Vector3.new(1, 0, 5e-5), Vector3.new(1e-7, 1, 0), Vector3.new(1e-3, 1, 0), Vector3.new(0, 1, 1e-6) } do
	local Object = From("new", "Attachment")
	Object.Orientation = Vector3.new(0, 180, 90)
	Object.Axis = Value
	Say("Attachment Axis", Value, Object)
end
