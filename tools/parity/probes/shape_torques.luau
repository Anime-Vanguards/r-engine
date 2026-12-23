-- What it takes to turn a wedge, a corner wedge and the other shapes, alone and welded to a block, at several sizes, densities and
-- rotations: the torque of a turn about each axis, with a spin too, and the way back.
-- members: BasePart:AngularAccelerationToTorque, BasePart:TorqueToAngularAcceleration, BasePart.CenterOfMass, BasePart.Mass
-- parity: physics=on
P.sync()
workspace.Gravity = 0
local V = Vector3.new
local function N(X) return string.format("%.9g", X) end
local function F(X) return `{N(X.X)} {N(X.Y)} {N(X.Z)}` end
local Spot = 0
local function Made(Kind, Size, Density, Turn)
	Spot += 1
	local Class = if Kind == "WedgePart" or Kind == "CornerWedgePart" then Kind else "Part"
	local X = Instance.new(Class)
	if Class == "Part" and Kind ~= "Part" then
		X.Shape = Enum.PartType[Kind]
	end
	X.CanCollide = false
	X.Size = Size
	X.CustomPhysicalProperties = PhysicalProperties.new(Density, 0.3, 0.5)
	X.CFrame = CFrame.new(40 * Spot, 200, 30) * Turn
	X.Parent = workspace
	return X
end
local function Say(Label, X)
	print(Label, "mass", N(X.Mass), "centre", F(X.CenterOfMass))
	print("  torque", F(X:AngularAccelerationToTorque(V(1, 0, 0))), "|", F(X:AngularAccelerationToTorque(V(0, 1, 0))), "|", F(X:AngularAccelerationToTorque(V(0, 0, 1))))
	print("  spinning", F(X:AngularAccelerationToTorque(V(1, 2, 3), V(0.5, -1, 2))), "back", F(X:TorqueToAngularAcceleration(V(10, 20, 30), V(0.5, -1, 2))))
end
local Sizes = { V(1, 1, 1), V(2, 4, 6), V(3, 0.5, 7.25), V(1.3, 2.7, 0.9), V(12, 9.1, 0.02), V(0.31, 0.77, 0.11) }
local Turns = { CFrame.new(), CFrame.fromEulerAnglesXYZ(0.3, 0.5, 0.7), CFrame.fromEulerAnglesXYZ(-1.1, 2.2, 0.4) }
for _, Kind in { "WedgePart", "CornerWedgePart", "Wedge", "CornerWedge", "Ball", "Cylinder", "Part" } do
	for At, Size in Sizes do
		if (Kind == "Wedge" or Kind == "CornerWedge") and At > 2 then
			break
		end
		for Turned, Turn in Turns do
			local Density = if (At + Turned) % 2 == 0 then 0.7 else 2.35
			local X = Made(Kind, Size, Density, Turn)
			Say(`{Kind} size {F(Size)} density {Density} turn {Turned}`, X)
			X:Destroy()
		end
	end
end
-- welded beside a block, as its child and as its root
for _, Kind in { "WedgePart", "CornerWedgePart", "Ball", "Cylinder" } do
	for Case, Priority in { 0, 5 } do
		local Block, X = Made("Part", V(4, 2, 3), 0.7, Turns[2]), Made(Kind, V(1.5, 2, 1.25), 1.1, Turns[3])
		X.RootPriority = Priority
		local Weld = Instance.new("Weld")
		Weld.Part0, Weld.Part1, Weld.C0 = Block, X, CFrame.new(1, 2, -0.5) * Turns[2]
		Weld.Parent = Block
		Say(`welded {Kind} {Case} root {Block.AssemblyRootPart.ClassName}`, Block)
		print("  assembly", N(Block.AssemblyMass), F(Block.AssemblyCenterOfMass - Block.Position))
		Block:Destroy()
		X:Destroy()
	end
end
workspace.Gravity = 196.2
