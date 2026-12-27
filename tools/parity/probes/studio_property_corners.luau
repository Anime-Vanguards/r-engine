-- parity: physics=on
-- What a property makes of a value it doesn't store as given: a direction of another length, zero, not-a-number, an infinity, a number
-- past an end. Each line is one property: what it reads after each write, into a new instance and, after the semicolon, into one that
-- held the first value ("same": the two read alike). Then rows of writes into one instance, where one property's value bears on
-- another's or on its next.
-- members: BasePart.Size
local nan, inf = 0 / 0, math.huge
local function V(X, Y, Z)
	return Vector3.new(X, Y, Z)
end
local function Show(Value)
	local Type = typeof(Value)
	if Type == "Vector3" then
		return P.f32s(Value.X, Value.Y, Value.Z)
	elseif Type == "Vector2" then
		return P.f32s(Value.X, Value.Y)
	elseif Type == "NumberRange" then
		return P.f32s(Value.Min, Value.Max)
	elseif Type == "number" then
		return P.f32(Value)
	end
	return tostring(Value)
end
local function Write(Object, Name, Value)
	local Ok, Problem = pcall(function()
		Object[Name] = if type(Value) == "function" then Value() else Value
	end)
	return if Ok then Show(Object[Name]) else P.err(Problem)
end
local function Range(Low, High)
	return function()
		return NumberRange.new(Low, High)
	end
end
local Directions = {
	V(0, 0, 2), V(0, 3, 0), V(1, 2, 3), V(-0.3, 0.2, 0.1), V(0, 0, 0), V(0.001, 0.001, 0.001), V(1e-5, 0, 0), V(1e9, 0, 0),
	V(nan, 1, 0), V(nan, nan, nan), V(inf, 0, 0), V(0, -inf, 1),
}
local Broken = { V(nan, 5, 6), V(nan, nan, nan), V(inf, 5, 6), V(5, -inf, 6), V(inf, inf, inf), V(1e9, 5, 6) }
local Angles = { V(33.3, -71.9, 145.2), V(89.9, 10, 20), V(90, 10, 20), V(200, 200, 200), V(-45, 400, -190), V(0.001, 0, 0) }
local BrokenAngles = { V(nan, 5, 6), V(5, nan, 6), V(nan, nan, nan), V(inf, 5, 6), V(5, 6, -inf) }
local Plain = { -5, -1, 0, 0.001, 0.5, 1, 7, 1e9, inf, -inf, nan }
local Ranges = { Range(2, 3), Range(nan, nan), Range(1, nan), Range(nan, 5), Range(-inf, inf) }
local Lists = {
	{ "Accoutrement", "AttachmentForward AttachmentRight AttachmentUp", V(0, 1, 0), Directions },
	{ "Tool", "GripForward GripRight GripUp", V(0, 1, 0), Directions },
	{ "LinearVelocity", "LineDirection PrimaryTangentAxis SecondaryTangentAxis", V(0.6, 0, 0.8), Directions },
	{ "UIDragDetector", "DragAxis", Vector2.new(0, 1), {
		Vector2.new(0, 2), Vector2.new(3, 4), Vector2.zero, Vector2.new(0.001, 0.001), Vector2.new(0.01, 0), Vector2.new(nan, 1), Vector2.new(inf, 0),
	} },
	{ "ControllerManager", "MovingDirection FacingDirection UpDirection", V(0.6, 0, 0.8), Directions },
	{ "DragDetector", "Axis SecondaryAxis WorldAxis WorldSecondaryAxis", V(0.6, 0, 0.8), Directions },
	{ "DragDetector", "Orientation", V(10, 20, 30), Angles },
	{ "DragDetector", "Orientation", V(10, 20, 30), BrokenAngles },
	{ "ControllerPartSensor", "HitNormal", V(0.6, 0, 0.8), Directions },
	{ "Attachment", "Orientation Rotation WorldOrientation", V(10, 20, 30), Angles },
	{ "Attachment", "Orientation Rotation WorldOrientation", V(10, 20, 30), BrokenAngles },
	{ "AlignOrientation", "PrimaryAxis SecondaryAxis", V(0.6, 0, 0.8), Directions },
	{ "Part", "Velocity RotVelocity", V(1, 2, 3), Broken },
	{ "Dialog", "TriggerOffset", V(1, 2, 3), Broken },
	{ "AirController", "LinearImpulse", V(1, 2, 3), Broken },
	{ "Part", "Position", V(1, 2, 3), Broken },
	{ "Part", "Orientation Rotation", V(10, 20, 30), BrokenAngles },
	{ "Part", "Size", V(1, 2, 3), Broken },
	{ "SpecialMesh", "Scale", V(1, 2, 3), Broken },
	{ "BlockMesh", "Scale", V(1, 2, 3), Broken },
	{ "AudioEqualizer", "MidRange", Range(300, 5000), Ranges },
	{ "AudioGate", "Threshold", Range(-20, -10), Ranges },
	{ "AudioPlayer", "LoopRegion PlaybackRegion", Range(1, 4), Ranges },
	{ "Sound", "LoopRegion PlaybackRegion", Range(1, 4), Ranges },
	{ "Texture", "StudsPerTileU StudsPerTileV", 3, Plain },
	{ "ScrollingFrame", "CanvasPosition", Vector2.new(3, 4), {
		Vector2.new(nan, 1), Vector2.new(1, nan), Vector2.new(nan, nan), Vector2.new(inf, 1), Vector2.new(-5, 1),
	} },
	{ "WrapLayer", "Puffiness", 0.25, Plain },
	{ "UIAspectRatioConstraint", "AspectRatio", 3, Plain },
	{ "Decal", "Shiny Specular", 3, Plain },
	{ "TerrainDetail", "StudsPerTile", 3, Plain },
	{ "FloorWire", "StudsBetweenTextures", 3, Plain },
	{ "BoxHandleAdornment", "ZIndex", 2, { -5, -1, 0, 1, 3, 7, 9, 10, 11, 20, 50, 1e9 } },
	{ "Pose", "MaskWeight", 0.25, Plain },
	{ "Humanoid", "TargetPoint", V(1, 2, 3), Broken },
	{ "UIGridLayout", "FillDirectionMaxCells", 3, Plain },
	{ "UIPageLayout", "TweenTime", 3, Plain },
}
for _, List in Lists do
	local Class, Names, First, Writes = List[1] :: any, List[2] :: any, List[3], List[4] :: any
	for Name in string.gmatch(Names, "%w+") do
		local Made, Why = pcall(function()
			return (Instance.new(Class) :: any)[Name]
		end)
		if not Made then
			print(`{Class}.{Name}`, P.err(Why))
			continue
		end
		local Holder = Instance.new(Class) :: any
		local Out = { `held {Write(Holder, Name, First)}` }
		for _, Value in Writes do
			local New, Held = Instance.new(Class) :: any, Instance.new(Class) :: any
			Write(Held, Name, First)
			local One, Two = Write(New, Name, Value), Write(Held, Name, Value)
			table.insert(Out, if One == Two then `{One} same` else `{One} ; {Two}`)
		end
		print(`{Class}.{Name}`, table.concat(Out, " | "))
	end
end

-- Rows of writes into one instance: after each, every property of the row
local function Row(Class, Reads, Writes, Object: any)
	local Out = {}
	local Target = Object or Instance.new(Class) :: any
	for _, Pair in Writes do
		local Ok, Why = pcall(function()
			Target[Pair[1]] = Pair[2]
		end)
		local Values = {}
		for Name in string.gmatch(Reads, "%w+") do
			table.insert(Values, Show(Target[Name]))
		end
		table.insert(Out, `{Pair[1]}: {if Ok then "" else `{P.err(Why)} `}{table.concat(Values, " , ")}`)
	end
	print(`row {Class}`, table.concat(Out, " | "))
end
for _, Names in {
	{ "LinearVelocity", "PrimaryTangentAxis", "SecondaryTangentAxis" }, { "DragDetector", "Axis", "SecondaryAxis" },
	{ "DragDetector", "WorldAxis", "WorldSecondaryAxis" }, { "AlignOrientation", "PrimaryAxis", "SecondaryAxis" },
} do
	local Class, One, Two = Names[1], Names[2], Names[3]
	local Reads = `{One} {Two}`
	Row(Class, Reads, { { One, V(1, 1, 0) }, { Two, V(0, 1, 0) }, { One, V(0, 0, 5) }, { Two, V(1, 0, 1) }, { Two, V(0, 0, 3) } } :: any)
	Row(Class, Reads, { { Two, V(1, 2, 3) }, { One, V(0, 1, 0) }, { One, V(1, 2, 3) }, { Two, V(2, 4, 6) } } :: any)
end
Row("DragDetector", "Orientation Axis SecondaryAxis", { { "Orientation", V(10, 20, 30) }, { "Axis", V(0, 0, 1) }, { "SecondaryAxis", V(1, 1, 1) } } :: any)
Row("Tool", "GripForward GripRight GripUp GripPos", { { "GripForward", V(1, 1, 0) }, { "GripUp", V(0, 0, 2) }, { "GripRight", V(0, 5, 0) } } :: any)
Row("Tool", "GripForward GripRight GripUp GripPos", { { "GripPos", V(nan, 1, 2) }, { "GripPos", V(1, inf, 2) }, { "GripPos", V(4, 5, 6) } } :: any)
Row("Part", "Position Orientation", {
	{ "Position", V(1, 2, 3) }, { "Orientation", V(10, 20, 30) }, { "Position", V(nan, 5, 6) }, { "Orientation", V(5, nan, 6) },
	{ "Position", V(4, 5, 6) }, { "Orientation", V(40, 50, 60) }, { "Position", V(1, inf, 2) },
} :: any)
local Turned = Instance.new("Part")
Turned.Orientation = V(15, 40, -25)
local Inside = Instance.new("Attachment")
Inside.Parent = Turned
Row("Attachment", "Orientation WorldOrientation", {
	{ "Orientation", V(33.3, -71.9, 145.2) }, { "WorldOrientation", V(33.3, -71.9, 145.2) }, { "WorldOrientation", V(200, 200, 200) },
} :: any, Inside)
-- the shortest direction each takes: after a held one, one of each length along an axis
for _, List in {
	{ "Accoutrement", "AttachmentForward" }, { "Tool", "GripForward" }, { "LinearVelocity", "LineDirection PrimaryTangentAxis" }, { "AlignOrientation", "PrimaryAxis" },
	{ "ControllerManager", "FacingDirection UpDirection" }, { "ControllerPartSensor", "HitNormal" }, { "DragDetector", "Axis WorldAxis" }, { "UIDragDetector", "DragAxis" },
} do
	for Name in string.gmatch(List[2], "%w+") do
		local Out = {}
		for _, Long in { 1e-30, 1e-22, 1e-18, 1e-10, 1e-6, 3e-5, 1e-4, 3e-4, 0.0009, 0.0011, 0.003, 0.009, 0.011, 0.03, 0.09, 0.11, 0.3, 0.9, 0.999, 1.001 } do
			local Object = Instance.new(List[1]) :: any
			local Flat = typeof(Object[Name]) == "Vector2"
			Object[Name] = if Flat then Vector2.new(0.6, 0.8) else V(0.6, 0, 0.8)
			Object[Name] = if Flat then Vector2.new(0, Long) else V(0, 0, Long)
			table.insert(Out, `{Long} {Show(Object[Name])}`)
		end
		print(`shortest {List[1]}.{Name}`, table.concat(Out, " | "))
	end
end
-- the last digits of a direction made one long
for _, List in {
	{ "Accoutrement", "AttachmentForward" }, { "Tool", "GripForward GripRight GripUp" }, { "LinearVelocity", "LineDirection PrimaryTangentAxis" }, { "AlignOrientation", "PrimaryAxis" },
	{ "ControllerManager", "MovingDirection FacingDirection UpDirection" }, { "ControllerPartSensor", "HitNormal" }, { "DragDetector", "Axis WorldAxis" }, { "UIDragDetector", "DragAxis" },
} do
	for Name in string.gmatch(List[2], "%w+") do
		local Out = {}
		for _, Way in { V(1, 1, 0), V(3, -1, 2), V(0.7, 0.9, -0.4), V(5, 1, 1), V(-2, 7, 11), V(0.9, -0.8, 0.3), V(1.1, 0.01, 0), V(13, 0.5, -4) } do
			local Object = Instance.new(List[1]) :: any
			table.insert(Out, Write(Object, Name, if typeof(Object[Name]) == "Vector2" then Vector2.new(Way.X, Way.Y) else Way))
		end
		print(`digits {List[1]}.{Name}`, table.concat(Out, " | "))
	end
end
-- an axis written along the one it is held against, or near it
for _, Names in { { "LinearVelocity", "PrimaryTangentAxis", "SecondaryTangentAxis" }, { "DragDetector", "Axis", "SecondaryAxis" }, { "AlignOrientation", "PrimaryAxis", "SecondaryAxis" } } do
	local Class, One, Two = Names[1], Names[2], Names[3]
	local Reads = `{One} {Two}`
	for _, Along in { V(1, 0, 0), V(0, 1, 0), V(0, 0, 1), V(0, -1, 0), V(1, 2, 3) } do
		local Object = Instance.new(Class) :: any
		Object[Two] = Along
		Row(Class, Reads, { { One, Along }, { One, -Along } } :: any, Object)
	end
	for _, Off in { 1e-6, 1e-4, 1e-3, 0.01, 0.1 } do
		Row(Class, Reads, { { One, V(1, 0, 0) }, { Two, V(1, Off, 0) } } :: any)
		Row(Class, Reads, { { One, V(1, 0, 0) }, { Two, V(0, 0, 1) }, { One, V(0, Off, 1) } } :: any)
	end
end
for _, Off in { 1e-8, 1e-6, 1e-5, 1e-4, 1e-3, 0.01, 0.1 } do
	local Reads = "GripForward GripRight GripUp"
	Row("Tool", Reads, { { "GripForward", V(0, 1, Off) } } :: any)
	Row("Tool", Reads, { { "GripRight", V(Off, 1, 0) } } :: any)
	Row("Tool", Reads, { { "GripUp", V(1, 0, Off) } } :: any)
end
Row("Tool", "GripForward GripRight GripUp", { { "GripForward", V(1, 2, 3) }, { "GripRight", V(3, -1, 2) }, { "GripUp", V(-1, 1, 1) }, { "GripForward", V(0, 0, -1) }, { "GripUp", V(0, 1, 0) } } :: any)
-- a part's frame after a value it can't hold
Row("Part", "Position Orientation", { { "Position", V(1, 2, 3) }, { "Orientation", V(10, 20, 30) }, { "Orientation", V(5, nan, 6) }, { "Position", V(1, 2, 3) }, { "Rotation", V(10, 20, 30) }, { "Rotation", V(inf, 0, 0) } } :: any)
Row("Part", "Position Orientation", { { "Orientation", V(10, 20, 30) }, { "CFrame", CFrame.new(nan, 5, 6) }, { "CFrame", CFrame.new(4, 5, 6) }, { "CFrame", CFrame.new(1, 2, 3) * CFrame.Angles(nan, 0, 0) },
	{ "CFrame", CFrame.new(4, 5, 6) }, { "CFrame", CFrame.new(0, inf, 0) } } :: any)
-- how far a Humanoid's TargetPoint has to be from the one it holds
for _, From in { V(0, 0, 0), V(100, 50, -20) } do
	for _, Way in { V(1, 0, 0), V(0, -1, 0), V(1, 1, 1) } do
		local Out = {}
		for _, Far in { 0.3, 0.55, 0.58, 0.6, 0.7, 0.75, 0.9, 0.99, 1, 1.01, 1.2, 1.5, 2, 3 } do
			local Humanoid = Instance.new("Humanoid") :: any
			Humanoid.TargetPoint = V(1000, 1000, 1000)
			Humanoid.TargetPoint = From
			Humanoid.TargetPoint = From + Way * Far
			table.insert(Out, `{Far} {if Humanoid.TargetPoint == From then "kept" else Show(Humanoid.TargetPoint)}`)
		end
		print("TargetPoint", Show(From), "towards", Show(Way), table.concat(Out, " | "))
	end
end
for _, Text in { "", "hello", "h\u{E9}llo", "two\nlines" } do
	for _, Name in { "CursorPosition", "SelectionStart" } do
		local Out = {}
		for _, Number in { -5, -1, 0, 1, 1.6, 3, 6, 7, 10, 50, inf, -inf, nan } do
			local New, Held = Instance.new("TextBox") :: any, Instance.new("TextBox") :: any
			New.Text, Held.Text = Text, Text
			Held[Name] = 2
			local One, Two = Write(New, Name, Number), Write(Held, Name, Number)
			table.insert(Out, if One == Two then `{One} same` else `{One} ; {Two}`)
		end
		print(`TextBox.{Name}`, #Text, table.concat(Out, " | "))
	end
end
Row("TextBox", "CursorPosition SelectionStart", {
	{ "Text", "hello" }, { "CursorPosition", 6 }, { "SelectionStart", 2 }, { "Text", "hi" }, { "Text", "hello there" }, { "CursorPosition", 9 },
	{ "SelectionStart", 12 }, { "Text", "" },
} :: any)
