-- AlignOrientation.CFrame's three columns after its PrimaryAxis and SecondaryAxis are written, in each order, twice, back to a
-- value it has and over a CFrame written before: which rule gives the third column.
-- members: AlignOrientation.CFrame, AlignOrientation.PrimaryAxis, AlignOrientation.SecondaryAxis
-- parity: physics=on
local function Num(Value)
	local Text = string.format("%.4f", Value)
	return if tonumber(Text) == 0 then "0" else Text
end
local function Vec(Value)
	return Num(Value.X) .. " " .. Num(Value.Y) .. " " .. Num(Value.Z)
end
local function Frame(Name, ...)
	local Made = Instance.new("AlignOrientation")
	Made.Mode = Enum.OrientationAlignmentMode.OneAttachment
	for Index, Step in { ... } do
		local Property, Value = Step[1], Step[2]
		Made[Property] = Value
		local Read = Made.CFrame
		print(`{Name} {Index} {Property}: X {Vec(Read.XVector)}, Y {Vec(Read.YVector)}, Z {Vec(Read.ZVector)}`)
	end
end
local V = Vector3.new
local function P(X, Y, Z)
	return { "PrimaryAxis", V(X, Y, Z) }
end
local function S(X, Y, Z)
	return { "SecondaryAxis", V(X, Y, Z) }
end
local Turned = CFrame.Angles(0.4, 0.8, -0.3)
local Other = CFrame.fromEulerAnglesYXZ(-1.1, 2.3, 0.6)
Frame("secondary", S(0, 1, 1), S(0, 1, -2), S(0, 1, -2), S(0, 0, -4))
Frame("secondary leaning", S(1, 1, 0), S(3, 1, 2))
Frame("primary", P(1, 2, 3), P(1, 2, 3), P(-1, -2, -3), P(3, -1, 0.5))
Frame("primary then secondary", P(1, 2, 3), S(-2, 1, 0.5), S(4, 0, 1))
Frame("secondary then primary", S(0, 3, 4), P(1, 2, 3))
Frame("secondary then opposite primary", S(0, 3, 4), P(-1, 0, 0), S(0, 1, 2))
Frame("secondary then the primary it has", S(0, 3, 4), P(2, 0, 0))
Frame("frame then secondary", { "CFrame", Turned }, S(0, 1, 0), S(1, 0, 0))
Frame("frame then primary", { "CFrame", Turned }, P(0, 1, 0), S(1, 1, 1))
Frame("axes then frame", P(0, 1, 0), S(1, 1, 1), { "CFrame", Turned })
Frame("frame over a frame", { "CFrame", Turned }, { "CFrame", Other }, S(0.2, 0.5, -0.7))
Frame("opposite secondary", S(0, -1, 0), S(0, 0, 1), S(0, 0, -1))
Frame("along the primary", S(0, 1, 1), S(1, 0, 0), S(1, 0.00005, 0))
Frame("the secondary it has", S(0, 1, 0), S(0, 0, 1), S(0, 0, 1))
Frame("world primaries over a frame", { "CFrame", Turned }, P(1, 0, 0), S(0, 1, 1), P(1, 0, 0))
Frame("world primary turned round", { "CFrame", Turned }, P(-1, 0, 0), S(0, 1, 1), P(-1, 0, 0))
Frame("near the world's opposite", P(-1, 0.001, 0), P(1, 0, 0), P(-1, 0.0002, 0), P(1, 0, 0), P(-1, 0.00005, 0))
Frame("near the primary it has", S(0, 1, 1), P(1, 0.00005, 0), P(1, 0.0002, 0), P(1, 0.001, 0))
Frame("opposite of a leaning primary", P(1, 1, 0), S(0, 0, 1), P(-1, -1, 0))
Frame("along the world's up", P(0, -1, 0), P(0.0005, 1, 0), P(0.00005, 1, 0))
Frame("nearly the primary it has", S(0, 1, 1), P(1, 1e-7, 0), P(1, 1e-6, 0), S(0, 1, 1), P(1, 0, 0))
for _, Axis in {
	V(1, 1, 1), V(1, 1, 1.2), V(1, 1, -1.2), V(1, 1, 1.4), V(1, 1, 1.42), V(-1, -1, 1.42), V(1, 0, 0.99), V(1, 0, 1), V(1, 0, 1.01),
	V(0, 1, 0.99), V(0, 1, 1), V(0, 1, 1.01), V(0, -1, -1.01), V(-3, 1, 0.5), V(-3, -1, 2.5), V(0.2, 3, 1), V(0.2, 3, 2.9), V(0.2, 3, 3.1),
	V(0, 0, 1), V(0, 0, -1), V(1, 0, -1), V(0.001, 0, 1), V(0, 0.001, 1), V(0, 0.001, -1), V(-1, 0, 0.001), V(-1, 0, 0.5), V(0, 1, 0.001),
} do
	Frame("over the start", P(Axis.X, Axis.Y, Axis.Z))
end
print("done")
