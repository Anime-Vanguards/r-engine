-- The mass and centre of mass of seeded random assemblies to the last float32 digit: two to five blocks welded in a chain, round one
-- part, or as two assemblies joined, near the origin and 300 studs out. Beside each centre are the parts it is worked out from.
-- members: BasePart.AssemblyCenterOfMass, BasePart.AssemblyMass
P.sync()
workspace.Gravity = 0
local V = Vector3.new
local Rng = Random.new(20261224)
local function Show(A: Vector3): string
	return P.f32s(A.X, A.Y, A.Z)
end
local Letters = { "A", "B", "C", "D", "E" }
local function Block(Name: string, At: Vector3, Parent: Instance): Part
	local Made = Instance.new("Part")
	Made.Name = Name
	Made.Size = V(Rng:NextNumber(0.5, 6), Rng:NextNumber(0.5, 6), Rng:NextNumber(0.5, 6))
	Made.CanCollide, Made.CanTouch, Made.CanQuery = false, false, false
	Made.CFrame = CFrame.new(At + V(Rng:NextNumber(-8, 8), Rng:NextNumber(-8, 8), Rng:NextNumber(-8, 8)))
	Made.Parent = Parent
	return Made
end
local function Weld(A: BasePart, B: BasePart)
	local Made = Instance.new("Weld")
	Made.Part0, Made.Part1, Made.C0 = A, B, A.CFrame:ToObjectSpace(B.CFrame)
	Made.Parent = A
end
local Shapes: { [string]: { { number } } } = {
	["one"] = {},
	["two"] = { { 1, 2 } },
	["three in a chain"] = { { 1, 2 }, { 2, 3 } },
	["three round the first"] = { { 1, 2 }, { 1, 3 } },
	["four in a chain"] = { { 1, 2 }, { 2, 3 }, { 3, 4 } },
	["two pairs joined"] = { { 1, 2 }, { 3, 4 }, { 2, 3 } },
	["five in a tree"] = { { 1, 2 }, { 1, 3 }, { 2, 4 }, { 2, 5 } },
}
local Counts = { ["one"] = 1, ["two"] = 2, ["three in a chain"] = 3, ["three round the first"] = 3, ["four in a chain"] = 4,
	["two pairs joined"] = 4, ["five in a tree"] = 5 }
for _, Shape in { "one", "two", "three in a chain", "three round the first", "four in a chain", "two pairs joined", "five in a tree" } do
	for Index = 1, 10 do
		local Model = Instance.new("Model")
		Model.Parent = workspace
		local At = if Index % 2 == 0 then V(300, 60, 40) else V(0, 60, 0)
		local Parts = {}
		for Place = 1, Counts[Shape] do
			Parts[Place] = Block(Letters[Place], At, Model)
		end
		for _, Pair in Shapes[Shape] do
			Weld(Parts[Pair[1]], Parts[Pair[2]])
		end
		local First = Parts[1]
		print(`{Shape} {Index}: root {(First.AssemblyRootPart :: BasePart).Name} mass {P.f32s(First.AssemblyMass)} centre {Show(First.AssemblyCenterOfMass)}`)
		for _, Part in Parts do
			print(`  {Part.Name} mass {P.f32s(Part.Mass)} size {Show(Part.Size)} at {Show(Part.Position)}`)
		end
		local Root = First.AssemblyRootPart :: BasePart
		Root.AssemblyLinearVelocity, Root.AssemblyAngularVelocity = V(0, 0, 0), V(0.25, 0.5, 1)
		print(`  turning: at the origin {Show(First:GetVelocityAtPosition(V(0, 0, 0)))} linear {Show(First.AssemblyLinearVelocity)} torque {Show(First:AngularAccelerationToTorque(V(1, 2, 3)))}`)
		Model:Destroy()
	end
	task.wait()
end
workspace.Gravity = 196.2
