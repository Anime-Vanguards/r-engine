-- Which value a live R15 body listens to when its Humanoid holds several of one scale's name, and what is left of it as they go. It
-- goes by the first of them, but listens to the last that came (put in, or given the name): a write of that one resizes it, a write of
-- another waits for the next resize. The first of a name to leave, whichever it is, resizes the body and ends the listening: what is
-- written to the others then, and their leaving, resizes nothing until another comes or the rig comes into the Workspace again. So one
-- ClearAllChildren resizes once for each name at most. Each step starts from odd sizes, which stay where nothing is resized
-- parity: physics=on
-- members: Humanoid.AutomaticScalingEnabled, NumberValue.Value, Instance:ClearAllChildren
local ODD = Vector3.new(7, 7, 7)
local function Text(Size) return if Size == ODD then "odd" else `{math.round(Size.X * 1000) / 1000} {math.round(Size.Y * 1000) / 1000} {math.round(Size.Z * 1000) / 1000}` end
local function Scale(Name, Value, Parent, Class)
	local X = Instance.new(Class or "NumberValue")
	X.Name, X.Value, X.Parent = Name, Value, Parent
	return X
end
local function Rig(Values, Unplaced)
	local Model, Humanoid = Instance.new("Model"), Instance.new("Humanoid")
	for _, Name in { "HumanoidRootPart", "Head", "UpperTorso" } do
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.Anchored, Part.Parent = Name, Vector3.one, Vector3.new(0, 300, 0), true, Model
	end
	Humanoid.RigType, Humanoid.Parent = Enum.HumanoidRigType.R15, Model
	local K = { H = Humanoid, M = Model }
	for _, X in Values do K[X[1]] = Scale(X[2], X[3], Humanoid, X[4]) end
	if not Unplaced then Model.Parent = workspace end
	return K
end
local function Case(Values, Steps, Unplaced)
	local K, Line, Came = Rig(Values, Unplaced), {}, not Unplaced
	for _, Step in Steps do
		-- (not before it first comes in: its originals are kept then)
		if Came then K.M.Head.Size, K.M.UpperTorso.Size = ODD, ODD end
		Came = Came or Step[1] == "rig in"
		Step[2](K)
		table.insert(Line, `{Step[1]}: {Text(K.M.Head.Size)}`)
	end
	local Held = {}
	for _, X in Values do table.insert(Held, `{X[1]} {X[2]}{if X[4] then ` ({X[4]})` else ""} {X[3]}`) end
	print(`{table.concat(Held, ", ")}{if Unplaced then ", not placed" else ""} | {table.concat(Line, ", ")}`)
	K.M:Destroy()
end
local function Out(N) return { `{N} out`, function(K) K[N].Parent = nil end } end
local function In(N) return { `{N} in`, function(K) K[N].Parent = K.H end } end
local function Write(N, Value) return { `{N} = {Value}`, function(K) K[N].Value = Value end } end
local function Name(N, To) return { `{N} named {To}`, function(K) K[N].Name = To end } end
local function New(N, To, Value, Class) return { `{N} {To}{if Class then ` ({Class})` else ""} {Value} put in`, function(K) K[N] = Scale(To, Value, K.H, Class) end } end
local On = { "scaling on", function(K) K.H.AutomaticScalingEnabled = true end }
local Off = { "scaling off", function(K) K.H.AutomaticScalingEnabled = false end }
local RigOut, RigIn = { "rig out", function(K) K.M.Parent = nil end }, { "rig in", function(K) K.M.Parent = workspace end }
local HumanoidOut, HumanoidIn = { "Humanoid out", function(K) K.H.Parent = nil end }, { "Humanoid in", function(K) K.H.Parent = K.M end }
local Clone = { "a clone in its place", function(K)
	local Copy = K.M:Clone()
	K.M:Destroy()
	Copy.Parent = workspace
	K.M, K.H = Copy, Copy:FindFirstChildOfClass("Humanoid")
	local Kids = K.H:GetChildren()
	K.A, K.B = Kids[1], Kids[2]
end }
local ONE, TWO = { { "A", "HeadScale", 2 } }, { { "A", "HeadScale", 2 }, { "B", "HeadScale", 3 } }
local THREE = { { "A", "HeadScale", 2 }, { "B", "HeadScale", 3 }, { "C", "HeadScale", 4 } }
local OTHER = { { "A", "HeadScale", 2 }, { "B", "HeadScale", 3 }, { "O", "Other", 4 } }
-- One value
Case(ONE, { Write("A", 3), Out("A"), Write("A", 4), In("A"), Write("A", 5), Out("A") })
Case(ONE, { Name("A", "Other"), Write("A", 3), Name("A", "HeadScale"), Write("A", 4), Out("A") })
Case(ONE, { Name("A", "Other"), Out("A"), In("A"), Write("A", 4), Name("A", "HeadScale") })
Case(ONE, { Name("A", "BodyHeightScale"), Write("A", 3), Out("A") })
-- Two: the writes, then each way out
Case(TWO, { Write("A", 5), Write("B", 6), Write("A", 7), Write("B", 8) })
Case(TWO, { Out("A"), Write("B", 5), Out("B") })
Case(TWO, { Out("B"), Write("A", 5), Out("A") })
Case(TWO, { Out("A"), Out("B"), In("B"), Write("B", 5), Out("B") })
Case(TWO, { Out("A"), In("A"), Write("B", 5), Write("A", 6), Out("B"), Out("A") })
Case(TWO, { Out("B"), New("C", "HeadScale", 6), Write("A", 5), Write("C", 7), Out("A"), Write("C", 8), Out("C") })
Case(THREE, { Write("A", 5), Write("B", 6), Write("C", 7), Out("B"), Write("C", 8), Out("C"), Out("A") })
-- Two: what brings the listening back
Case(TWO, { Out("B"), Off, On, Write("A", 5), Out("A") })
Case(TWO, { Out("B"), RigOut, Write("A", 4), RigIn, Write("A", 5), Out("A") })
Case(TWO, { Out("B"), HumanoidOut, HumanoidIn, Write("A", 5), Out("A") })
Case(TWO, { Out("B"), Clone, Write("A", 5), Out("A") })
Case(TWO, { Clone, Write("A", 5), Write("B", 6), Out("B"), Out("A") })
Case(TWO, { Out("B"), RigIn, Write("A", 5), Out("A") }, true)
Case(TWO, { Out("B"), Name("A", "Other"), Name("A", "HeadScale"), Write("A", 5), Out("A") })
Case(TWO, { Off, Out("B"), On, Write("A", 5), Out("A") })
Case(TWO, { Out("B"), Off, New("C", "HeadScale", 6), On, Write("C", 5), Write("A", 5), Out("A"), Out("C") })
-- Names given up and taken
Case(TWO, { Name("B", "Other"), Write("A", 5), Write("B", 6), Out("A"), Write("B", 7) })
Case(TWO, { Name("B", "Other"), Write("B", 6), Out("B"), Write("A", 5), Out("A") })
Case(TWO, { Name("A", "Other"), Write("A", 5), Write("B", 6), Out("A"), Out("B") })
Case(TWO, { Out("A"), Name("B", "BodyHeightScale"), Write("B", 5), Out("B") })
Case(OTHER, { Name("O", "HeadScale"), Write("B", 5), Write("O", 6), Out("A"), Out("B"), Out("O") })
Case(OTHER, { Name("A", "Other"), Name("A", "HeadScale"), Write("B", 5), Write("A", 6) })
Case(OTHER, { Name("A", "Other"), Name("A", "HeadScale"), RigOut, RigIn, Write("B", 5), Write("A", 6) })
Case(OTHER, { Name("A", "Other"), Name("A", "HeadScale"), RigIn, Write("B", 5), Write("A", 6) }, true)
-- Values of another class
Case({ { "A", "HeadScale", 2 }, { "I", "HeadScale", 3, "IntValue" } }, { Write("A", 5), Write("I", 4), Out("I"), Write("A", 6), Out("A") })
Case({ { "I", "HeadScale", 3, "IntValue" }, { "A", "HeadScale", 2 } }, { Write("A", 5), Out("I"), Write("A", 6), Out("A") })
Case(ONE, { New("I", "HeadScale", 6, "IntValue"), Write("A", 5), Out("A"), Out("I") })
Case(ONE, { Out("A"), New("I", "HeadScale", 6, "IntValue"), Write("I", 5), Out("I") })
-- Names apart, and many at once
Case({ { "A", "HeadScale", 2 }, { "W", "BodyWidthScale", 2 }, { "B", "HeadScale", 3 } }, { Out("B"), Write("W", 3), Write("A", 4), Out("W"), Out("A") })
local ALL = { { "Y", "BodyHeightScale", 2 }, { "W", "BodyWidthScale", 3 }, { "D", "BodyDepthScale", 4 }, { "A", "HeadScale", 5 }, { "T", "BodyTypeScale", 0.5 }, { "P", "BodyProportionScale", 1 } }
local MIXED = { { "A", "HeadScale", 2 }, { "O", "Other", 1 }, { "B", "HeadScale", 3 }, { "Y", "BodyHeightScale", 2 }, { "Z", "BodyHeightScale", 3 } }
for _, Set in { { "all six", ALL }, { "three of the head", THREE }, { "two names twice", MIXED } } do
	for _, How in { "ClearAllChildren", "Destroy one by one", "Debris", "the Humanoid destroyed" } do
		local K = Rig(Set[2])
		if How == "ClearAllChildren" then K.H:ClearAllChildren()
		elseif How == "Destroy one by one" then for _, X in K.H:GetChildren() do X:Destroy() end
		elseif How == "Debris" then for _, X in K.H:GetChildren() do game:GetService("Debris"):AddItem(X, 0) end task.wait(0.3)
		else K.H:Destroy() end
		print(`{Set[1]}, {How}: head {Text(K.M.Head.Size)}, torso {Text(K.M.UpperTorso.Size)}`)
		K.M:Destroy()
	end
end
